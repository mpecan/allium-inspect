//! What a step touched in the specification, as the graph's own ids.
//!
//! The walk has always known which rules an act woke and what they made; the
//! report kept only its sentences about them. These say the ids reach the
//! report, that they are ids the graph has, and that how each was touched is
//! the simulator's answer rather than a guess.

#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{CLEANUP, FACING, LENDING, SIBLINGS};
use inspect_journey::{Touch, Touched, Walk, parse, walk};

fn walked(source: &str, at: usize) -> (Walk, inspect_model::SpecGraph) {
    walked_in(LENDING, source, at)
}

fn walked_in(modules: &[&str], source: &str, at: usize) -> (Walk, inspect_model::SpecGraph) {
    let journeys = parse(source).expect("the journey parses");
    let (graph, program, sources) = common::library(modules);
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
fn a_rule_the_clock_left_undecided_is_named_undecided() {
    // A fortnight on, `LoanFallsOverdue` could not be decided — the step says
    // so — and the route must name it, not come back empty.
    let (walk, _) = walked(BORROWING, 0);
    let waiting = &walk.steps[1];
    assert!(
        waiting.touched.contains(&touch("lending::rule::LoanFallsOverdue", Touched::Undecided)),
        "{:?}",
        waiting.touched
    );
    assert!(waiting.touched.iter().all(|touch| touch.how != Touched::Fired));
}

const CLEANUP_JOURNEYS: &str = include_str!("fixtures/cleanup.journey");

fn named(source: &str, name: &str) -> usize {
    parse(source)
        .expect("parses")
        .iter()
        .position(|journey| journey.name == name)
        .expect("the fixture has the journey")
}

#[test]
fn rules_that_were_not_due_when_the_clock_moved_are_not_called_refused() {
    // Moving the clock wakes every state rule on an entity, and each whose
    // `when` is false comes back refused. None of them was due; listing them
    // under "refused by the spec" sends a reader to fix rules that are fine.
    let at = named(CLEANUP_JOURNEYS, "ADeliveryCleanedUpHasNoTimeoutToCheck");
    let (walk, _) = walked_in(CLEANUP, CLEANUP_JOURNEYS, at);
    let step = &walk.steps[0];
    assert!(step.touched.contains(&touch("cleanup::rule::Cleanup", Touched::Fired)));
    assert!(step.touched.iter().all(|touch| touch.how != Touched::Refused), "{:?}", step.touched);
}

#[test]
fn a_rule_left_undecided_by_a_race_is_named_undecided() {
    let at = named(CLEANUP_JOURNEYS, "AParcelOnAClosedRouteRacesGivingUp");
    let (walk, _) = walked_in(CLEANUP, CLEANUP_JOURNEYS, at);
    let all: Vec<&Touch> = walk.steps.iter().flat_map(|step| &step.touched).collect();
    assert!(all.contains(&&touch("cleanup::rule::GiveUp", Touched::Undecided)), "{all:?}");
}

#[test]
fn a_rule_that_fired_with_part_of_it_unapplied_says_so() {
    let source = include_str!("fixtures/siblings.journey");
    let at = named(source, "TwoPaintersOneLamp");
    let (walk, _) = walked_in(SIBLINGS, source, at);
    let all: Vec<&Touch> = walk.steps.iter().flat_map(|step| &step.touched).collect();
    assert!(all.iter().any(|touch| touch.how == Touched::FiredInPart), "{all:?}");
}

const AT_A_SURFACE: &str = "\
journey Closed {
    cast:
        bob: User
    given:
        bob.is_admin = false
        bob.flag = false
    1. they try a surface that does not face them
        bob does Flip(bob) on AdminPanel
        then Flip does not fire
}

journey Unsettled {
    cast:
        bob: User
    given:
        bob.flag = false
    1. they try one nobody can say faces them
        bob cannot do Lock(bob) on AdminPanel
        then Lock does not fire
}
";

#[test]
fn an_act_a_closed_surface_undid_fired_nothing_and_made_nothing() {
    // The act is tried to learn what it would wake, and put back. What it woke
    // did not fire — the step says `Flip` does not — so the route must not.
    let (walk, _) = walked_in(FACING, AT_A_SURFACE, 0);
    assert_eq!(
        walk.steps[0].touched,
        [
            touch("admins::trigger::Flip", Touched::SetOff),
            touch("admins::rule::Flip", Touched::Refused),
        ]
    );
}

#[test]
fn an_act_an_unsettled_surface_undid_is_undecided_not_fired() {
    let (walk, _) = walked_in(FACING, AT_A_SURFACE, 1);
    assert_eq!(
        walk.steps[0].touched,
        [
            touch("admins::trigger::Lock", Touched::SetOff),
            touch("admins::rule::Lock", Touched::Undecided),
        ]
    );
}

#[test]
fn a_rule_the_spec_refuses_is_named_as_refused_not_left_out() {
    let source = "\
journey AMemberIsAtTheirLimit {
    cast:
        ada:  Member
        copy: catalogue/Copy

    given:
        ada.is_at_limit = true
        copy.status = available

    1. they cannot borrow it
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
