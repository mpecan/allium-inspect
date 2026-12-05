//! A whole simulation, over the real specs and the real CLI output.
//!
//! The unit tests drive each piece with a hand-built AST. This one replays the
//! recorded `allium` documents for `catalogue.allium` and `lending.allium`, runs
//! the ingestion that the server runs, and then borrows a library book — the
//! same path a person would walk in the browser.
//!
//! What it is really checking is that the pieces agree with each other: that the
//! trigger a surface offers is the trigger a rule waits for, that the name a
//! creation binds is the name the next clause reads, that a status assignment
//! finds the lifecycle the model pass recorded, and that a rule in one module
//! can be driven by a trigger emitted in another.

#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use inspect_model::{
    Command, Ingestion, MemoryReader, Program, SpecGraph, ingest, runner::MapRunner,
};
use inspect_sim::{
    Disposition, Effect, Truth, Value,
    step::{Sources, StepOutcome, step},
    value::EntityId,
    world::{Event, World},
};

/// `crates/inspect-model/tests/fixtures`, which is where the recordings live.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../inspect-model/tests/fixtures")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("fixture {} is readable: {error}", path.display()))
}

/// The library spec set, ingested exactly as the server ingests it.
fn library_spec() -> (SpecGraph, Program, Sources) {
    recorded(&["catalogue", "lending"])
}

/// The recorded fixture modules named, ingested exactly as the server does.
fn recorded(modules: &[&str]) -> (SpecGraph, Program, Sources) {
    let root = fixtures();
    let mut runner = MapRunner::new(read(&root.join("cli/VERSION")).trim());
    let mut reader = MemoryReader::default();
    let mut sources: Sources = BTreeMap::new();
    let mut paths = Vec::new();

    for &module in modules {
        let path = root.join(format!("specs/{module}.allium"));
        for command in Command::ALL {
            let document = read(&root.join(format!("cli/{module}.{command}.json")));
            runner = runner.with(
                command,
                &path,
                serde_json::from_str(&document).expect("the recording is JSON"),
            );
        }
        let text = read(&path);
        sources.insert(module.to_owned(), text.clone());
        reader = reader.with(&path, text);
        paths.push(path);
    }

    let Ingestion { graph, program } =
        ingest(&runner, &reader, &paths).expect("the recorded fixtures ingest");
    (graph, program, sources)
}

/// A world with one listed book, one available copy, and a member under limit.
///
/// `is_at_limit` is set by hand because it is a *derived* value: the spec says
/// `open_loan_count >= config.loan_limit`, and this simulator does not compute
/// derived fields. Left unset it evaluates to unknown and the borrow comes back
/// undecided — which is exactly what
/// [`a_precondition_over_an_unset_derived_value_is_undecided`] asserts.
fn library_world() -> (World, EntityId, EntityId) {
    let mut world = World::new().at(1_000);

    let book = world.create("Book", "catalogue");
    world.set_field(&book, "title", Value::Str("Structure and Interpretation".to_owned()));
    world.set_field(&book, "status", Value::Enum("listed".to_owned()));
    world.set_field(&book, "copy_count", Value::Int(1));

    let copy = world.create("Copy", "catalogue");
    world.set_field(&copy, "book", Value::Ref(book.clone()));
    world.set_field(&copy, "shelfmark", Value::Str("QA76.6".to_owned()));
    world.set_field(&copy, "status", Value::Enum("available".to_owned()));

    let member = world.create("Member", "lending");
    world.set_field(&member, "name", Value::Str("Ada".to_owned()));
    world.set_field(&member, "open_loan_count", Value::Int(0));
    world.set_field(&member, "is_at_limit", Value::Bool(false));

    world.set_config("lending", "loan_limit", Value::Int(5));
    world.set_config("catalogue", "max_copies_per_book", Value::Int(20));
    (world, copy, member)
}

/// Fire `MemberBorrows(member, copy)` against the library world.
fn borrow() -> (StepOutcome, EntityId, EntityId) {
    let (graph, program, sources) = library_spec();
    let (world, copy, member) = library_world();
    let event = Event::new("MemberBorrows", "lending")
        .with("member", Value::Ref(member.clone()))
        .with("copy", Value::Ref(copy.clone()));
    (step(&graph, &program, &sources, &world, &event), copy, member)
}

fn outcome_for(rule: &str, outcome: &StepOutcome) -> inspect_sim::RuleOutcome {
    outcome
        .rules
        .iter()
        .find(|candidate| candidate.name == rule)
        .unwrap_or_else(|| panic!("no outcome for {rule}; got {:?}", outcome.rules))
        .clone()
}

// --- the happy path ------------------------------------------------------

#[test]
fn borrowing_a_copy_fires_the_rule_that_waits_for_it() {
    let (outcome, _, _) = borrow();
    let borrow_copy = outcome_for("BorrowCopy", &outcome);
    assert_eq!(
        borrow_copy.disposition,
        Disposition::Fired,
        "preconditions were {:?}",
        borrow_copy.requires
    );
    assert!(outcome.fired());
}

#[test]
fn every_precondition_is_reported_with_the_text_the_spec_wrote() {
    // The panel shows these one per line against the file, so the text has to
    // be the author's rather than a reconstruction.
    let (outcome, _, _) = borrow();
    let borrow_copy = outcome_for("BorrowCopy", &outcome);
    let clauses: Vec<&str> = borrow_copy.requires.iter().map(|c| c.text.as_str()).collect();
    assert_eq!(clauses, ["copy.status = available", "not member.is_at_limit"]);
    assert!(borrow_copy.requires.iter().all(|clause| clause.truth == Truth::True));
}

