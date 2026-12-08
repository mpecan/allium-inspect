//! `allium-inspect --export`, run as a reader runs it.
//!
//! The interface is built by `just build`, not by cargo, so a binary built
//! without it refuses to export and says which recipe to run. Every test here
//! holds either way: what it checks happens before the interface is needed, or
//! it accepts that refusal as the answer.

#![allow(clippy::expect_used)]

use std::{
    path::{Path, PathBuf},
    process::{Command, Output},
};

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn scratch(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("allium-inspect-export-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn inspect(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_allium-inspect"))
        .current_dir(cwd)
        .args(args)
        .output()
        .expect("allium-inspect runs")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn the_fixtures_export_with_every_path_relative_to_the_project() {
    let into = scratch("fixtures");
    let into_arg = into.to_string_lossy().into_owned();
    let output = inspect(
        &workspace(),
        &["--no-config", "--export", &into_arg, "crates/inspect-model/tests/fixtures/specs/"],
    );
    if !output.status.success() {
        assert!(stderr(&output).contains("run `just build`"), "{}", stderr(&output));
        return;
    }
    assert!(
        String::from_utf8_lossy(&output.stdout).starts_with("exported 49 modules"),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let bundle = std::fs::read_to_string(into.join("data/engine.json")).expect("the bundle");
    assert!(bundle.contains(r#""path":"crates/inspect-model/tests/fixtures/specs/admins.allium""#));
    let root = workspace().canonicalize().expect("the workspace");
    for file in ["data/engine.json", "data/journeys.json", "data/source/0.json"] {
        let text = std::fs::read_to_string(into.join(file)).expect("written");
        assert!(
            !text.contains(root.to_string_lossy().as_ref()),
            "{file} names where the project lives on this machine"
        );
    }
}

#[test]
fn a_spec_outside_the_project_is_refused_rather_than_published() {
    let into = scratch("outside");
    let into_arg = into.to_string_lossy().into_owned();
    // From the crate's own directory, the fixtures are up and across: outside.
    let output = inspect(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        &["--no-config", "--export", &into_arg, "../../crates/inspect-model/tests/fixtures/specs/"],
    );
    assert!(!output.status.success());
    assert!(stderr(&output).contains("is outside the project"), "{}", stderr(&output));
    assert!(!into.exists(), "nothing is written");
}

#[test]
fn a_named_binary_is_refused_since_the_page_answers_from_the_library() {
    let into = scratch("binary");
    let into_arg = into.to_string_lossy().into_owned();
    let output = inspect(
        &workspace(),
        &[
            "--no-config",
            "--allium",
            "allium",
            "--export",
            &into_arg,
            "crates/inspect-model/tests/fixtures/specs/",
        ],
    );
    assert!(!output.status.success());
    assert!(stderr(&output).contains("Drop --allium"), "{}", stderr(&output));
}

#[test]
fn a_directory_of_somebody_else_s_files_is_not_written_into() {
    let into = scratch("occupied");
    std::fs::create_dir_all(&into).expect("made");
    std::fs::write(into.join("notes.txt"), "mine").expect("written");
    let into_arg = into.to_string_lossy().into_owned();
    let output = inspect(
        &workspace(),
        &["--no-config", "--export", &into_arg, "crates/inspect-model/tests/fixtures/specs/"],
    );
    assert!(!output.status.success());
    assert!(stderr(&output).contains("is not an earlier export"), "{}", stderr(&output));
    assert_eq!(std::fs::read_dir(&into).expect("listable").count(), 1);
}

#[test]
fn export_is_its_own_mode_and_cannot_be_combined_with_another() {
    let output = inspect(&workspace(), &["--export", "site", "--print-graph"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("cannot be used with"), "{}", stderr(&output));
}
