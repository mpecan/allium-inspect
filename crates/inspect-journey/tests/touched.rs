//! What a step touched in the specification, as the graph's own ids.
//!
//! The walk has always known which rules an act woke and what they made; the
//! report kept only its sentences about them. These say the ids reach the
//! report, that they are ids the graph has, and that how each was touched is
//! the simulator's answer rather than a guess.

#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::LENDING;
use inspect_journey::{Touch, Touched, Walk, parse, walk};

fn walked(source: &str, at: usize) -> (Walk, inspect_model::SpecGraph) {
    let journeys = parse(source).expect("the journey parses");
    let (graph, program, sources) = common::library(LENDING);
    let walked = walk(&journeys[at], &journeys, &graph, &program, &sources);
    (walked, graph)
}

fn touch(node: &str, how: Touched) -> Touch {
    Touch { node: node.to_owned(), how }
}

const BORROWING: &str = include_str!("fixtures/lending.journey");

#[test]
fn a_step_names_the_trigger_it_set_off_the_rule_that_fired_and_what_it_made() {
    let (walk, _) = walked(BORROWING, 0);
    let borrowing = &walk.steps[0];
    assert_eq!(
        borrowing.touched,
        [
            touch("lending::trigger::MemberBorrows", Touched::SetOff),
            touch("lending::rule::BorrowCopy", Touched::Fired),
            touch("lending::entity::Loan", Touched::Created),
            // And what that set off in turn: the whole cascade is the step's,
            // in the order the engine ran it.
            touch("lending::trigger::CopyBorrowed", Touched::SetOff),
            touch("lending::rule::NoteTheBorrowing", Touched::Fired),
            touch("lending::entity::Notice", Touched::Created),
        ]
    );
    let returning = &walk.steps[2];
    assert!(
        returning.touched.contains(&touch("lending::rule::ReturnCopy", Touched::Fired)),
        "{:?}",
        returning.touched
    );
}

#[test]
fn a_step_that_only_lets_time_pass_touches_only_what_the_clock_woke() {
    // A fortnight with nothing falling due: no act, so no trigger set off,
    // and nothing may be listed as fired that did not fire.
    let (walk, _) = walked(BORROWING, 0);
    let waiting = &walk.steps[1];
    assert!(
        waiting.touched.iter().all(|touch| touch.how != Touched::Fired),
        "{:?}",
        waiting.touched
    );
    assert!(!waiting.touched.iter().any(|touch| touch.how == Touched::SetOff));
}

#[test]
fn a_rule_the_spec_refuses_is_named_as_refused_not_left_out() {
    let source = "\
journey SheIsAtHerLimit {
    cast:
        ada:  Member
        copy: catalogue/Copy

    given:
        ada.is_at_limit = true
        copy.status = available

    1. she cannot borrow it
        ada cannot do MemberBorrows(ada, copy) on MemberShelf
}
";
    let (walk, _) = walked(source, 0);
    assert_eq!(
        walk.steps[0].touched,
        [
            touch("lending::trigger::MemberBorrows", Touched::SetOff),
            touch("lending::rule::BorrowCopy", Touched::Refused),
        ]
    );
}

#[test]
fn every_id_a_walk_reports_is_one_the_graph_has() {
    // An id the canvas cannot find would be a step pointing at nothing.
    for at in 0..parse(BORROWING).expect("parses").len() {
        let (walk, graph) = walked(BORROWING, at);
        for step in &walk.steps {
            for touched in &step.touched {
                assert!(
                    graph.nodes.iter().any(|node| node.id.as_str() == touched.node),
                    "{} step {}: {} is not in the graph",
                    walk.name,
                    step.number,
                    touched.node
                );
            }
        }
    }
}

#[test]
fn a_construct_touched_twice_the_same_way_is_listed_once() {
    let (walk, _) = walked(BORROWING, 0);
    for step in &walk.steps {
        let mut seen = step.touched.clone();
        seen.sort_by(|a, b| (&a.node, a.how).cmp(&(&b.node, b.how)));
        seen.dedup();
        assert_eq!(seen.len(), step.touched.len(), "step {}: {:?}", step.number, step.touched);
    }
}
