//! Durations in calendar units, read from a spec's own words (issue #41).
//!
//! Two answers, and the line between them is the point:
//!
//! - **A date anchors the months**: `closed_at + 13.months` is computed on the
//!   calendar, exactly, and nothing is noted.
//! - **Nothing does**: `1.month < 31.days` is decided at 30 days to a month,
//!   and the answer carries an [`Assumption`] naming the expression — the
//!   same way every unknown carries an `Unresolved`. A convention nobody
//!   reports is a guess.
//!
//! Read from source, so the assumption's expression is the author's own text.

#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use allium_parser::ast::{BlockItemKind, Decl, Expr};
use inspect_sim::{
    Assumption, Duration, Truth, Value,
    calendar::{self, CONVENTION},
    eval::{Env, eval},
    seed,
    world::World,
};
use proptest::prelude::*;

const DAY: i64 = 86_400_000;

const SOURCE: &str = "-- allium: 3
-- Probes \u{2014} each `requires` below is read on its own.

rule Probe {
    when: Probe()
    requires: 13.months
    requires: closed_at + 1.month
    requires: leap + 1.year
    requires: 12.months = 1.year
    requires: 1.month = 30.days
    requires: 1.month < 31.days
    requires: 1.year = 365.days
    requires: 1.year < 365.days
    requires: 30.days in {1.month}
    requires: closed_at + config.keep <= now
    requires: 1.month != 30.days
    requires: {1.month, 2.days} - 30.days
    requires: 2.months + 1.day > 1.month
    requires: now - 1.month
    requires: now - closed_at >= config.keep
    requires: config.keep <= now - closed_at
    requires: now - closed_at = 1.month
}
";

/// The `requires` clauses of [`SOURCE`], in order.
fn clauses() -> Vec<Expr> {
    allium_parser::parse(SOURCE)
        .module
        .declarations
        .into_iter()
        .filter_map(|declaration| match declaration {
            Decl::Block(block) => Some(block),
            _ => None,
        })
        .flat_map(|block| block.items)
        .filter_map(|item| match item.kind {
            BlockItemKind::Clause { keyword, value } if keyword == "requires" => Some(value),
            _ => None,
        })
        .collect()
}

/// Milliseconds at midnight on a date.
fn on(year: i128, month: u32, day: u32) -> i64 {
    i64::try_from(calendar::days_from_civil(year, month, day)).unwrap() * DAY
}

/// A world on `now`, with `config.keep` set from its spec text.
fn world(now: i64) -> World {
    let mut world = World::new();
    world.now = now;
    world.set_config(
        "probe",
        "keep",
        seed::literal("13.months").expect("`13.months` is a duration this simulator reads"),
    );
    world
}

/// Clause `index`, read in `world`: its value, and what it assumed.
fn read_in(index: usize, world: &World) -> (Value, Vec<Assumption>) {
    let env = Env::new(world, "probe", SOURCE)
        .bind("closed_at", Value::Timestamp(on(1970, 1, 31)))
        .bind("leap", Value::Timestamp(on(1972, 2, 29)));
    let evaluated = eval(&clauses()[index], &env);
    assert!(
        !evaluated.value.holds_unknown(),
        "clause {index} is decided: {:?}",
        evaluated.unresolved
    );
    (evaluated.value, env.notes().take())
}

fn read(index: usize) -> (Value, Vec<Assumption>) {
    read_in(index, &world(0))
}

/// The one assumption a clause made, quoting `expression`.
fn noted(expression: &str) -> Vec<Assumption> {
    let start = SOURCE.find(expression).expect("the expression is in the source");
    // A byte offset, counted past the em-dash above: stipulation 4.
    assert!(!SOURCE[..start].is_ascii());
    let span = inspect_model::Span::new(start, start + expression.len());
    vec![Assumption {
        convention: CONVENTION.to_owned(),
        expression: Some(expression.to_owned()),
        span: Some(span),
    }]
}

#[test]
fn a_length_in_months_is_read() {
    assert_eq!(read(0), (Value::Duration(Duration::of_months(13)), Vec::new()));
}

#[test]
fn a_month_from_the_thirty_first_of_january_is_the_end_of_february() {
    assert_eq!(read(1), (Value::Timestamp(on(1970, 2, 28)), Vec::new()));
}

#[test]
fn a_year_from_the_twenty_ninth_of_february_is_the_twenty_eighth() {
    assert_eq!(read(2), (Value::Timestamp(on(1973, 2, 28)), Vec::new()));
}

