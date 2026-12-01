//! Finding the spec and journey files under the paths somebody named.
//!
//! One walk, for both binaries. `allium-inspect` and `allium-journey` used to
//! carry a copy each, and the copies drifted: one skipped `node_modules/` and
//! the other did not, so the same `specs/` was two different sets depending on
//! which command was typed.
//!
//! A directory is searched recursively, the way `allium check` searches it, so
//! one path works for every tool: a repository that keeps a spec set per area
//! under `specs/` names `specs/`, and a new area is not silently left out until
//! somebody edits a configuration file (issue #42).
//!
//! **Where this differs from `allium check`, on purpose.** `allium check`
//! (3.6.1) descends into everything and has no guard against a link to one of
//! its own parents. This walk does not descend into [`SKIPPED`] names or
//! dot-directories, because the default path is `.` and a checkout's
//! `node_modules/`, `target/` and `.git/` hold copies of specs rather than the
//! specs themselves — copies that would each be a second module of the same
//! name. A skipped directory is still searched when it is the path given:
//! being named is being asked for. And it stops at a cycle and at [`DEEPEST`].

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

/// Directories a search does not descend into: build output and installed
/// packages. Directories whose name starts with `.` are skipped as well.
pub const SKIPPED: &[&str] = &["target", "node_modules"];

/// How deep a search goes: a backstop, not a limit any spec set reaches.
/// `seen` stops a cycle; this stops a tree that is merely very deep from
/// running out of stack.
pub const DEEPEST: usize = 64;

/// What a search found, each list sorted and without repeats.
///
/// Sorted because ingestion order decides nothing but the answer is compared
/// between runs, and an unsorted directory read is a different order on a
/// different machine.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Found {
    /// Every `.allium` file.
    pub specs: Vec<PathBuf>,
    /// Every `.journey` file.
    pub journeys: Vec<PathBuf>,
    /// Every directory that was read, spelled as reached rather than
    /// canonicalised: what a watcher has to watch to see a file arrive.
    pub directories: Vec<PathBuf>,
}

/// Every spec and journey under `paths`.
///
/// A file named outright is taken if it exists and has either extension. A
/// path that does not exist yields nothing rather than failing: the caller
/// reports "nothing found" with every path it looked in, which is a better
/// message than one about a single missing directory.
#[must_use]
pub fn discover(paths: &[PathBuf]) -> Found {
    let mut found = Found::default();
    let mut seen = BTreeSet::new();
    for path in paths {
        collect(path, &mut found, &mut seen, 0);
    }
    for list in [&mut found.specs, &mut found.journeys, &mut found.directories] {
        list.sort();
        list.dedup();
        // One file reached by two spellings — `./specs/a.allium` beside
        // `specs/a.allium`, or through a link — is one file, kept under the
        // spelling that sorts first. Path equality keeps a leading `.` and
        // does not resolve `..`, so the exact-repeat pass above misses these.
        let mut real = BTreeSet::new();
        list.retain(|path| real.insert(path.canonicalize().unwrap_or_else(|_| path.clone())));
    }
    found
}

fn collect(path: &Path, into: &mut Found, seen: &mut BTreeSet<PathBuf>, depth: usize) {
    if path.is_dir() {
        if depth >= DEEPEST {
            return;
        }
        // Canonicalised, so a directory reached twice by different routes —
        // a link, or `specs/` beside `specs/shop/` — is read once.
        let Ok(real) = path.canonicalize() else { return };
        if !seen.insert(real) {
            return;
        }
        let Ok(entries) = std::fs::read_dir(path) else { return };
        into.directories.push(path.to_owned());
        // Sorted before descending, not only at the end: when two routes
        // reach one directory, the first route read is the spelling kept, and
        // an unsorted read would make that a property of the filesystem.
        let mut candidates: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
        candidates.sort();
        for candidate in candidates {
            if candidate.is_dir() && skipped(&candidate) {
                continue;
            }
            collect(&candidate, into, seen, depth + 1);
        }
    } else if path.is_file() {
        match path.extension().and_then(|extension| extension.to_str()) {
            Some("allium") => into.specs.push(path.to_owned()),
            Some("journey") => into.journeys.push(path.to_owned()),
            // Most of what is under a checkout is neither, and `walk .` is an
            // ordinary thing to type.
            _ => {}
        }
    }
}

