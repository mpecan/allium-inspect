//! The engine reads a bundle into the same spec the server reads from disk.
//!
//! A published page shows the outline the export wrote and asks this engine
//! for steps and searches. If the two read the spec differently, a step would
//! describe one spec under a picture of another, so the first test here is the
//! one everything else rests on.

#![allow(clippy::expect_used)]

use std::path::{Path, PathBuf};

use inspect_engine::{Bundle, Engine, SpecFile};
use inspect_model::{FileReader, LibraryRunner, ingest};

const FIXTURES: &str = "../inspect-model/tests/fixtures/specs";

fn fixture_paths() -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(FIXTURES)
        .expect("the fixtures are listable")
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "allium"))
        .collect();
    paths.sort();
    paths
}

fn bundle_of(paths: &[PathBuf]) -> Bundle {
    Bundle {
        digest: "exported".to_owned(),
        files: paths
            .iter()
            .map(|path| SpecFile {
                path: path.to_string_lossy().into_owned(),
                text: std::fs::read_to_string(path).expect("a fixture is readable"),
            })
            .collect(),
    }
}

fn engine() -> Engine {
    Engine::read(bundle_of(&fixture_paths())).expect("the fixtures read")
}

#[test]
fn the_engine_reads_the_spec_the_server_reads_from_disk() {
    let paths = fixture_paths();
    assert!(paths.len() > 40, "the whole fixture set, not a corner of it");
    let from_disk = ingest(&LibraryRunner::new(FileReader), &FileReader, &paths)
        .expect("the fixtures ingest from disk")
        .graph;
    let from_bundle = Engine::read(bundle_of(&paths)).expect("the bundle reads");
    assert_eq!(from_bundle.graph(), &from_disk);
}

#[test]
fn a_search_carries_the_digest_it_was_given_not_one_it_computed() {
    let found = engine().symbols("Loan", None, None).expect("a search");
    assert_eq!(found.digest, "exported");
    assert!(!found.symbols.is_empty(), "`Loan` names constructs in the fixtures");
}

#[test]
fn a_search_reads_scope_and_limit_as_the_route_does() {
    let engine = engine();
    let one = engine.symbols("Loan", Some("all"), Some(1)).expect("a search");
    assert_eq!(one.symbols.len(), 1, "the limit is applied");
    let refused = engine.symbols("Loan", Some("everything"), None).expect_err("a bad scope");
    assert_eq!(refused, "`scope` must be `all` or `text`, not `everything`");
}

#[test]
fn a_spec_that_cannot_be_read_is_refused_with_the_reason() {
    let refused = Engine::read(Bundle { digest: String::new(), files: Vec::new() })
        .expect_err("no specs at all");
    assert!(!refused.is_empty());
}

#[test]
fn a_step_is_taken_from_the_setup_it_offers() {
    let engine = engine();
    let setup = engine.setup();
    let offered = setup
        .triggers
        .iter()
        .find(|fireable| fireable.trigger == "MemberBorrows")
        .expect("the lending fixture offers `MemberBorrows`");
    let event = serde_json::from_value(serde_json::json!({
        "trigger": offered.trigger,
        "module": offered.module,
        "arguments": {},
    }))
    .expect("an event");
    let outcome = engine.step(&setup.world, &event);
    let as_json = serde_json::to_value(&outcome).expect("an outcome is JSON");
    assert!(
        as_json["rules"].as_array().is_some_and(|rules| !rules.is_empty()),
        "a rule wakes on `MemberBorrows`: {as_json}"
    );
}

#[test]
fn the_fixtures_path_is_where_this_test_expects() {
    // Paths are relative to the crate, as cargo runs tests. A move that broke
    // this would otherwise read as an engine bug.
    assert!(Path::new(FIXTURES).is_dir());
}