#[test]
fn twelve_months_are_a_year_exactly() {
    assert_eq!(read(3), (Value::Bool(true), Vec::new()));
}

#[test]
fn a_month_is_thirty_days_by_convention_and_says_so() {
    assert_eq!(read(4), (Value::Bool(true), noted("1.month = 30.days")));
    assert_eq!(read(5), (Value::Bool(true), noted("1.month < 31.days")));
    assert_eq!(read(10), (Value::Bool(false), noted("1.month != 30.days")));
}

#[test]
fn a_year_is_three_hundred_and_sixty_days_by_convention_not_three_hundred_and_sixty_five() {
    assert_eq!(read(6), (Value::Bool(false), noted("1.year = 365.days")));
    assert_eq!(read(7), (Value::Bool(true), noted("1.year < 365.days")));
}

#[test]
fn membership_by_convention_says_so() {
    assert_eq!(read(8), (Value::Bool(true), noted("30.days in {1.month}")));
}

#[test]
fn taking_away_by_convention_says_so() {
    let (value, assumed) = read(11);
    assert_eq!(value, Value::Set(vec![Value::Duration(Duration::of_millis(2 * DAY))]));
    assert_eq!(assumed, noted("{1.month, 2.days} - 30.days"));
}

#[test]
fn an_answer_no_month_length_could_change_assumes_nothing() {
    assert_eq!(read(12), (Value::Bool(true), Vec::new()));
}

#[test]
fn the_clock_moves_back_by_calendar_months() {
    assert_eq!(
        read_in(13, &world(on(1970, 3, 31))),
        (Value::Timestamp(on(1970, 2, 28)), Vec::new())
    );
}

/// 31 January 1970 and thirteen months is 28 February 1971 — the day
/// clamped to the shorter month — and not some number of days counted out.
#[test]
fn a_calendar_deadline_falls_on_the_calendar() {
    let deadline = on(1971, 2, 28);
    assert_eq!(read_in(9, &world(deadline - 1)), (Value::Bool(false), Vec::new()));
    assert_eq!(read_in(9, &world(deadline)), (Value::Bool(true), Vec::new()));
}

/// Two timestamps subtracted are counted from the earlier one, so the same
/// deadline written as a difference falls on the same day, on the calendar,
/// with nothing assumed: `now - closed_at >= keep` is `closed_at + keep <=
/// now`. Taken at thirty days a month, the difference fired days early.
#[test]
fn a_difference_of_two_dates_is_weighed_on_the_calendar() {
    let deadline = on(1971, 2, 28);
    for day in -10..=2 {
        let now = deadline + day * DAY;
        let (added, nothing) = read_in(9, &world(now));
        assert!(nothing.is_empty());
        assert_eq!(added, Value::Bool(day >= 0), "day {day}");
        assert_eq!(read_in(14, &world(now)), (added.clone(), Vec::new()), "day {day}");
        assert_eq!(read_in(15, &world(now)), (added, Vec::new()), "day {day}");
    }
    // A month from 31 January 1970 is 28 February, twenty-eight days on.
    assert_eq!(read_in(16, &world(on(1970, 2, 28))), (Value::Bool(true), Vec::new()));
    assert_eq!(read_in(16, &world(on(1970, 3, 2))), (Value::Bool(false), Vec::new()));
}

#[test]
fn the_same_reading_twice_is_byte_identical() {
    let once = serde_json::to_string(&read(7)).unwrap();
    let twice = serde_json::to_string(&read(7)).unwrap();
    assert_eq!(once, twice);
}

// --- the convention, over every pair --------------------------------------

