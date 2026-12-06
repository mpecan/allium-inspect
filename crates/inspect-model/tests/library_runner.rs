//! Can the library stand in for the `allium` process?
//!
//! `LibraryRunner` answers `model` and `plan` with `allium_parser` calls. For
//! that to replace `ProcessRunner`, it has to print what the CLI printed: the
//! recorded document for every fixture spec, and the same graph out of the
//! whole ingestion.

#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use std::path::{Path, PathBuf};

use inspect_model::{
    ALLIUM_PARSER_VERSION,
    ingest::{FileReader, ingest},
    library::LibraryRunner,
    runner::{AlliumRunner, Command, MapRunner},
};
use serde_json::Value;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// Every fixture spec that has a recording, in name order.
fn modules() -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(fixtures().join("cli"))
        .unwrap()
        .filter_map(|entry| {
            let name = entry.unwrap().file_name().into_string().unwrap();
            name.strip_suffix(".model.json").map(str::to_owned)
        })
        .collect();
    found.sort();
    assert!(found.len() > 40, "expected every recorded fixture, found {}", found.len());
    found
}

fn spec(module: &str) -> PathBuf {
    fixtures().join(format!("specs/{module}.allium"))
}

fn recorded(module: &str, command: Command) -> Value {
    let path = fixtures().join(format!("cli/{module}.{command}.json"));
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap()
}

#[test]
fn the_library_prints_the_recorded_model_of_every_fixture() {
    let runner = LibraryRunner::new(FileReader);
    for module in modules() {
        let ours = runner.run(Command::Model, &spec(&module)).unwrap();
        assert_eq!(ours, recorded(&module, Command::Model), "{module}");
    }
}

#[test]
fn the_library_prints_the_recorded_plan_of_every_fixture() {
    let runner = LibraryRunner::new(FileReader);
    for module in modules() {
        let ours = runner.run(Command::Plan, &spec(&module)).unwrap();
        assert_eq!(ours, recorded(&module, Command::Plan), "{module}");
    }
}

#[test]
fn ingesting_through_the_library_builds_the_graph_the_recordings_build() {
    let paths: Vec<PathBuf> = modules().iter().map(|m| spec(m)).collect();
    let library = LibraryRunner::new(FileReader);
    let mut replay = MapRunner::new(library.version().unwrap());
    for (module, path) in modules().iter().zip(&paths) {
        for command in Command::ALL {
            replay = replay.with(command, path.clone(), recorded(module, command));
        }
    }
    let library = ingest(&library, &FileReader, &paths).unwrap();
    let recorded = ingest(&replay, &FileReader, &paths).unwrap();
    assert_eq!(library.graph, recorded.graph);
}

#[test]
fn the_reported_version_is_the_parser_cargo_resolved() {
    // allium-parser does not export its version, so the constant is kept by
    // hand. This is what notices when the pin moves and the constant does not.
    let lock =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock"))
            .unwrap();
    let resolved = lock
        .split("[[package]]")
        .find(|entry| entry.contains("name = \"allium-parser\"\n"))
        .and_then(|entry| entry.lines().find_map(|line| line.strip_prefix("version = \"")))
        .and_then(|rest| rest.strip_suffix('"'))
        .expect("allium-parser in Cargo.lock");
    assert_eq!(ALLIUM_PARSER_VERSION, resolved);
}

#[test]
fn a_parse_diagnostic_is_reported_where_the_cli_reports_it() {
    // The recordings carry no diagnostics, so the shape is checked on a spec
    // that has one: the code, the severity in words, and a 1-based position.
    let dir = std::env::temp_dir().join(format!("library-runner-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("broken.allium");
    std::fs::write(&path, "-- allium: 3\n\nentity Book {\n  title: String\n").unwrap();
    let model = LibraryRunner::new(FileReader).run(Command::Model, &path).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();

    let first = &model["diagnostics"][0];
    assert_eq!(first["severity"], "error", "{model}");
    assert_eq!(first["location"]["file"], path.display().to_string());
    assert!(first["location"]["line"].as_u64().unwrap() >= 3, "{first}");
    assert!(first["location"]["col"].as_u64().unwrap() >= 1, "{first}");
}

/// Against a binary built from the same allium commit, on specs with
/// diagnostics too, which the recordings do not have. Opt-in, since it needs
/// that binary: `ALLIUM_BIN=/path/to/allium cargo nextest run --run-ignored all`.
#[test]
#[ignore = "needs ALLIUM_BIN, a CLI built from the same allium commit"]
fn the_library_prints_what_the_same_allium_binary_prints() {
    use inspect_model::runner::ProcessRunner;
    let binary = std::env::var("ALLIUM_BIN").expect("ALLIUM_BIN names an allium binary");
    let process = ProcessRunner::new(binary);
    let library = LibraryRunner::new(FileReader);

    let dir = std::env::temp_dir().join(format!("library-vs-binary-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let broken = [
        ("unclosed", "-- allium: 3\n\nentity Book {\n  title: String\n"),
        ("stray", "-- allium: 3\n\nentity Book {\n  title: String\n}\n}\nrule {\n"),
        ("unicode", "-- allium: 3\n-- café — naïve\nentity Bök {\n  títle: String\n  ???\n}\n"),
    ];
    let mut paths: Vec<PathBuf> = modules().iter().map(|m| spec(m)).collect();
    for (name, text) in broken {
        let path = dir.join(format!("{name}.allium"));
        std::fs::write(&path, text).unwrap();
        paths.push(path);
    }
    let mut with_diagnostics = 0;
    for path in &paths {
        for command in Command::ALL {
            let theirs = process.run(command, path).unwrap();
            let ours = library.run(command, path).unwrap();
            // Byte for byte as printed, not only equal as values: key order is
            // part of what the plan pass reads.
            assert_eq!(ours.to_string(), theirs.to_string(), "{command} {}", path.display());
            if theirs["diagnostics"].as_array().is_some_and(|d| !d.is_empty()) {
                with_diagnostics += 1;
            }
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(with_diagnostics >= 4, "only {with_diagnostics} documents had diagnostics");
}
