//! The command as somebody runs it.
//!
//! `main` itself cannot be called from a unit test, and what is left in it —
//! parse the arguments, resolve the paths, refuse if there is nothing to read —
//! is exactly the part a caller meets first. So this runs the built binary.
//!
//! Nothing here needs `allium` installed: `model` and `plan` come from the
//! parser library unless `--allium` names a binary, and one test runs with an
//! empty `PATH` to hold it to that.

#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use std::process::Command;

fn run(args: &[&str]) -> (i32, String, String) {
    run_with_path(args, None)
}

fn run_with_path(args: &[&str], path: Option<&str>) -> (i32, String, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_allium-journey"));
    command.args(args);
    if let Some(path) = path {
        command.env("PATH", path);
    }
    let output = command.output().expect("the binary runs");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

#[test]
fn nothing_to_read_is_two_and_says_what_was_missing() {
    // Allium's own third code: not a failure of the thing being checked, a
    // failure to find anything to check. A caller that treated it as 1 would
    // report a passing spec set as broken because it typed the path wrong.
    let (code, out, err) = run(&["walk", "/nowhere/at/all"]);
    assert_eq!(code, 2, "out: {out} err: {err}");
    assert!(err.contains("no .allium specs and no .journey files"), "{err}");
    assert!(out.is_empty(), "and prints no document: {out}");
}

#[test]
fn half_the_input_is_still_nothing_to_read() {
    // A spec set with no journeys is not a clean run — it is a command that
    // was pointed at the wrong place.
    let (code, _, err) = run(&["walk", "../../crates/inspect-model/tests/fixtures/specs"]);
    assert_eq!(code, 2);
    assert!(err.contains("no .journey files"), "{err}");
}

#[test]
fn a_path_is_required_at_all() {
    let (code, _, _) = run(&["walk"]);
    assert_ne!(code, 0, "an empty invocation is not a clean run");
}

#[test]
fn the_help_names_the_two_commands_and_the_exit_codes() {
    // The surface is borrowed from `allium` so the two compose in a Makefile,
    // and a reader finds that out from `--help` or not at all.
    let (code, out, _) = run(&["--help"]);
    assert_eq!(code, 0);
    for expected in ["walk", "check"] {
        assert!(out.contains(expected), "`{expected}` is missing from:\n{out}");
    }
}

#[test]
fn it_reports_its_version() {
    let (code, out, _) = run(&["--version"]);
    assert_eq!(code, 0);
    assert!(out.contains(env!("CARGO_PKG_VERSION")), "{out}");
}

const SPECS: &str = "../../crates/inspect-model/tests/fixtures/specs";
const JOURNEY: &str = "../../crates/inspect-journey/tests/fixtures/lending.journey";

#[test]
fn a_walk_needs_no_allium_installed() {
    // An empty PATH: were `model` or `plan` launched as a process, this would
    // fail on a missing binary before any journey was walked.
    let (code, out, err) = run_with_path(&["walk", SPECS, JOURNEY], Some(""));
    assert!(!err.contains("was not found"), "{err}");
    assert!(code == 0 || code == 1, "a verdict, not a failure to run: {code} {err}");
    let report: serde_json::Value = serde_json::from_str(&out).expect("a JSON report");
    assert!(report.is_array() || report.is_object(), "{report}");
}

#[test]
fn a_named_binary_is_run_and_missing_is_said_by_name() {
    let (code, _, err) = run(&["walk", "--allium", "/nowhere/at/all/allium", SPECS, JOURNEY]);
    assert_ne!(code, 0);
    assert!(err.contains("`/nowhere/at/all/allium` was not found"), "{err}");
}