proptest! {
    /// Every comparison of two lengths is decided; it assumed the convention
    /// exactly when months and fixed time pull opposite ways; and its answer
    /// is the one the convention gives.
    #[test]
    fn every_comparison_is_decided_and_says_when_it_relied_on_the_convention(
        left in (0i64..30, 0i64..400),
        right in (0i64..30, 0i64..400),
        op in 0usize..6,
    ) {
        let length = |(months, days): (i64, i64)| Duration { months, millis: days * DAY };
        let (a, b) = (length(left), length(right));
        let operators = ["=", "!=", "<", "<=", ">", ">="];
        let spelled = |(months, days): (i64, i64)| match (months, days) {
            (0, days) => format!("{days}.days"),
            (months, 0) => format!("{months}.months"),
            (months, days) => format!("{months}.months + {days}.days"),
        };
        let written = format!("{} {} {}", spelled(left), operators[op], spelled(right));
        let source = format!("-- allium: 3\nrule P {{\n    when: P()\n    requires: {written}\n}}\n");
        let clause = allium_parser::parse(&source)
            .module
            .declarations
            .into_iter()
            .filter_map(|declaration| match declaration {
                Decl::Block(block) => Some(block),
                _ => None,
            })
            .flat_map(|block| block.items)
            .find_map(|item| match item.kind {
                BlockItemKind::Clause { keyword, value } if keyword == "requires" => Some(value),
                _ => None,
            })
            .unwrap();
        let world = World::new();
        let env = Env::new(&world, "p", &source);
        let evaluated = eval(&clause, &env);
        let truth = evaluated.truth();
        prop_assert_ne!(truth, Truth::Unknown, "{} is decided: {:?}", written, evaluated.unresolved);

        let months = a.months - b.months;
        let days = (a.millis - b.millis) / DAY;
        let pulls_apart = months.signum() * days.signum() < 0;
        let assumed = env.notes().take();
        prop_assert_eq!(!assumed.is_empty(), pulls_apart, "{}", written);
        if pulls_apart {
            prop_assert_eq!(assumed[0].convention.as_str(), CONVENTION);
        }

        let by_convention = (months * 30 + days).cmp(&0);
        let expected = match op {
            0 => by_convention.is_eq(),
            1 => by_convention.is_ne(),
            2 => by_convention.is_lt(),
            3 => by_convention.is_le(),
            4 => by_convention.is_gt(),
            _ => by_convention.is_ge(),
        };
        prop_assert_eq!(truth, Truth::from_bool(expected), "{}", written);
    }
}

// --- the note reaches what a step reports ---------------------------------

/// The recorded `retention` fixture, ingested exactly as the server does.
fn retention() -> (inspect_model::SpecGraph, inspect_model::Program, inspect_sim::Sources) {
    retention_with("")
}

/// [`retention`], with `more` written at the end of the spec.
///
/// Rules come from `parse`, which is the library's, so a rule added here is
/// read as the server would read it; the recorded `model` and `plan` still
/// describe the same entities.
fn retention_with(
    more: &str,
) -> (inspect_model::SpecGraph, inspect_model::Program, inspect_sim::Sources) {
    use inspect_model::{Command, Ingestion, MemoryReader, ingest, runner::MapRunner};
    let root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../inspect-model/tests/fixtures");
    let read = |path: &std::path::Path| std::fs::read_to_string(path).unwrap();
    let path = root.join("specs/retention.allium");
    let mut runner = MapRunner::new(read(&root.join("cli/VERSION")).trim());
    for command in Command::ALL {
        let document = read(&root.join(format!("cli/retention.{command}.json")));
        runner = runner.with(command, &path, serde_json::from_str(&document).unwrap());
    }
    let text = read(&path) + more;
    let sources = std::collections::BTreeMap::from([("retention".to_owned(), text.clone())]);
    let reader = MemoryReader::default().with(&path, text);
    let Ingestion { graph, program } = ingest(&runner, &reader, &[path]).unwrap();
    (graph, program, sources)
}

/// A plan whose term is `1.year`: under 365 days at 360 to a year.
#[test]
fn a_rule_listing_and_invariant_decided_by_convention_each_say_so() {
    let (graph, program, sources) = retention();
    let mut world = seed::seed(&graph);
    let plan = world.create("Plan", "retention");
    world.set_field(&plan, "term", seed::literal("1.year").unwrap());
    world.set_field(&plan, "short", Value::Bool(false));

    let listed = inspect_sim::enabled(&graph, &program, &sources, &world);
    let shorten = listed.iter().find(|rule| rule.name == "Shorten").expect("listed");
    assert_eq!(shorten.over, [Value::Ref(plan.clone())]);
    let quoted = |assumed: &[Assumption]| -> Vec<String> {
        assumed.iter().filter_map(|it| it.expression.clone()).collect()
    };
    assert_eq!(quoted(&shorten.assumed), ["Plan.term < 365.days"]);

    let mut event = inspect_sim::Event::new(&shorten.trigger, "retention");
    event.arguments.insert(shorten.binding.clone(), Value::Ref(plan.clone()));
    let outcome = inspect_sim::step(&graph, &program, &sources, &world, &event);
    let rule = outcome.rules.iter().find(|rule| rule.name == "Shorten").expect("woken");
    assert_eq!(rule.disposition, inspect_sim::Disposition::Fired, "{rule:#?}");
    assert_eq!(quoted(&rule.requires[0].assumed), ["Plan.term < 365.days"]);
    assert!(rule.requires[1].assumed.is_empty(), "{rule:#?}");
    assert_eq!(quoted(&rule.assumed), ["Plan.term < 365.days"]);
    assert!(rule.unresolved.is_empty(), "{rule:#?}");

    let invariant =
        outcome.invariants.iter().find(|it| it.name == "TermsAreUnderTwoYears").expect("checked");
    assert_eq!(invariant.truth, Truth::True);
    assert_eq!(quoted(&invariant.assumed), ["p.term < 730.days"]);
    assert_eq!(invariant.assumed[0].convention, CONVENTION);
}

