//! A duration in calendar units (issue #41).
//!
//! `keep: Duration = 13.months` was "a default this simulator cannot read",
//! and every rule woken by the clock that read it came back undecided — even
//! where its deadline was `null`, which is no deadline whatever a month is.
//! Now a length in months is read as months: moved from a date, on the
//! calendar, with nothing assumed; weighed against days with no date to
//! anchor it, at 30 days to a month — and the step says it assumed that.
//!
//! Against the recorded `allium` output and the real simulator.

#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::RETENTION;
use inspect_journey::{Verdict, Walk, parse, walk};

const AS_FILED: &str = include_str!("fixtures/retention.journey");

fn walked(name: &str) -> Walk {
    let journeys = parse(AS_FILED).expect("the journeys parse");
    let journey = journeys
        .iter()
        .find(|journey| journey.name == name)
        .unwrap_or_else(|| panic!("no journey {name}"));
    let (graph, program, sources) = common::library(RETENTION);
    walk(journey, &journeys, &graph, &program, &sources)
}

fn details(walk: &Walk) -> Vec<(Verdict, String, Option<String>)> {
    walk.steps
        .iter()
        .flat_map(|step| step.outcomes.iter())
        .map(|outcome| (outcome.verdict, outcome.about.clone(), outcome.detail.clone()))
        .collect()
}

fn all_held(walk: &Walk) {
    for step in &walk.steps {
        assert_eq!(
            step.verdict(),
            Verdict::Specified,
            "step {}: {:#?}",
            step.number,
            details(walk)
        );
    }
}

/// The reproduction as filed: a `null` deadline moved by a config default in
/// months has not passed.
#[test]
fn a_null_deadline_moved_by_a_calendar_default_is_not_due() {
    all_held(&walked("ArchivesAfterKeep"));
}

/// The same with the period written in the rule, in years.
#[test]
fn a_null_deadline_moved_by_a_calendar_literal_is_not_due() {
    all_held(&walked("ALedgerNobodyOpenedIsNeverPurged"));
}

/// Closed on 1 January and kept thirteen months: not archived on day 395,
/// archived on day 396 — 1 February a year on, on the calendar — with
/// nothing assumed on the way.
#[test]
fn a_real_calendar_deadline_falls_on_the_calendar() {
    let walk = walked("AClosedOrderMeetsACalendarPeriod");
    all_held(&walk);
    assert!(walk.steps.iter().all(|step| step.assumed.is_empty()), "{:#?}", walk.steps);
}

/// Closed on 31 January and kept a month: due on 28 February, not 3 March.
#[test]
fn a_month_from_the_thirty_first_is_the_end_of_february() {
    all_held(&walked("AMonthFromTheThirtyFirst"));
}

/// `after 1.month` from 1 January is thirty-one days on, and `now - 1.month`
/// a month back on the calendar.
#[test]
fn the_clock_moves_by_calendar_months() {
    let walk = walked("TheClockMovesByCalendarMonths");
    all_held(&walk);
    assert!(walk.steps[0].assumed.is_empty(), "{:#?}", walk.steps[0].assumed);
}

/// A `then` weighing months against days holds by the convention, and the
/// step says which line assumed it and what.
#[test]
fn a_journey_comparison_by_convention_says_so() {
    let walk = walked("AJourneyComparisonByConvention");
    all_held(&walk);
    let assumed = &walk.steps[0].assumed;
    assert_eq!(assumed.len(), 1, "{assumed:#?}");
    assert_eq!(assumed[0].expression.as_deref(), Some("config.keep = 390.days"));
    assert_eq!(assumed[0].convention, inspect_sim::calendar::CONVENTION);
}

/// A rule the clock fires on a condition decided by the convention: the
/// step holds, says what it assumed, and the report shows it.
#[test]
fn a_rule_deciding_by_convention_says_so() {
    let walk = walked("ARuleDecidingByConventionSaysSo");
    all_held(&walk);
    let assumed = &walk.steps[0].assumed;
    assert!(
        assumed.iter().any(|it| it.expression.as_deref() == Some("Plan.term < 365.days")),
        "{assumed:#?}"
    );
    let report = inspect_journey::render(std::slice::from_ref(&walk));
    assert!(report.contains("assumed  Plan.term < 365.days"), "{report}");
    assert!(report.contains(inspect_sim::calendar::CONVENTION), "{report}");
}

/// A rule the convention holds back says so as well: a reader told the
/// convention was used only when the answer was *yes* would take every *no*
/// for a computed one.
#[test]
fn a_rule_held_back_by_convention_says_so() {
    let walk = walked("ARuleHeldBackByConventionSaysSo");
    all_held(&walk);
    let assumed = &walk.steps[0].assumed;
    assert!(
        assumed.iter().any(|it| it.expression.as_deref() == Some("Plan.term < 365.days")),
        "{assumed:#?}"
    );
    let report = inspect_journey::render(std::slice::from_ref(&walk));
    assert!(report.contains("assumed  Plan.term < 365.days"), "{report}");
}

/// What held before still holds, and assumes nothing.
#[test]
fn what_held_before_assumes_nothing() {
    for name in
        ["ArchivesAfterKeep", "ALedgerNobodyOpenedIsNeverPurged", "APeriodRestatedInDaysIsDecided"]
    {
        let walk = walked(name);
        all_held(&walk);
        assert!(walk.steps.iter().all(|step| step.assumed.is_empty()), "{name}");
    }
}

/// A journey that states the period in days gets an answer either side of it.
#[test]
fn a_period_restated_in_days_is_decided() {
    all_held(&walked("APeriodRestatedInDaysIsDecided"));
}

/// A clock moved past the end of the calendar is undecided, and says why.
#[test]
fn a_clock_moved_past_the_end_of_the_calendar_says_so() {
    const PAST: &str = "journey PastTheEnd {
    cast:
        o: Order
    given:
        o.closed_at = null
        o.archived = false
    1. an age passes
        after 300000000.years
}
";
    let journeys = parse(PAST).expect("the journey parses");
    let (graph, program, sources) = common::library(RETENTION);
    let walk = walk(&journeys[0], &journeys, &graph, &program, &sources);
    let found = details(&walk);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].0, Verdict::Undecided, "{found:#?}");
    assert_eq!(
        found[0].2.as_deref(),
        Some("moving the clock by 300000000.years runs past the end of the calendar")
    );
}
