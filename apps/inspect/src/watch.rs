//! Re-reading the spec set when it changes on disk.
//!
//! The normal way to use this tool is with the spec open in an editor beside
//! it: change a rule, look at what moved. Making that require a restart would
//! turn a two-second loop into a ten-second one, which is the difference
//! between a tool you keep open and one you close.
//!
//! Three decisions worth stating.
//!
//! *A failed reload does not replace what is on screen.* If the spec stops
//! parsing mid-edit — which it does, constantly, because that is what typing is
//! — the graph you were reading stays put and the error is recorded alongside
//! it. Blanking the screen on every keystroke would make the tool unusable for
//! the activity it exists for.
//!
//! *Changes are coalesced.* One save produces several filesystem events, and
//! running the CLI four times over the same edit is three runs of wasted work
//! and three redraws the reader did not ask for.
//!
//! *The roots are searched again on every reload.* A spec added under a root
//! while the tool is open is read, and one deleted drops out, without a
//! restart. The list used to be fixed at startup, so a new area under `specs/`
//! was silently left out until the next one, and a removed file failed every
//! reload after it.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};

use inspect_model::{ChosenRunner, discover};
use inspect_server::{AppState, Evidence, Inspection};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};

/// How long to wait for a burst of filesystem events to settle.
///
/// Long enough that one save is one reload, short enough that the redraw still
/// feels like a consequence of hitting save.
const SETTLE: Duration = Duration::from_millis(150);

/// Everything a reload re-reads: what this process was pointed at.
///
/// `paths` are the roots as given — directories and files — not the specs
/// found under them at startup, because what is under them is the thing that
/// changes.
#[derive(Debug, Clone)]
pub struct Inputs {
    pub paths: Vec<PathBuf>,
    pub journeys: Option<PathBuf>,
    pub evidence: Option<PathBuf>,
    pub code: Vec<PathBuf>,
}

impl From<&crate::config::Settings> for Inputs {
    fn from(settings: &crate::config::Settings) -> Self {
        Self {
            paths: settings.paths.clone(),
            journeys: settings.journeys.clone(),
            evidence: settings.evidence.clone(),
            code: settings.code.clone(),
        }
    }
}

impl Inputs {
    /// Every spec under the roots, as the disk is now.
    #[must_use]
    pub fn spec_files(&self) -> Vec<PathBuf> {
        crate::args::resolve(&self.paths)
    }

    /// Every journey under the journey root, as the disk is now.
    #[must_use]
    pub fn journey_files(&self) -> Vec<PathBuf> {
        self.journeys.as_deref().map(crate::args::journeys).unwrap_or_default()
    }

    /// Every directory to watch, each on its own rather than recursively.
    ///
    /// The directories the search read, so a file arriving in any of them is
    /// seen, and none it skipped. A recursive watch of `.` would put a watch on
    /// every directory under `node_modules/` and `target/` — on Linux, enough
    /// to exhaust the inotify limit — and reload on every build write. A root
    /// that is a file is watched through its parent.
    #[must_use]
    pub fn watch_list(&self) -> BTreeSet<PathBuf> {
        let roots: Vec<PathBuf> = self.paths.iter().chain(self.journeys.iter()).cloned().collect();
        let mut list: BTreeSet<PathBuf> = discover(&roots).directories.into_iter().collect();
        for root in roots.iter().filter(|root| !root.is_dir()) {
            let Some(parent) = root.parent() else { continue };
            // `only.allium` has the parent `""`, which no watcher accepts.
            let parent = if parent.as_os_str().is_empty() { Path::new(".") } else { parent };
            list.insert(parent.to_path_buf());
        }
        list
    }
}