/// A term in days is exact, and the same rule says nothing.
#[test]
fn a_term_in_days_assumes_nothing() {
    let (graph, program, sources) = retention();
    let mut world = seed::seed(&graph);
    let plan = world.create("Plan", "retention");
    world.set_field(&plan, "term", seed::literal("300.days").unwrap());
    world.set_field(&plan, "short", Value::Bool(false));
    let listed = inspect_sim::enabled(&graph, &program, &sources, &world);
    let shorten = listed.iter().find(|rule| rule.name == "Shorten").expect("listed");
    assert!(shorten.assumed.is_empty());
}

/// A plan of `1.year`, and the event that wakes every rule on `Plan`.
fn a_year_plan(
    graph: &inspect_model::SpecGraph,
) -> (World, inspect_sim::EntityId, inspect_sim::Event) {
    let mut world = seed::seed(graph);
    let plan = world.create("Plan", "retention");
    world.set_field(&plan, "term", seed::literal("1.year").unwrap());
    world.set_field(&plan, "short", Value::Bool(true));
    let mut event = inspect_sim::Event::new("Plan", "retention");
    event.arguments.insert("plan".to_owned(), Value::Ref(plan.clone()));
    (world, plan, event)
}

/// The assumption `expression`, at the span it has in `source`.
fn quoted_in(source: &str, expression: &str) -> Assumption {
    let start = source.find(expression).expect("the expression is in the source");
    Assumption {
        convention: CONVENTION.to_owned(),
        expression: Some(expression.to_owned()),
        span: Some(inspect_model::Span::new(start, start + expression.len())),
    }
}

/// What a `let` and an `ensures` decided by the convention is the rule's,
/// and no precondition's: neither is a reason any clause held.
#[test]
fn a_let_and_an_ensures_decided_by_convention_each_say_so() {
    const MORE: &str = "
-- \u{2014} a let and an ensures, each weighing months against days.
rule Reconsider {
    when: plan: Plan.short
    let under = plan.term < 364.days
    requires: under
    ensures: plan.short = (plan.term < 363.days)
}
";
    let (graph, program, sources) = retention_with(MORE);
    let (world, plan, event) = a_year_plan(&graph);
    let outcome = inspect_sim::step(&graph, &program, &sources, &world, &event);
    let rule = outcome.rules.iter().find(|rule| rule.name == "Reconsider").expect("woken");
    assert_eq!(rule.disposition, inspect_sim::Disposition::Fired, "{rule:#?}");
    assert_eq!(outcome.world.instance(&plan).unwrap().fields["short"], Value::Bool(true));

    let source = &sources["retention"];
    let (from_let, from_ensures) =
        (quoted_in(source, "plan.term < 364.days"), quoted_in(source, "plan.term < 363.days"));
    assert!(!source[..from_let.span.unwrap().start].is_ascii(), "a byte span: stipulation 4");
    assert_eq!(rule.assumed, [from_let, from_ensures], "{rule:#?}");
    assert!(rule.requires.iter().all(|clause| clause.assumed.is_empty()), "{rule:#?}");
}

/// A rule whose instance a sibling removed is answered from the world before,
/// and what that answer assumed is still said.
#[test]
fn a_rule_whose_instance_is_gone_still_says_what_it_assumed() {
    const MORE: &str = "
rule Discard {
    when: plan: Plan.term < 366.days
    ensures: not exists plan
}
";
    let (graph, program, sources) = retention_with(MORE);
    let (world, plan, event) = a_year_plan(&graph);
    let outcome = inspect_sim::step(&graph, &program, &sources, &world, &event);
    assert!(outcome.world.instance(&plan).is_none(), "Discard removed it");
    let shorten = outcome.rules.iter().find(|rule| rule.name == "Shorten").expect("woken");
    assert_ne!(shorten.disposition, inspect_sim::Disposition::Fired, "{shorten:#?}");
    let quoted: Vec<_> = shorten.assumed.iter().filter_map(|it| it.expression.as_deref()).collect();
    assert_eq!(quoted, ["Plan.term < 365.days"], "{shorten:#?}");
}
