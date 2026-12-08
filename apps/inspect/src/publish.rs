//! `--export <DIR>`: write the page a static host serves, instead of serving.
//!
//! Everything exported is published, so the one thing this file insists on is
//! that no path in it says where the project lives on the machine that ran the
//! export. Every path the settings hold is made relative to the project root —
//! the directory of the configuration file when one was read, the working
//! directory otherwise — and the inspection is built from there. A path outside
//! the root has no relative spelling worth publishing and is refused.

use std::path::{Component, Path, PathBuf};

use crate::config::Settings;

/// Make `settings` relative to the project root and move there, so the
/// inspection is built from paths fit to publish. Returns where to write, as
/// an absolute path, since the working directory has just changed.
///
/// # Errors
///
/// When the working directory cannot be read or changed, when `--allium` is
/// set, when a path lies outside the project, or when `into` holds something
/// other than an earlier export.
pub fn prepare(settings: &mut Settings, into: &Path) -> Result<PathBuf, String> {
    if let Some(binary) = &settings.allium {
        // The page answers steps and searches from the parser library compiled
        // into it. An outline read from a different binary could describe a
        // different spec than the one the page then simulates.
        return Err(format!(
            "--export reads the spec with the parser library built in, and `allium` is set to {}.\n\
             Drop --allium, or pass --no-config if it comes from the configuration file.",
            binary.display()
        ));
    }
    let here = std::env::current_dir()
        .map_err(|error| format!("could not read the working directory: {error}"))?;
    let root = match &settings.config {
        Some(file) => absolute(&here, file.parent().unwrap_or(Path::new("."))),
        None => here.clone(),
    };
    let into = absolute(&here, into);
    check_destination(&into)?;

    let rebase = |path: &Path| relative(&root, &absolute(&here, path));
    settings.paths = settings.paths.iter().map(|path| rebase(path)).collect::<Result<_, _>>()?;
    settings.journeys = settings.journeys.as_deref().map(rebase).transpose()?;
    settings.evidence = settings.evidence.as_deref().map(rebase).transpose()?;
    settings.code = settings.code.iter().map(|path| rebase(path)).collect::<Result<_, _>>()?;

    std::env::set_current_dir(&root)
        .map_err(|error| format!("could not move to {}: {error}", root.display()))?;
    Ok(into)
}

/// `path` against `here`, with `.` and `..` worked out on the text.
///
/// Not `canonicalize`, which needs the file to exist and follows links: a link
/// inside the project should publish under the name it has there.
fn absolute(here: &Path, path: &Path) -> PathBuf {
    let joined = if path.is_absolute() { path.to_path_buf() } else { here.join(path) };
    let mut out = PathBuf::new();
    for component in joined.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// `path` as seen from `root`, or a refusal naming both.
fn relative(root: &Path, path: &Path) -> Result<PathBuf, String> {
    match path.strip_prefix(root) {
        Ok(inside) if inside.as_os_str().is_empty() => Ok(PathBuf::from(".")),
        Ok(inside) => Ok(inside.to_path_buf()),
        Err(_) => Err(format!(
            "{} is outside the project ({}), and an export publishes every path it reads.\n\
             Run the export from a directory that holds the specs.",
            path.display(),
            root.display()
        )),
    }
}

/// Refuse to write into a directory that holds anything but an earlier export.
///
/// An export overwrites what it writes and leaves the rest, so a directory of
/// somebody's own files would end up with a page in among them — and one
/// mistyped path is all it takes. An earlier export is recognised by the file
/// only an export writes.
fn check_destination(into: &Path) -> Result<(), String> {
    let Ok(mut entries) = std::fs::read_dir(into) else { return Ok(()) };
    if entries.next().is_none() || into.join("data").join("site.json").is_file() {
        return Ok(());
    }
    Err(format!(
        "{} is not empty and is not an earlier export.\n\
         Export into a new directory, or empty that one first.",
        into.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_worked_out_on_its_text() {
        let here = Path::new("/project/sub");
        assert_eq!(
            absolute(here, Path::new("../specs/./a.allium")),
            Path::new("/project/specs/a.allium")
        );
        assert_eq!(absolute(here, Path::new("/elsewhere")), Path::new("/elsewhere"));
    }

    #[test]
    fn a_path_inside_the_project_is_published_relative_to_it() {
        let root = Path::new("/project");
        assert_eq!(relative(root, Path::new("/project/specs")), Ok(PathBuf::from("specs")));
        assert_eq!(relative(root, Path::new("/project")), Ok(PathBuf::from(".")));
    }

    #[test]
    fn a_path_outside_the_project_is_refused_naming_both() {
        let refused =
            relative(Path::new("/project"), Path::new("/home/someone/specs")).expect_err("outside");
        assert!(
            refused.contains("/home/someone/specs is outside the project (/project)"),
            "{refused}"
        );
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join(format!("allium-inspect-publish-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_missing_or_empty_destination_is_fine() {
        let dir = scratch("missing");
        assert_eq!(check_destination(&dir), Ok(()));
        std::fs::create_dir_all(&dir).expect("made");
        assert_eq!(check_destination(&dir), Ok(()));
    }

    #[test]
    fn an_earlier_export_may_be_written_over_and_anything_else_may_not() {
        let dir = scratch("occupied");
        std::fs::create_dir_all(&dir).expect("made");
        std::fs::write(dir.join("notes.txt"), "mine").expect("written");
        let refused = check_destination(&dir).expect_err("somebody's files");
        assert!(refused.contains("is not empty and is not an earlier export"), "{refused}");

        std::fs::create_dir_all(dir.join("data")).expect("made");
        std::fs::write(dir.join("data/site.json"), "{}").expect("written");
        assert_eq!(check_destination(&dir), Ok(()));
    }
}