/// Bring `watcher` in line with `wanted`: watch what is new, forget what went.
///
/// Watching is per directory, never recursive; see [`Inputs::watch_list`]. The
/// directory, not the file: editors write a new file and rename it over the
/// old one, which destroys the inode a file watch is attached to, and the watch
/// then stops firing after the first save, silently.
///
/// Returns the directories that could not be watched, with why.
fn follow(
    watcher: &mut RecommendedWatcher,
    watched: &mut BTreeSet<PathBuf>,
    wanted: &BTreeSet<PathBuf>,
) -> Vec<String> {
    let mut failures = Vec::new();
    for gone in watched.difference(wanted).cloned().collect::<Vec<_>>() {
        // Usually already gone with the directory; an error here says only
        // that, and forgetting it is what lets a re-created one be watched.
        let _ = watcher.unwatch(&gone);
        watched.remove(&gone);
    }
    for directory in wanted.difference(watched).cloned().collect::<Vec<_>>() {
        match watcher.watch(&directory, RecursiveMode::NonRecursive) {
            Ok(()) => {
                watched.insert(directory);
            }
            Err(error) => {
                failures.push(format!("could not watch {}: {error}", directory.display()))
            }
        }
    }
    failures
}

/// Watch the roots in `inputs` and rebuild `state` whenever anything under
/// them changes.
///
/// Runs until the process ends. Returns an error only if a watcher could not be
/// established at all — after that, failures are reported through the state and
/// the loop keeps going, because a spec that stops parsing is the expected case
/// rather than a reason to give up watching.
///
/// Everything a reload re-reads travels together in [`Inputs`]. They are one
/// thing — what this process was pointed at — and four positional arguments of
/// two shapes is a call nobody can read at the site.
///
/// # Errors
///
/// Returns a message when no watcher could be set up, or when a directory
/// searched at startup could not be watched.
pub fn watch(
    inputs: Inputs,
    allium: Option<PathBuf>,
    state: AppState,
) -> Result<std::thread::JoinHandle<()>, String> {
    let (sender, receiver) = mpsc::channel::<()>();

    let mut watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
        // Any change to a watched file is a reason to re-read the whole set:
        // one module's edit routinely changes another's graph through an
        // import, so a partial reload would show a half-updated picture.
        if event.is_ok() {
            let _ = sender.send(());
        }
    })
    .map_err(|error| format!("could not watch for changes: {error}"))?;

    // Spec and journey directories alike. A journey is written against a
    // spec, and the loop is to save one and watch the verdicts move; watching
    // only the specs would make every journey edit look like it did nothing.
    let mut watched = BTreeSet::new();
    if let Some(failure) = follow(&mut watcher, &mut watched, &inputs.watch_list()).first() {
        return Err(failure.clone());
    }

    let handle = std::thread::spawn(move || {
        // The watcher is moved in so it lives as long as the loop; dropping it
        // stops delivery, and a watcher that has quietly stopped is worse than
        // one that was never started.
        let mut watcher = watcher;
        let runner = ChosenRunner::new(allium.as_deref());

        while receiver.recv().is_ok() {
            // Drain the rest of the burst. One save is several events, and
            // running the CLI once per event is wasted work and a flicker.
            let deadline = Instant::now() + SETTLE;
            while let Some(remaining) = deadline.checked_duration_since(Instant::now()) {
                if receiver.recv_timeout(remaining).is_err() {
                    break;
                }
            }

            // Searched again every time, not carried from startup: a new
            // `specs/billing/` is read, and its directory watched from here on,
            // so the next file saved in it is a reload too.
            for failure in follow(&mut watcher, &mut watched, &inputs.watch_list()) {
                eprintln!("{failure}");
            }
            // Re-read with the rest. A walk sealed since the last reload should
            // appear without restarting the browser, which is the same loop the
            // spec itself is on.
            let shown = Evidence::read(inputs.evidence.as_deref(), &inputs.code);
            let specs = inputs.spec_files();
            match Inspection::build(&runner, &specs, &inputs.journey_files(), &shown) {
                Ok(inspection) => {
                    let graph = &inspection.graph;
                    println!(
                        "reloaded  {} constructs, {} edges",
                        graph.nodes.len(),
                        graph.edges.len()
                    );
                    state.replace(inspection);
                }
                Err(error) => {
                    // The spec stopped parsing, or every spec was removed, or
                    // two now share a name. Keep showing the last good picture
                    // and record why the new one is not there.
                    eprintln!("reload failed: {error}");
                    state.set_error(Some(error.to_string()));
                }
            }
        }
    });

    Ok(handle)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use clap::Parser;

    use super::*;
    use crate::{args::Args, config::Settings};

    /// A scratch directory holding `files`, removed when dropped.
    struct Tree(PathBuf);

    impl Tree {
        fn of(name: &str, files: &[&str]) -> Self {
            let root = std::env::temp_dir()
                .join(format!("allium-inspect-watch-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).expect("a scratch root");
            let tree = Self(root);
            for file in files {
                tree.add(file);
            }
            tree
        }

        fn add(&self, file: &str) {
            let path = self.0.join(file);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).expect("a directory");
            }
            fs::write(&path, "-- allium: 3\n").expect("a file");
        }

        fn join(&self, rest: &str) -> PathBuf {
            self.0.join(rest)
        }
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// The inputs `main` hands the watcher, for this command line.
    fn inputs(command: &[&str]) -> Inputs {
        let args = Args::try_parse_from(command).expect("the command parses");
        Inputs::from(&Settings::resolve(&args, None))
    }

    fn arg(path: &Path) -> &str {
        path.to_str().expect("a UTF-8 scratch path")
    }

    /// A new area under `specs/` is read on the next reload, not after a
    /// restart: the reload searches the roots again rather than replaying the
    /// list found at startup (issue #42, one layer out).
    #[test]
    fn a_spec_added_under_a_root_is_read_on_the_next_reload() {
        let tree = Tree::of("added", &["shop/shop.allium"]);
        let inputs = inputs(&["allium-inspect", arg(&tree.0)]);
        assert_eq!(inputs.spec_files(), [tree.join("shop/shop.allium")]);

        tree.add("billing/billing.allium");
        assert_eq!(
            inputs.spec_files(),
            [tree.join("billing/billing.allium"), tree.join("shop/shop.allium")]
        );
    }

    /// A spec deleted or renamed while open drops out of the set, rather than
    /// being asked for by name and failing every reload until a restart.
    #[test]
    fn a_deleted_spec_is_dropped_rather_than_failing_every_reload() {
        let tree = Tree::of("deleted", &["shop/shop.allium", "returns/returns.allium"]);
        let inputs = inputs(&["allium-inspect", arg(&tree.0)]);
        assert_eq!(inputs.spec_files().len(), 2);

        fs::remove_dir_all(tree.join("returns")).expect("removed");
        assert_eq!(inputs.spec_files(), [tree.join("shop/shop.allium")]);
    }

    /// What replaces a recursive watch: every directory the search read, each
    /// watched on its own, and nothing it skipped — so `node_modules/` and
    /// `target/` under a root never wake a reload.
    #[test]
    fn the_watch_list_is_every_searched_directory_and_no_skipped_one() {
        let tree = Tree::of(
            "list",
            &[
                "specs/shop/shop.allium",
                "specs/node_modules/p/copy.allium",
                "journeys/area/x.journey",
                "single/one.allium",
            ],
        );
        let inputs = inputs(&[
            "allium-inspect",
            arg(&tree.join("specs")),
            arg(&tree.join("single/one.allium")),
            "--journeys",
            arg(&tree.join("journeys")),
        ]);
        let expected: BTreeSet<PathBuf> = [
            tree.join("specs"),
            tree.join("specs/shop"),
            tree.join("single"),
            tree.join("journeys"),
            tree.join("journeys/area"),
        ]
        .into_iter()
        .collect();
        assert_eq!(inputs.watch_list(), expected);
    }

    /// A bare file name has an empty parent, which no watcher accepts; it is
    /// the current directory.
    #[test]
    fn a_bare_file_root_is_watched_through_the_current_directory() {
        let inputs = inputs(&["allium-inspect", "only.allium"]);
        assert!(inputs.watch_list().contains(Path::new(".")), "{:?}", inputs.watch_list());
    }
}