fn skipped(directory: &Path) -> bool {
    directory
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with('.') || SKIPPED.contains(&name))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// A tree under a scratch directory that removes itself.
    struct Tree(PathBuf);

    impl Tree {
        fn of(files: &[&str]) -> Self {
            use std::sync::atomic::{AtomicU32, Ordering};
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let root = std::env::temp_dir().join(format!(
                "inspect-model-discover-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).expect("a scratch root");
            for file in files {
                let path = root.join(file);
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent).expect("a directory");
                }
                fs::write(&path, "-- allium: 3\n").expect("a file");
            }
            Self(root)
        }

        fn path(&self) -> PathBuf {
            self.0.clone()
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

    fn names(paths: &[PathBuf]) -> Vec<String> {
        paths
            .iter()
            .map(|path| path.file_name().unwrap_or_default().to_string_lossy().into_owned())
            .collect()
    }

    /// `specs/shop/shop.allium` is found from `specs/`, as `allium check`
    /// finds it (issue #42).
    #[test]
    fn the_search_recurses() {
        let tree = Tree::of(&["a.allium", "nested/deep.allium", "deep/er/b.journey"]);
        let found = discover(&[tree.path()]);
        assert_eq!(found.specs, [tree.join("a.allium"), tree.join("nested/deep.allium")]);
        assert_eq!(found.journeys, [tree.join("deep/er/b.journey")]);
    }

    /// Build output, installed packages and hidden directories hold copies,
    /// and are not descended into — for specs and journeys alike.
    #[test]
    fn the_search_skips_build_output_packages_and_hidden_directories() {
        let tree = Tree::of(&[
            "a.allium",
            "b.journey",
            "target/debug/copy.allium",
            "node_modules/pkg/copy.allium",
            "node_modules/pkg/copy.journey",
            ".git/copy.allium",
            ".venv/lib/copy.journey",
        ]);
        let found = discover(&[tree.path()]);
        assert_eq!(found.specs, [tree.join("a.allium")]);
        assert_eq!(found.journeys, [tree.join("b.journey")]);
    }

    /// A skipped name is still searched when it is the path given, and below
    /// it the usual rules apply again.
    #[test]
    fn a_skipped_directory_named_outright_is_searched() {
        let tree = Tree::of(&[".specs/a.allium", ".specs/.hidden/b.allium", "target/c.allium"]);
        assert_eq!(discover(&[tree.join(".specs")]).specs, [tree.join(".specs/a.allium")]);
        assert_eq!(discover(&[tree.join("target")]).specs, [tree.join("target/c.allium")]);
    }

    /// A tree deeper than the cap stops there rather than running out of
    /// stack: the shallow spec is found and the one past the cap is not.
    #[test]
    fn a_tree_deeper_than_the_cap_stops() {
        let tree = Tree::of(&["shallow.allium"]);
        let mut deep = tree.path();
        // Exactly DEEPEST levels: the first directory the cap refuses, so a
        // cap that let one more level through would find `buried.allium`.
        for level in 0..DEEPEST {
            deep = deep.join(format!("l{level}"));
        }
        fs::create_dir_all(&deep).expect("a deep tree");
        fs::write(deep.join("buried.allium"), "-- allium: 3\n").expect("write");
        assert_eq!(discover(&[tree.path()]).specs, [tree.join("shallow.allium")]);
    }

    /// The cap is exactly [`DEEPEST`]: a spec in the deepest directory still
    /// read is found, so the cap is not off by one in the cautious direction.
    #[test]
    fn a_spec_at_the_deepest_level_read_is_found() {
        let tree = Tree::of(&[]);
        let mut deep = tree.path();
        for level in 0..(DEEPEST - 1) {
            deep = deep.join(format!("l{level}"));
        }
        fs::create_dir_all(&deep).expect("a deep tree");
        fs::write(deep.join("found.allium"), "-- allium: 3\n").expect("write");
        assert_eq!(names(&discover(&[tree.path()]).specs), ["found.allium"]);
    }

    /// A directory that links to its own parent is read once, not forever.
    /// `is_dir` follows links, so `specs/up -> ..` used to recurse until the
    /// stack ran out.
    #[cfg(unix)]
    #[test]
    fn a_link_to_a_parent_does_not_recurse_forever() {
        let tree = Tree::of(&["a.allium", "nested/b.allium"]);
        std::os::unix::fs::symlink("..", tree.join("nested/up")).expect("symlink");
        let found = discover(&[tree.path()]);
        assert_eq!(found.specs, [tree.join("a.allium"), tree.join("nested/b.allium")]);
    }

    #[test]
    fn the_order_does_not_depend_on_the_filesystem() {
        let tree = Tree::of(&["z.allium", "a.allium", "m.allium", "y.journey", "b.journey"]);
        let found = discover(&[tree.path()]);
        assert_eq!(names(&found.specs), ["a.allium", "m.allium", "z.allium"]);
        assert_eq!(names(&found.journeys), ["b.journey", "y.journey"]);
    }

    #[test]
    fn the_same_file_named_twice_is_read_once() {
        let tree = Tree::of(&["a.allium"]);
        let file = tree.join("a.allium");
        assert_eq!(discover(&[file.clone(), file.clone()]).specs, [file]);
    }

    /// One file under two spellings is one file. `Path` equality keeps a
    /// `..` (and a leading `.`), so without this `specs/x.allium` beside
    /// `./specs/x.allium` would be two modules named alike, and refused.
    #[test]
    fn one_file_under_two_spellings_is_read_once() {
        let tree = Tree::of(&["x/a.allium", "x/b.journey"]);
        let found = discover(&[
            tree.join("x/a.allium"),
            tree.join("x/../x/a.allium"),
            tree.path(),
            tree.join("x/../x/b.journey"),
        ]);
        assert_eq!(found.specs.len(), 1, "{:?}", found.specs);
        assert_eq!(found.journeys.len(), 1, "{:?}", found.journeys);
    }

    /// When a link and its target both lead to one directory, which spelling
    /// is kept is decided by name, not by the order the filesystem lists
    /// entries in: `current` sorts before `v2`, so `current/` is the route
    /// read, on every machine.
    #[cfg(unix)]
    #[test]
    fn the_spelling_kept_for_a_linked_directory_does_not_depend_on_the_filesystem() {
        let tree = Tree::of(&["v2/shop.allium"]);
        std::os::unix::fs::symlink("v2", tree.join("current")).expect("symlink");
        assert_eq!(discover(&[tree.path()]).specs, [tree.join("current/shop.allium")]);
    }

    #[test]
    fn a_directory_and_a_file_inside_it_do_not_double_up() {
        let tree = Tree::of(&["a.allium"]);
        assert_eq!(discover(&[tree.path(), tree.join("a.allium")]).specs.len(), 1);
    }

    /// One list of paths, two lists out, told apart by extension, so the two
    /// can live together or apart without the caller saying which is which.
    #[test]
    fn specs_and_journeys_are_told_apart_by_extension() {
        let tree = Tree::of(&["together/x.allium", "together/x.journey", "README.md"]);
        let found = discover(&[tree.path()]);
        assert_eq!(names(&found.specs), ["x.allium"]);
        assert_eq!(names(&found.journeys), ["x.journey"]);
    }

    #[test]
    fn a_named_file_is_taken_as_given_and_a_wrong_kind_is_ignored() {
        let tree = Tree::of(&["a.allium", "b.journey", "notes.md"]);
        let found =
            discover(&[tree.join("a.allium"), tree.join("b.journey"), tree.join("notes.md")]);
        assert_eq!(found.specs, [tree.join("a.allium")]);
        assert_eq!(found.journeys, [tree.join("b.journey")]);
        assert!(found.directories.is_empty(), "no directory was read");
    }

    /// A named file that is not there yields nothing, so a spec deleted while
    /// a watcher is open drops out instead of failing every later reload.
    #[test]
    fn a_path_that_does_not_exist_yields_nothing_rather_than_failing() {
        assert_eq!(discover(&[PathBuf::from("/nowhere/at/all.allium")]), Found::default());
        assert_eq!(discover(&[]), Found::default());
    }

    /// The directories read are what a watcher needs to see a file arrive:
    /// every one searched, spelled as reached, and none that was skipped.
    #[test]
    fn directories_lists_what_was_searched() {
        let tree =
            Tree::of(&["a.allium", "shop/b.allium", "empty/x.md", "node_modules/p/c.allium"]);
        let found = discover(&[tree.path()]);
        assert_eq!(
            found.directories,
            [tree.path(), tree.join("empty"), tree.join("shop")],
            "every searched directory, sorted, without node_modules"
        );
    }
}
