//! A journey written wrong two floors down, as the journeys standing on it say
//! it.
//!
//! The note that says what is wrong travels up (`Walk::carried`), and the
//! verdict does too, as undecided. What must not travel up is the *blame*: a
//! journey with nothing wrong in its file is not told that a line of it is
//! miswritten, and is not told the specification fails to support where it
//! begins when the only cause is a typo in another journey's file.

#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::LENDING;
use inspect_journey::{Verdict, Walk, as_json, parse, render, walk};

const CHAIN: &str = "\
journey Setup {
    uses: Missing
}

journey Middle {
    after: Setup
}

journey Consumer {
    after: Middle
}";

fn walked(name: &str) -> Walk {
    let journeys = parse(CHAIN).expect("the journeys parse");
    let (graph, program, sources) = common::library(LENDING);
    let journey = journeys.iter().find(|journey| journey.name == name).expect("named");
    walk(journey, &journeys, &graph, &program, &sources)
}

/// Only the journey that wrote the line prints it under its own header as
/// miswritten; the ones on top of it have no such line.
#[test]
fn the_text_report_prints_a_carried_note_only_where_it_was_written() {
    let setup = render(&[walked("Setup")]);
    assert!(setup.contains("miswritten  uses Missing"), "{setup}");
    for name in ["Middle", "Consumer"] {
        let report = render(&[walked(name)]);
        assert!(!report.contains("miswritten  uses Missing"), "{name}:\n{report}");
    }
}

/// The JSON lists a journey's own notes as its notes. What came up from below
/// is said, but marked as carried, so a reader of the JSON is not sent to a
/// line this journey does not have.
#[test]
fn the_json_marks_a_carried_note_as_carried() {
    let json = as_json(&[walked("Middle")]);
    let notes = json[0]["notes"].as_array().expect("notes");
    assert!(
        notes.iter().all(|note| note["verdict"] != "miswritten" || note["carried"] == true),
        "{json:#}"
    );
    let setup = as_json(&[walked("Setup")]);
    let own = setup[0]["notes"].as_array().expect("notes");
    assert!(own.iter().any(|note| note["verdict"] == "miswritten"), "{setup:#}");
    assert!(own.iter().all(|note| note.get("carried").is_none()), "{setup:#}");
}

/// Consumer's ground is undecided only because Setup is written wrong. Saying
/// it "begins somewhere the spec does not fully support" sends its reader to
/// the `.allium` files for a typo in a `.journey` file.
#[test]
fn a_ground_undecided_by_a_mistake_below_says_so() {
    let consumer = walked("Consumer");
    assert_eq!(consumer.ground[0].verdict, Verdict::Undecided);
    assert!(consumer.ground[0].written_wrong_below(), "{:#?}", consumer.ground);
    let report = render(&[consumer]);
    assert!(!report.contains("does not fully support"), "{report}");
    assert!(report.contains("a journey below it is written wrong"), "{report}");

    // One floor down the ground itself is the one written wrong, and says so
    // as it always did.
    let middle = walked("Middle");
    assert!(!middle.ground[0].written_wrong_below(), "it is itself, not below");
    let report = render(&[middle]);
    assert!(report.contains("it is written wrong — fix its journey file first"), "{report}");
}