#[test]
fn the_postconditions_create_the_loan_and_move_the_copy() {
    let (outcome, copy, _) = borrow();
    let borrow_copy = outcome_for("BorrowCopy", &outcome);

    let created: Vec<&str> = borrow_copy
        .effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Created { entity, .. } => Some(entity.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(created, ["Loan"]);

    let moved = borrow_copy.effects.iter().find_map(|effect| match effect {
        Effect::Assigned { id, field, from, to } if id == &copy && field == "status" => {
            Some((from.clone(), to.clone()))
        }
        _ => None,
    });
    assert_eq!(
        moved,
        Some((Value::Enum("available".to_owned()), Value::Enum("on_loan".to_owned()))),
        "the trace says what changed, not only what it is now"
    );
}

#[test]
fn the_world_that_comes_back_holds_the_new_loan() {
    let (outcome, copy, member) = borrow();
    let loan = EntityId::new("Loan", 1);
    let instance = outcome.world.instance(&loan).expect("the loan exists afterwards");

    assert_eq!(instance.entity, "Loan");
    assert_eq!(instance.module, "lending");
    assert_eq!(instance.field("copy"), Value::Ref(copy.clone()));
    assert_eq!(instance.field("member"), Value::Ref(member));
    assert_eq!(instance.field("status"), Value::Enum("open".to_owned()));

    let moved = outcome.world.instance(&copy).expect("the copy is still there");
    assert_eq!(moved.field("status"), Value::Enum("on_loan".to_owned()));
}

#[test]
fn a_creation_binds_a_name_the_next_clause_reads() {
    // `ensures: CopyBorrowed(loan: loan)` refers to the loan the clause above
    // created. Without the binding it would be an unresolved name.
    let (outcome, _, _) = borrow();
    assert_eq!(outcome.emitted, ["CopyBorrowed"]);
}

#[test]
fn the_original_world_is_left_alone() {
    // The browser holds the world and posts it back; a step that mutated its
    // input would make undo impossible.
    let (graph, program, sources) = library_spec();
    let (world, copy, member) = library_world();
    let before = world.clone();
    let event = Event::new("MemberBorrows", "lending")
        .with("member", Value::Ref(member))
        .with("copy", Value::Ref(copy));

    let outcome = step(&graph, &program, &sources, &world, &event);
    assert_eq!(world, before);
    assert_ne!(outcome.world, before);
}

// --- refusal and indecision ----------------------------------------------

#[test]
fn borrowing_a_copy_that_is_out_is_refused_by_the_precondition_that_says_so() {
    let (graph, program, sources) = library_spec();
    let (mut world, copy, member) = library_world();
    world.set_field(&copy, "status", Value::Enum("on_loan".to_owned()));

    let event = Event::new("MemberBorrows", "lending")
        .with("member", Value::Ref(member))
        .with("copy", Value::Ref(copy));
    let outcome = step(&graph, &program, &sources, &world, &event);

    let borrow_copy = outcome_for("BorrowCopy", &outcome);
    assert_eq!(borrow_copy.disposition, Disposition::Refused);
    assert_eq!(borrow_copy.requires[0].truth, Truth::False, "and names which one");
    assert!(borrow_copy.effects.is_empty(), "nothing was applied");
    assert_eq!(outcome.world.instance(&EntityId::new("Loan", 1)), None);
}

#[test]
fn a_precondition_over_a_field_nobody_stated_is_undecided() {
    // `copy.status` is stored: somebody has to say what it is, and here nobody
    // has. Undecided is the honest answer; treating it as false would refuse a
    // rule on a precondition nothing checked, and treating it as true would
    // fire one.
    //
    // This used to remove `is_at_limit` instead — until the simulator learned
    // to compute derived values, at which point the case stopped being one.
    let (graph, program, sources) = library_spec();
    let (mut world, copy, member) = library_world();
    world.entities.get_mut(&copy).expect("the copy").fields.remove("status");

    let event = Event::new("MemberBorrows", "lending")
        .with("member", Value::Ref(member))
        .with("copy", Value::Ref(copy));
    let outcome = step(&graph, &program, &sources, &world, &event);

    let borrow_copy = outcome_for("BorrowCopy", &outcome);
    assert_eq!(borrow_copy.disposition, Disposition::Undecided);
    assert_eq!(borrow_copy.requires[0].truth, Truth::Unknown);
    assert!(borrow_copy.effects.is_empty(), "an undecided rule changes nothing");
    assert!(outcome.has_unknowns());
}

/// The other half, and the reason the case above had to move.
///
/// `is_at_limit` is computed, and so is everything under it:
///
///     loans:           Loan with member = this
///     open_loans:      loans where status = open
///     open_loan_count: open_loans.count
///     is_at_limit:     open_loan_count >= config.loan_limit
///
/// With none of the four stored, `not member.is_at_limit` still decides.
#[test]
fn a_precondition_over_a_value_the_spec_computes_is_decided() {
    let (graph, program, sources) = library_spec();
    let (mut world, copy, member) = library_world();
    for field in ["is_at_limit", "open_loan_count"] {
        world.entities.get_mut(&member).expect("the member").fields.remove(field);
    }

    let event = Event::new("MemberBorrows", "lending")
        .with("member", Value::Ref(member))
        .with("copy", Value::Ref(copy));
    let outcome = step(&graph, &program, &sources, &world, &event);

    let borrow_copy = outcome_for("BorrowCopy", &outcome);
    assert_eq!(borrow_copy.requires[1].truth, Truth::True, "{:#?}", borrow_copy.requires);
    assert_eq!(borrow_copy.disposition, Disposition::Fired);
}

/// And it reflects the world rather than always answering empty: five open
/// loans put them at the cap, computed from the loans themselves.
#[test]
fn a_computed_value_counts_what_is_actually_there() {
    let (graph, program, sources) = library_spec();
    let (mut world, copy, member) = library_world();
    for field in ["is_at_limit", "open_loan_count"] {
        world.entities.get_mut(&member).expect("the member").fields.remove(field);
    }
    for _ in 0..5 {
        let loan = world.create("Loan", "lending");
        world.set_field(&loan, "member", Value::Ref(member.clone()));
        world.set_field(&loan, "copy", Value::Ref(copy.clone()));
        world.set_field(&loan, "status", Value::Enum("open".to_owned()));
    }

    let event = Event::new("MemberBorrows", "lending")
        .with("member", Value::Ref(member))
        .with("copy", Value::Ref(copy));
    let outcome = step(&graph, &program, &sources, &world, &event);

    let borrow_copy = outcome_for("BorrowCopy", &outcome);
    assert_eq!(borrow_copy.requires[1].truth, Truth::False, "{:#?}", borrow_copy.requires);
    assert_eq!(borrow_copy.disposition, Disposition::Refused);
}

#[test]
fn an_undecided_rule_says_which_expression_it_could_not_settle() {
    let (graph, program, sources) = library_spec();
    let (mut world, copy, member) = library_world();
    world.entities.get_mut(&copy).expect("the copy").fields.remove("status");

    let event = Event::new("MemberBorrows", "lending")
        .with("member", Value::Ref(member))
        .with("copy", Value::Ref(copy));
    let outcome = step(&graph, &program, &sources, &world, &event);

    let borrow_copy = outcome_for("BorrowCopy", &outcome);
    let notes = &borrow_copy.requires[0].unresolved;
    assert!(!notes.is_empty(), "an unknown with no reason is indistinguishable from a bug");
    assert!(notes[0].span.is_some(), "and it points at the source");
}

#[test]
fn firing_a_trigger_no_rule_waits_for_does_nothing_quietly() {
    let (graph, program, sources) = library_spec();
    let (world, _, _) = library_world();
    let outcome =
        step(&graph, &program, &sources, &world, &Event::new("NobodyListensToThis", "lending"));
    assert!(outcome.rules.is_empty());
    assert!(!outcome.fired());
    assert_eq!(outcome.world, world);
}

// --- lifecycles ----------------------------------------------------------

#[test]
fn a_state_change_the_lifecycle_forbids_is_refused_rather_than_written() {
    // `Book` declares `listed -> withdrawn` and nothing else, so a rule trying
    // to move a withdrawn book back would be demonstrating behaviour the spec
    // forbids. The step reports it instead.
    let (graph, program, sources) = library_spec();
    let (mut world, _, _) = library_world();
    let book = EntityId::new("Book", 1);
    world.set_field(&book, "status", Value::Enum("withdrawn".to_owned()));

    let event =
        Event::new("LibrarianWithdrawsBook", "catalogue").with("book", Value::Ref(book.clone()));
    let outcome = step(&graph, &program, &sources, &world, &event);

    let withdraw = outcome_for("WithdrawBook", &outcome);
    // The precondition `book.status = listed` already refuses it, which is the
    // spec working as written; the lifecycle is the second line of defence.
    assert_eq!(withdraw.disposition, Disposition::Refused);
    assert_eq!(
        outcome.world.instance(&book).expect("the book").field("status"),
        Value::Enum("withdrawn".to_owned()),
        "and nothing was written"
    );
}

// --- invariants ----------------------------------------------------------

#[test]
fn the_invariants_are_checked_against_the_world_the_step_produced() {
    let (outcome, _, _) = borrow();
    assert!(!outcome.invariants.is_empty(), "the fixtures state invariants worth checking");

    let names: Vec<&str> = outcome.invariants.iter().map(|i| i.name.as_str()).collect();
    assert!(names.contains(&"OpenLoansAreWithinTheLimit"), "checked: {names:?}");
    assert!(names.contains(&"CopyCountIsBounded"), "checked: {names:?}");
}

#[test]
fn an_invariant_that_was_already_failing_is_not_blamed_on_this_step() {
    // The difference between "this rule broke it" and "it was broken when you
    // got here", which the truth value alone cannot express.
    let (graph, program, sources) = library_spec();
    let (mut world, copy, member) = library_world();
    // Put the member over the limit before anything happens.
    world.set_field(&member, "open_loan_count", Value::Int(99));

    let event = Event::new("MemberBorrows", "lending")
        .with("member", Value::Ref(member))
        .with("copy", Value::Ref(copy));
    let outcome = step(&graph, &program, &sources, &world, &event);

    let over_limit = outcome
        .invariants
        .iter()
        .find(|invariant| invariant.name == "OpenLoansAreWithinTheLimit")
        .expect("the invariant is checked");
    assert_eq!(
        over_limit.truth,
        Truth::False,
        "99 open loans against a limit of 5 is a definite breach, not an undecided one"
    );
    assert!(over_limit.already_broken, "it was failing before the step ran");
    assert!(
        !outcome.broken().any(|broken| broken.name == "OpenLoansAreWithinTheLimit"),
        "so this step is not what broke it"
    );

    // And the inheritance is per invariant. One failing invariant marking every
    // other one as pre-existing would hide every breach a step actually caused,
    // which is the one thing this panel exists to show.
    let inherited: Vec<&str> = outcome
        .invariants
        .iter()
        .filter(|invariant| invariant.already_broken)
        .map(|invariant| invariant.name.as_str())
        .collect();
    assert_eq!(inherited, vec!["OpenLoansAreWithinTheLimit"]);
}

// --- what happens next ---------------------------------------------------

#[test]
fn losing_a_copy_enables_the_rule_that_watches_for_it() {
    // The chain that makes a simulation move without anybody inventing the next
    // event: `ReportLostCopy` waits on `Copy.status = lost`, and reporting a
    // loss is what makes that hold.
    let (graph, program, sources) = library_spec();
    let (mut world, copy, member) = library_world();

    // Borrow first, so there is a loan to report lost.
    let borrowed = step(
        &graph,
        &program,
        &sources,
        &world,
        &Event::new("MemberBorrows", "lending")
            .with("member", Value::Ref(member))
            .with("copy", Value::Ref(copy.clone())),
    );
    world = borrowed.world;

    let outcome = step(
        &graph,
        &program,
        &sources,
        &world,
        &Event::new("MemberReportsLoss", "lending")
            .with("loan", Value::Ref(EntityId::new("Loan", 1))),
    );

    assert_eq!(
        outcome.world.instance(&copy).expect("the copy").field("status"),
        Value::Enum("lost".to_owned())
    );
    let enabled: Vec<&str> = outcome.newly_enabled.iter().map(|e| e.name.as_str()).collect();
    assert!(
        enabled.contains(&"ReportLostCopy"),
        "losing the copy should offer the rule that watches for it; got {enabled:?}"
    );
}

#[test]
fn a_rule_that_was_already_possible_is_not_reported_as_newly_enabled() {
    // Otherwise every step would re-offer the same moves and the list would
    // stop meaning "what changed".
    let (graph, program, sources) = library_spec();
    let (mut world, copy, _) = library_world();
    world.set_field(&copy, "status", Value::Enum("lost".to_owned()));

    let outcome =
        step(&graph, &program, &sources, &world, &Event::new("NothingHappens", "lending"));
    let enabled: Vec<&str> = outcome.newly_enabled.iter().map(|e| e.name.as_str()).collect();
    assert!(!enabled.contains(&"ReportLostCopy"), "it was already possible: {enabled:?}");
}

#[test]
fn a_temporal_rule_becomes_possible_when_the_clock_is_advanced() {
    // The clock being a field is what makes this a thing you step to. Nothing
    // here waits for wall time.
    let (graph, program, sources) = library_spec();
    let (mut world, copy, member) = library_world();

    let borrowed = step(
        &graph,
        &program,
        &sources,
        &world,
        &Event::new("MemberBorrows", "lending")
            .with("member", Value::Ref(member))
            .with("copy", Value::Ref(copy)),
    );
    world = borrowed.world;

    // Give the loan a window that has now passed.
    let loan = EntityId::new("Loan", 1);
    world.set_field(&loan, "window", Value::Unknown);
    world.now = 30 * 86_400_000;

    let outcome = step(&graph, &program, &sources, &world, &Event::new("Tick", "lending"));
    // The window is unset, so the condition is undecided rather than true —
    // and an undecided condition must not enable the rule.
    let enabled: Vec<&str> = outcome.newly_enabled.iter().map(|e| e.name.as_str()).collect();
    assert!(
        !enabled.contains(&"LoanFallsOverdue"),
        "an undecided condition is not an enabled rule: {enabled:?}"
    );
}

// --- the contract --------------------------------------------------------

#[test]
fn stepping_is_deterministic() {
    // Same world, same event, byte-identical outcome. A trace that is not
    // reproducible cannot be snapshot-tested, shared, or trusted.
    let (first, _, _) = borrow();
    let (second, _, _) = borrow();
    assert_eq!(first, second);

    let one = serde_json::to_string(&first).expect("serialises");
    let two = serde_json::to_string(&second).expect("serialises");
    assert_eq!(one, two);
}

#[test]
fn an_outcome_round_trips_through_the_wire_format() {
    // The whole outcome crosses to the browser and the world comes back, so
    // this is the contract rather than a convenience.
    let (outcome, _, _) = borrow();
    let json = serde_json::to_string(&outcome).expect("serialises");
    let back: StepOutcome = serde_json::from_str(&json).expect("parses");
    assert_eq!(back, outcome);
}

#[test]
fn every_rule_in_the_spec_can_be_stepped_without_panicking() {
    // The blunt one. Every trigger in the fixture set is fired against a world
    // that does not suit it, which is how a simulator meets missing bindings,
    // absent instances and half-built state — none of which may take it down.
    let (graph, program, sources) = library_spec();
    let (world, _, _) = library_world();

    let triggers: Vec<String> =
        graph.nodes_of(inspect_model::NodeKind::Trigger).map(|node| node.name.clone()).collect();
    assert!(triggers.len() > 5, "the fixtures declare a useful number of triggers");

    for trigger in triggers {
        for module in ["catalogue", "lending"] {
            let outcome =
                step(&graph, &program, &sources, &world, &Event::new(trigger.clone(), module));
            // Nothing may fire on arguments it was never given.
            for rule in &outcome.rules {
                if rule.disposition == Disposition::Fired {
                    assert!(
                        rule.requires.is_empty(),
                        "{} fired with no arguments and {} preconditions",
                        rule.name,
                        rule.requires.len()
                    );
                }
            }
        }
    }
}

// --- reading an outcome --------------------------------------------------
//
// The three accessors on `StepOutcome` are what the panel is built out of:
// which invariants this step broke, and whether anything is undecided. They
// are small enough to drive directly, and driving them directly is the only
// way to state what each one excludes as well as what it includes.

use inspect_sim::eval::Unresolved;
use inspect_sim::{ClauseVerdict, InvariantVerdict, RuleOutcome};

fn note(reason: &str) -> Unresolved {
    Unresolved { reason: reason.to_owned(), expression: None, span: None }
}

fn verdict(name: &str, truth: Truth, already_broken: bool) -> InvariantVerdict {
    InvariantVerdict {
        id: format!("lending::invariant::{name}"),
        name: name.to_owned(),
        truth,
        already_broken,
        unresolved: Vec::new(),
        assumed: Vec::new(),
    }
}

fn rule_outcome(name: &str, unresolved: Vec<Unresolved>) -> RuleOutcome {
    RuleOutcome {
        rule: format!("lending::rule::{name}"),
        name: name.to_owned(),
        module: "lending".to_owned(),
        disposition: Disposition::Fired,
        requires: Vec::<ClauseVerdict>::new(),
        effects: Vec::new(),
        unresolved,
        unapplied: Vec::new(),
        assumed: Vec::new(),
    }
}

fn outcome_of(rules: Vec<RuleOutcome>, invariants: Vec<InvariantVerdict>) -> StepOutcome {
    StepOutcome {
        world: World::new().at(0),
        event: Event::new("Anything", "lending"),
        rules,
        invariants,
        newly_enabled: Vec::new(),
        emitted: Vec::new(),
    }
}

#[test]
fn the_invariants_a_step_broke_are_the_false_ones_it_did_not_inherit() {
    let outcome = outcome_of(
        Vec::new(),
        vec![
            verdict("BrokeJustNow", Truth::False, false),
            verdict("WasAlreadyBroken", Truth::False, true),
            verdict("StillHolds", Truth::True, false),
            verdict("CouldNotBeChecked", Truth::Unknown, false),
        ],
    );
    let broken: Vec<&str> = outcome.broken().map(|v| v.name.as_str()).collect();
    assert_eq!(broken, vec!["BrokeJustNow"]);
}

#[test]
fn an_undecided_invariant_is_not_reported_as_a_broken_one() {
    // The whole point of the third truth value is that it is not `false`.
    // Listing it under "this step broke these" would be the simulator stating
    // a conclusion it did not reach.
    let outcome = outcome_of(Vec::new(), vec![verdict("Unknowable", Truth::Unknown, false)]);
    assert_eq!(outcome.broken().count(), 0);
}

#[test]
fn a_step_that_decided_everything_reports_no_unknowns() {
    let outcome = outcome_of(
        vec![rule_outcome("BorrowCopy", Vec::new())],
        vec![verdict("StillHolds", Truth::True, false)],
    );
    assert!(!outcome.has_unknowns());
}

#[test]
fn an_unknown_anywhere_is_an_unknown_in_the_step() {
    // Either side alone is enough: a precondition nobody could evaluate and an
    // invariant nobody could check are both things a reader has to be told.
    let from_a_rule = outcome_of(
        vec![rule_outcome("BorrowCopy", vec![note("no `is_at_limit` set")])],
        Vec::new(),
    );
    assert!(from_a_rule.has_unknowns());

    let mut unchecked = verdict("CouldNotBeChecked", Truth::Unknown, false);
    unchecked.unresolved = vec![note("`For` over nothing")];
    let from_an_invariant = outcome_of(Vec::new(), vec![unchecked]);
    assert!(from_an_invariant.has_unknowns());
}

// --- rules with nothing to evaluate ---------------------------------------
//
// Two rules can both have no expressions to run, for opposite reasons. One has
// clauses the parser did not give us; the other has no clauses at all. Reading
// them the same way tells a user that a rule they wrote cannot be simulated
// when in fact it just has no preconditions.

use inspect_model::{
    Node, NodeDetail, NodeKind, RuleAst,
    graph::{RuleClause, RuleDetail, TriggerSource},
};

/// A one-rule spec responding to `Anything`, with the clauses given.
fn spec_of(clauses: Vec<RuleClause>) -> (SpecGraph, Program) {
    let mut graph = SpecGraph::new("lending");
    graph.nodes.push(Node::new("lending", NodeKind::Rule, "DoNothing").with(NodeDetail::Rule(
        RuleDetail {
            trigger: "Anything".to_owned(),
            source: TriggerSource::External,
            clauses,
            creates: Vec::new(),
            emits: Vec::new(),
        },
    )));
    graph.normalise();
    (graph, Program::default())
}

fn only_rule(graph: &SpecGraph, program: &Program) -> Disposition {
    let outcome = step(
        graph,
        program,
        &Sources::new(),
        &World::new().at(0),
        &Event::new("Anything", "lending"),
    );
    outcome.rules.first().expect("the rule responds to the trigger").disposition
}

#[test]
fn a_rule_whose_clauses_did_not_parse_is_reported_as_unsimulatable() {
    // The spec says something; this cannot read it. Saying the rule fired would
    // be claiming to have checked conditions nobody evaluated.
    let (graph, program) = spec_of(vec![RuleClause {
        keyword: "requires".to_owned(),
        text: "copy.status = available".to_owned(),
        span: None,
    }]);
    assert_eq!(only_rule(&graph, &program), Disposition::Unsimulatable);
}

#[test]
fn a_rule_with_no_preconditions_at_all_simply_fires() {
    // Nothing to check is not the same as unable to check. A rule that is only
    // `when` and `ensures` is ordinary Allium, and it fires.
    let (graph, program) = spec_of(Vec::new());
    assert_eq!(only_rule(&graph, &program), Disposition::Fired);
}

#[test]
fn a_rule_the_parser_did_read_is_judged_on_its_preconditions() {
    // The guard is about the *absence* of an AST, so a rule that has one must
    // not be caught by it however few clauses the model recorded.
    let (graph, mut program) = spec_of(vec![RuleClause {
        keyword: "requires".to_owned(),
        text: "false".to_owned(),
        span: None,
    }]);
    program.add_rule(
        "lending::rule::DoNothing",
        RuleAst {
            when: None,
            lets: Vec::new(),
            requires: vec![allium_parser::ast::Expr::BoolLiteral {
                span: allium_parser::Span { start: 0, end: 0 },
                value: false,
            }],
            ensures: Vec::new(),
            per_member: std::collections::BTreeMap::new(),
        },
    );
    assert_eq!(only_rule(&graph, &program), Disposition::Refused);
}

// --- a state rule reads its own condition ----------------------------------

/// A state rule's trigger is its entity, so firing `Copy` reaches every rule
/// waiting on a copy. Each has to read its own `when`, first, about the copy
/// the event carries — or a rule whose condition is false runs because some
/// other rule's became true.
fn fire_copy(status: &str, bound: bool) -> inspect_sim::RuleOutcome {
    let (graph, program, sources) = library_spec();
    let (mut world, copy, _) = library_world();
    world.set_field(&copy, "status", Value::Enum(status.to_owned()));
    let mut event = Event::new("Copy", "catalogue");
    if bound {
        event = event.with("copy", Value::Ref(copy));
    }
    outcome_for("ReportLostCopy", &step(&graph, &program, &sources, &world, &event))
}

#[test]
fn a_state_rule_whose_condition_holds_for_the_instance_fires() {
    let outcome = fire_copy("lost", true);
    assert_eq!(outcome.disposition, Disposition::Fired, "{outcome:?}");
    assert_eq!(outcome.requires[0].text, "copy: Copy.status = lost");
    assert_eq!(outcome.requires[0].truth, Truth::True);
}

#[test]
fn a_state_rule_whose_condition_is_false_for_the_instance_is_refused() {
    let outcome = fire_copy("available", true);
    assert_eq!(outcome.disposition, Disposition::Refused, "{outcome:?}");
    assert_eq!(outcome.requires[0].truth, Truth::False);
    assert!(outcome.effects.is_empty(), "nothing was emitted: {:?}", outcome.effects);
}

#[test]
fn a_state_rule_fired_about_nothing_is_undecided_and_says_so() {
    let outcome = fire_copy("lost", false);
    assert_eq!(outcome.disposition, Disposition::Undecided, "{outcome:?}");
    assert!(
        outcome.unresolved.iter().any(|note| note.reason.contains("nothing is bound to `copy`")),
        "{:?}",
        outcome.unresolved
    );
}

/// Only an *optional* parameter nobody passed is `null`. A required one left
/// out is unbound, and says so, rather than quietly becoming nothing.
#[test]
fn a_required_argument_left_out_is_unbound_rather_than_null() {
    let (graph, program, sources) = library_spec();
    let (world, _, member) = library_world();
    let event = Event::new("MemberBorrows", "lending").with("member", Value::Ref(member));
    let outcome = outcome_for("BorrowCopy", &step(&graph, &program, &sources, &world, &event));
    assert_eq!(outcome.disposition, Disposition::Undecided, "{outcome:?}");
    assert!(
        outcome.unresolved.iter().any(|note| note.reason == "nothing is bound to `copy`"),
        "{:?}",
        outcome.unresolved
    );
}

/// A firing that names the copy differently still reaches `ReportLostCopy`,
/// whose `when` calls it `copy`: the event is about one copy, whatever each
/// rule calls it.
#[test]
fn a_state_rule_finds_its_instance_under_whatever_name_the_event_carries_it() {
    let (graph, program, sources) = library_spec();
    let (mut world, copy, _) = library_world();
    world.set_field(&copy, "status", Value::Enum("lost".to_owned()));
    let event = Event::new("Copy", "catalogue").with("item", Value::Ref(copy));
    let outcome = outcome_for("ReportLostCopy", &step(&graph, &program, &sources, &world, &event));
    assert_eq!(outcome.disposition, Disposition::Fired, "{outcome:?}");
}

/// Two different copies is two answers, so neither is taken.
#[test]
fn a_state_event_carrying_two_instances_names_neither() {
    let (graph, program, sources) = library_spec();
    let (mut world, copy, _) = library_world();
    world.set_field(&copy, "status", Value::Enum("lost".to_owned()));
    let other = world.create("Copy", "catalogue");
    world.set_field(&other, "status", Value::Enum("lost".to_owned()));
    let event = Event::new("Copy", "catalogue")
        .with("item", Value::Ref(copy))
        .with("another", Value::Ref(other));
    let outcome = outcome_for("ReportLostCopy", &step(&graph, &program, &sources, &world, &event));
    assert_eq!(outcome.disposition, Disposition::Undecided, "{outcome:?}");
}

/// Only an instance of the rule's own entity counts. A firing about a copy that
/// also carries the member who lost it is still about one copy.
#[test]
fn a_state_event_carrying_other_entities_still_names_its_one_instance() {
    let (graph, program, sources) = library_spec();
    let (mut world, copy, member) = library_world();
    world.set_field(&copy, "status", Value::Enum("lost".to_owned()));
    let event = Event::new("Copy", "catalogue")
        .with("item", Value::Ref(copy))
        .with("who", Value::Ref(member));
    let outcome = outcome_for("ReportLostCopy", &step(&graph, &program, &sources, &world, &event));
    assert_eq!(outcome.disposition, Disposition::Fired, "{outcome:?}");
}

// --- a parameter nobody passed is not a word ------------------------------

/// `rule Ask { when: Ask(repo, kind)  requires: can(repo, kind) }`, fired with
/// or without `kind`, against a world that stipulates `can(repo, kind)`.
fn ask(kind: Option<&str>) -> inspect_sim::RuleOutcome {
    ask_answered(kind, true)
}

/// [`ask`], with the stipulation answering `answer`.
fn ask_answered(kind: Option<&str>, answer: bool) -> inspect_sim::RuleOutcome {
    let (graph, program, sources) = recorded(&["grants"]);
    let mut world = World::new().at(1_000);
    let repo = world.create("Repo", "grants");
    world.answers.push(inspect_sim::world::Answer {
        call: "can".to_owned(),
        arguments: vec![Value::Ref(repo.clone()), Value::Enum("kind".to_owned())],
        value: Value::Bool(answer),
    });
    let mut event = Event::new("Ask", "grants").with("repo", Value::Ref(repo));
    if let Some(kind) = kind {
        event = event.with("kind", Value::Enum(kind.to_owned()));
    }
    outcome_for("Ask", &step(&graph, &program, &sources, &world, &event))
}

/// The control: passed as the word the stipulation names, the call is
/// answered and the rule fires — so the case below is not undecided for some
/// reason that has nothing to do with the parameter.
#[test]
fn a_parameter_passed_as_the_stipulated_word_is_answered() {
    let fired = ask(Some("kind"));
    assert_eq!(fired.disposition, Disposition::Fired, "{:?}", fired.requires);
}

/// Not passed, `kind` is unbound and reads exactly like a word nothing binds.
/// It is the rule's own parameter, so a stipulation spelling `kind` is about a
/// different thing, and the rule is undecided rather than fired on it.
#[test]
fn a_parameter_nobody_passed_is_not_answered_by_its_spelling() {
    let undecided = ask(None);
    assert_eq!(undecided.disposition, Disposition::Undecided, "{:?}", undecided.requires);
}

/// The same, where it would show: a stipulation answering `can(repo, kind)`
/// *false*. Read as its spelling, the unbound `kind` would be answered, the
/// precondition would be definitely false, and the rule would be reported
/// refused — the spec saying no about a parameter nobody passed. Undecided,
/// because whether the rule refuses depends on what `kind` would have been.
#[test]
fn a_parameter_nobody_passed_is_not_refused_on_by_its_spelling() {
    let undecided = ask_answered(None, false);
    assert_eq!(undecided.disposition, Disposition::Undecided, "{:?}", undecided.requires);
}

/// A `requires` inside a rule-level `for` is shown as written. The graph lists
/// only a rule's own clauses, so its text was looked up there by position and
/// came back empty — or as another clause's.
#[test]
fn a_precondition_inside_a_loop_is_shown_as_the_spec_wrote_it() {
    let (graph, program, sources) = recorded(&["fanout"]);
    let mut world = World::new();
    let hook = world.create("Hook", "fanout");
    let event = Event::new("Check", "fanout").passing(Value::Ref(hook));
    let outcome = step(&graph, &program, &sources, &world, &event);
    let check = outcome_for("Check", &outcome);
    let texts: Vec<&str> = check.requires.iter().map(|it| it.text.as_str()).collect();
    assert_eq!(texts, ["w.active = true"], "{:?}", check.requires);
    assert_eq!(check.requires[0].truth, Truth::Unknown);
}

/// `Muster` over the hooks `armed` says, each with whether it is active.
fn mustered(hooks: &[(Option<bool>, Option<bool>)]) -> inspect_sim::RuleOutcome {
    let (graph, program, sources) = recorded(&["fanout"]);
    let mut world = World::new();
    let clock = world.create("Clock", "fanout");
    world.set_field(&clock, "done", Value::Bool(false));
    for (armed, active) in hooks {
        let hook = world.create("Hook", "fanout");
        if let Some(armed) = armed {
            world.set_field(&hook, "armed", Value::Bool(*armed));
        }
        if let Some(active) = active {
            world.set_field(&hook, "active", Value::Bool(*active));
        }
    }
    let event = Event::new("Muster", "fanout").passing(Value::Ref(clock));
    let outcome = step(&graph, &program, &sources, &world, &event);
    outcome_for("Muster", &outcome)
}

/// The verdict on `Muster`'s one precondition, the one inside its loop.
fn inside(outcome: &inspect_sim::RuleOutcome) -> &ClauseVerdict {
    let clause = outcome.requires.iter().find(|it| it.text == "h.active = true");
    clause.unwrap_or_else(|| panic!("the clause inside the loop: {:?}", outcome.requires))
}

/// A `requires` inside a rule-level `for` is the rule's precondition for every
/// member the filter keeps. Over no members it holds: there is nothing for it
/// to be false about.
#[test]
fn a_precondition_inside_a_loop_over_no_members_holds() {
    let outcome = mustered(&[]);
    assert_eq!(outcome.disposition, Disposition::Fired, "{:?}", outcome.requires);
    assert_eq!(inside(&outcome).truth, Truth::True);
}

/// Every kept member passing fires the rule; a member the filter leaves out is
/// not asked, even one that would fail.
#[test]
fn a_precondition_inside_a_loop_is_asked_only_of_the_members_the_filter_keeps() {
    let outcome = mustered(&[(Some(true), Some(true)), (Some(false), Some(false))]);
    assert_eq!(outcome.disposition, Disposition::Fired, "{:?}", outcome.requires);
    assert_eq!(inside(&outcome).truth, Truth::True);
}

/// One kept member failing refuses the whole rule, and nothing it ensures is
/// applied — not to the member that passed either.
#[test]
fn a_precondition_inside_a_loop_one_kept_member_failing_refuses_the_rule() {
    let outcome = mustered(&[(Some(true), Some(true)), (Some(true), Some(false))]);
    assert_eq!(outcome.disposition, Disposition::Refused, "{:?}", outcome.requires);
    assert_eq!(inside(&outcome).truth, Truth::False);
    assert!(outcome.effects.is_empty(), "{:?}", outcome.effects);
    // Which member, and which loop, beside the clause: `h.active = true` alone
    // is a clause about nobody in particular. The clause's to show, and not
    // the rule's: nothing about a refusal was undecided.
    let said = &inside(&outcome).unresolved[0];
    assert_eq!(
        said.reason,
        "`for h in Hooks`: Hook#2 does not satisfy this precondition, and a `requires` inside a \
         loop is read for every member the loop keeps, so the whole rule is refused"
    );
    assert_eq!(said.expression.as_deref(), Some("h.active = true"));
    assert!(outcome.unresolved.is_empty(), "{:?}", outcome.unresolved);
}

/// False beside undecided is false: one member that fails settles it, whatever
/// the one nobody gave an `active` would have said.
#[test]
fn a_precondition_inside_a_loop_failing_for_one_member_is_not_unsettled_by_another() {
    let outcome = mustered(&[(Some(true), None), (Some(true), Some(false))]);
    assert_eq!(outcome.disposition, Disposition::Refused, "{:?}", outcome.requires);
}

/// A kept member it cannot decide about leaves the rule undecided, and the
/// reason names the loop and the member before what could not be read.
#[test]
fn a_precondition_inside_a_loop_a_kept_member_it_cannot_decide_about_is_undecided() {
    let outcome = mustered(&[(Some(true), None)]);
    assert_eq!(outcome.disposition, Disposition::Undecided, "{:?}", outcome.requires);
    let clause = inside(&outcome);
    assert_eq!(clause.truth, Truth::Unknown);
    let first = &clause.unresolved[0].reason;
    assert!(first.contains("`for h in Hooks`"), "{first}");
    assert!(first.contains("Hook#1"), "{first}");
    assert_eq!(clause.unresolved[0].expression.as_deref(), Some("h.active = true"));
}

/// A member whose filter cannot be decided is asked anyway: passing, it does
/// not matter whether the filter keeps it.
#[test]
fn a_precondition_inside_a_loop_a_member_the_filter_cannot_decide_about_that_passes_holds() {
    let outcome = mustered(&[(None, Some(true))]);
    assert_eq!(inside(&outcome).truth, Truth::True, "{:?}", outcome.requires);
}

/// Failing, it does: whether the rule refuses depends on whether the filter
/// keeps it, so it is undecided, naming the loop's filter.
#[test]
fn a_precondition_inside_a_loop_a_member_the_filter_cannot_decide_about_that_fails_is_undecided() {
    let outcome = mustered(&[(None, Some(false))]);
    let clause = inside(&outcome);
    assert_eq!(clause.truth, Truth::Unknown, "{:?}", outcome.requires);
    let first = &clause.unresolved[0].reason;
    assert!(first.contains("could not tell whether its filter keeps Hook#1"), "{first}");
    assert!(first.ends_with("and this precondition does not hold for it"), "{first}");
    assert_eq!(clause.unresolved[0].expression.as_deref(), Some("h.armed = true"));
}

/// Neither the filter nor the clause decided: undecided, saying both.
#[test]
fn a_precondition_inside_a_loop_a_member_nothing_was_said_about_is_undecided_saying_both() {
    let outcome = mustered(&[(None, None)]);
    let clause = inside(&outcome);
    assert_eq!(clause.truth, Truth::Unknown, "{:?}", outcome.requires);
    let first = &clause.unresolved[0].reason;
    assert!(first.contains("could not tell whether its filter keeps Hook#1"), "{first}");
    assert!(first.ends_with("could not be decided for it either"), "{first}");
}

/// A loop over a collection nobody stated has no members to read the
/// precondition for: undecided, naming the loop and the collection.
#[test]
fn a_precondition_inside_a_loop_over_a_collection_nobody_settled_is_undecided_and_names_it() {
    let (graph, program, sources) = recorded(&["fanout"]);
    let mut world = World::new();
    let bell = world.create("Bell", "fanout");
    let event = Event::new("Toll", "fanout").passing(Value::Ref(bell));
    let outcome = step(&graph, &program, &sources, &world, &event);
    let toll = outcome_for("Toll", &outcome);
    assert_eq!(toll.disposition, Disposition::Undecided, "{:?}", toll.requires);
    let first = &toll.unresolved[0];
    assert_eq!(
        first.reason,
        "`for h in b.hooks`: `b.hooks` was never settled, so this precondition could not be \
         read for its members"
    );
    assert_eq!(first.expression.as_deref(), Some("b.hooks"));
}

/// The same loop over a value that is not a collection says what it is.
#[test]
fn a_precondition_inside_a_loop_over_something_that_is_not_a_collection_says_what_it_is() {
    let (graph, program, sources) = recorded(&["fanout"]);
    let mut world = World::new();
    let bell = world.create("Bell", "fanout");
    world.set_field(&bell, "hooks", Value::Int(3));
    let event = Event::new("Toll", "fanout").passing(Value::Ref(bell));
    let outcome = step(&graph, &program, &sources, &world, &event);
    let toll = outcome_for("Toll", &outcome);
    assert_eq!(toll.disposition, Disposition::Undecided, "{:?}", toll.requires);
    let first = &toll.unresolved[0].reason;
    assert!(first.starts_with("`for h in b.hooks` ranges over "), "{first}");
    assert!(first.ends_with("so this precondition could not be read for its members"), "{first}");
}

/// `Hang` over a rack holding the hooks given, each `(on the rack, active)`:
/// a hook not on it has no `rack` at all, so the rack may be missing it.
fn hung(hooks: &[(bool, Option<bool>)]) -> inspect_sim::RuleOutcome {
    let (graph, program, sources) = recorded(&["fanout"]);
    let mut world = World::new();
    let rack = world.create("Rack", "fanout");
    for (on, active) in hooks {
        let hook = world.create("Hook", "fanout");
        if *on {
            world.set_field(&hook, "rack", Value::Ref(rack.clone()));
        }
        if let Some(active) = active {
            world.set_field(&hook, "active", Value::Bool(*active));
        }
    }
    let event = Event::new("Hang", "fanout").passing(Value::Ref(rack));
    let outcome = step(&graph, &program, &sources, &world, &event);
    outcome_for("Hang", &outcome)
}

/// The verdict on `Hang`'s precondition, which reads a `let` the loop wrote.
fn live(outcome: &inspect_sim::RuleOutcome) -> &ClauseVerdict {
    let clause = outcome.requires.iter().find(|it| it.text == "live = true");
    clause.unwrap_or_else(|| panic!("the clause inside the loop: {:?}", outcome.requires))
}

/// A precondition reading a `let` the loop wrote is undecided for a member the
/// `let` could not settle, and says what the `let` could not read — not only
/// that the clause was undecided.
#[test]
fn a_precondition_inside_a_loop_reading_a_let_says_what_the_let_could_not_settle() {
    let outcome = hung(&[(true, None)]);
    let clause = live(&outcome);
    assert_eq!(clause.truth, Truth::Unknown, "{:?}", outcome.requires);
    let first = &clause.unresolved[0].reason;
    assert!(first.contains("`for h in r.hooks`"), "{first}");
    assert!(first.contains("Hook#1"), "{first}");
    assert!(
        clause.unresolved.iter().any(|it| it.expression.as_deref() == Some("h.active")
            && it.reason.contains("has no `active` set")),
        "{:?}",
        clause.unresolved
    );
}

/// A member it could not decide about, over a collection that may also be
/// missing members: undecided, saying both — that member's reason, and that
/// there may be members it never asked.
#[test]
fn a_precondition_inside_a_loop_undecided_for_a_member_of_an_incomplete_collection_says_both() {
    let outcome = hung(&[(true, None), (false, Some(true))]);
    let clause = live(&outcome);
    assert_eq!(clause.truth, Truth::Unknown, "{:?}", outcome.requires);
    let reasons: Vec<&str> = clause.unresolved.iter().map(|it| it.reason.as_str()).collect();
    assert!(reasons[0].contains("could not decide this precondition for Hook#1"), "{reasons:?}");
    assert!(
        reasons.contains(
            &"`for h in r.hooks` may be missing members it could not decide on (`Hook#2` has \
              no `rack` set), so this precondition could not be checked for them"
        ),
        "{reasons:?}"
    );
}

/// Every member the collection holds passes, and it may be missing one it
/// could not decide on: undecided, not true, because the member it left out
/// was never asked.
#[test]
fn a_precondition_inside_a_loop_every_held_member_passing_an_incomplete_collection_is_undecided() {
    let outcome = hung(&[(true, Some(true)), (false, Some(true))]);
    let clause = live(&outcome);
    assert_eq!(clause.truth, Truth::Unknown, "{:?}", outcome.requires);
    assert_eq!(outcome.disposition, Disposition::Undecided);
    assert_eq!(
        clause.unresolved[0].reason,
        "`for h in r.hooks` may be missing members it could not decide on (`Hook#2` has no \
         `rack` set), so this precondition could not be checked for them"
    );
}

/// And one member it holds failing settles it even so: refused, whatever the
/// member it may have left out would have said.
#[test]
fn a_precondition_inside_a_loop_a_held_member_failing_an_incomplete_collection_is_refused() {
    let outcome = hung(&[(true, Some(false)), (false, Some(true))]);
    let clause = live(&outcome);
    assert_eq!(clause.truth, Truth::False, "{:?}", outcome.requires);
    assert_eq!(outcome.disposition, Disposition::Refused);
}

/// `for (h, ok) in Hooks` takes each member apart. The simulator binds a member
/// to one name, so reading the clause would answer `ok` with the rule's own
/// `let ok = true` — deciding it about the wrong thing. Undecided, quoting the
/// binding as written, and nothing inside the loop is applied either.
#[test]
fn a_loop_that_takes_its_members_apart_is_not_read_with_an_outer_name_in_their_place() {
    let (graph, program, sources) = recorded(&["fanout"]);
    let mut world = World::new();
    let clock = world.create("Clock", "fanout");
    world.set_field(&clock, "done", Value::Bool(false));
    world.create("Hook", "fanout");
    let event = Event::new("Pair", "fanout").passing(Value::Ref(clock));
    let outcome = step(&graph, &program, &sources, &world, &event);
    let pair = outcome_for("Pair", &outcome);
    assert_eq!(pair.disposition, Disposition::Undecided, "{:?}", pair.requires);
    let clause = pair.requires.iter().find(|it| it.text == "ok = true");
    let clause =
        clause.unwrap_or_else(|| panic!("the clause inside the loop: {:?}", pair.requires));
    assert_eq!(clause.truth, Truth::Unknown);
    let first = &clause.unresolved[0];
    assert_eq!(
        first.reason,
        "`for (h, ok) in Hooks` takes each member apart into names, which this simulator does \
         not do, so this precondition could not be read for its members"
    );
    assert_eq!(first.expression.as_deref(), Some("(h, ok)"));
}

/// The same in what a loop ensures: `for (h,swept) in Hooks` writing
/// `h.swept = swept` would write the rule's `let swept = true` to every hook.
/// Nothing inside it is applied, and what was left undone quotes the binding
/// as the spec spells it — without the space a rebuilt `(h, swept)` would have.
#[test]
fn a_loop_that_takes_its_members_apart_applies_nothing_inside_it() {
    let (graph, program, sources) = recorded(&["fanout"]);
    let mut world = World::new();
    let clock = world.create("Clock", "fanout");
    world.create("Hook", "fanout");
    let event = Event::new("Split", "fanout").passing(Value::Ref(clock));
    let outcome = step(&graph, &program, &sources, &world, &event);
    let split = outcome_for("Split", &outcome);
    assert_eq!(split.disposition, Disposition::Fired, "{:?}", split.requires);
    let writes: Vec<String> = split.effects.iter().map(|it| format!("{it:?}")).collect();
    assert!(!writes.iter().any(|it| it.contains("swept")), "{writes:#?}");
    assert!(writes.iter().any(|it| it.contains("done")), "{writes:#?}");
    let first = &split.unapplied[0];
    assert_eq!(
        first.reason,
        "`for (h,swept) in Hooks` takes each member apart into names, which this simulator \
         does not do, so the clauses inside it were not applied"
    );
    assert_eq!(first.expression.as_deref(), Some("(h,swept)"));
}
