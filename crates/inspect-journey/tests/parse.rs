//! Reading a journey file.
//!
//! Driven against the file a person would actually write rather than against
//! fragments, because the parts that break are the joins: a clause that runs on
//! to the next line, a step whose number is missing, prose that happens to
//! contain the word `on`.

#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use inspect_journey::{Assertion, Clause, Comparison, Given, Journey, Term, parse};
use inspect_sim::Value;

const LENDING: &str = include_str!("fixtures/lending.journey");

fn lending() -> Vec<Journey> {
    parse(LENDING).expect("the fixture parses")
}

fn first() -> Journey {
    lending().into_iter().next().expect("a journey")
}

#[test]
fn a_file_may_hold_more_than_one_journey() {
    // A branch is a second journey, so a file of them is the ordinary case
    // rather than the exception.
    let journeys = lending();
    assert_eq!(journeys.len(), 2);
    assert_eq!(journeys[0].name, "ACopyGoesOutAndComesBack");
    assert_eq!(journeys[1].name, "ACopyNobodyBringsBack");
}

#[test]
fn the_goal_runs_across_lines_and_keeps_its_words() {
    let journey = first();
    assert_eq!(journey.goal.len(), 2);
    assert!(journey.goal[0].starts_with("Ada borrows a copy"));
    assert!(journey.goal[1].ends_with("falls due."));
}

#[test]
fn the_cast_is_instances_with_the_types_the_spec_names() {
    // Qualified where the spec qualifies it. Resolving `catalogue/Copy` is the
    // checker's job; keeping it as written is this one's.
    let journey = first();
    let named: Vec<(&str, &str)> = journey
        .cast
        .iter()
        .map(|member| (member.name.as_str(), member.type_expr.as_str()))
        .collect();
    assert_eq!(named, [("ada", "Member"), ("copy", "catalogue/Copy")]);
}

#[test]
fn given_assigns_fields_before_anything_happens() {
    let journey = first();
    assert_eq!(journey.given.len(), 3);
    let Given::Assign { path, value, .. } = &journey.given[0] else {
        panic!("expected an assignment, got {:?}", journey.given[0]);
    };
    assert_eq!(path.as_written(), "ada.name");
    assert_eq!(*value, Term::Literal(Value::Str("Ada".to_owned())));
}

#[test]
fn a_step_keeps_its_number_and_its_sentence() {
    // The number is required and never renumbered: other documents cite journey
    // steps by number, and one that shifts is a citation pointing elsewhere.
    let journey = first();
    let headers: Vec<(u32, &str)> =
        journey.steps.iter().map(|step| (step.number, step.title.as_str())).collect();
    assert_eq!(
        headers,
        [
            (1, "they borrow it"),
            (2, "a fortnight passes and nothing falls due"),
            (3, "they bring it back"),
        ]
    );
}

#[test]
fn an_act_names_its_actor_its_trigger_its_surface_and_what_it_caught() {
    let journey = first();
    let Clause::Does { actor, trigger, arguments, surface, creating, .. } =
        &journey.steps[0].clauses[0]
    else {
        panic!("expected an act");
    };
    assert_eq!(actor, "ada");
    assert_eq!(trigger, "MemberBorrows");
    assert_eq!(surface, "MemberShelf");
    assert_eq!(arguments.len(), 2);
    let [caught] = creating.as_slice() else { panic!("the step caught one loan: {creating:?}") };
    assert_eq!((caught.cast.name.as_str(), caught.cast.type_expr.as_str()), ("loan", "Loan"));
}

#[test]
fn an_act_that_catches_nothing_says_so_by_omission() {
    let journey = first();
    let Clause::Does { creating, trigger, .. } = &journey.steps[2].clauses[0] else {
        panic!("expected an act");
    };
    assert_eq!(trigger, "MemberReturns");
    assert!(creating.is_empty());
}

#[test]
fn the_clock_advances_by_a_duration_and_keeps_the_words() {
    // `21.days` and `3.weeks` are the same number of milliseconds, and the
    // report quotes what the author wrote rather than what the number renders
    // back as.
    let journeys = lending();
    let Clause::After { duration, text, .. } = &journeys[1].steps[1].clauses[0] else {
        panic!("expected the clock to move");
    };
    assert_eq!(*duration, Value::Duration(inspect_sim::Duration::of_millis(21 * 86_400_000)));
    assert_eq!(text, "21.days");
}

#[test]
fn an_assertion_compares_a_path_with_a_value() {
    let journey = first();
    let Clause::Then { assertion: Assertion::Compare { left, operator, right }, .. } =
        &journey.steps[0].clauses[2]
    else {
        panic!("expected a comparison");
    };
    assert_eq!(left.as_written(), "loan.status");
    assert_eq!(*operator, Comparison::Equal);
    assert_eq!(right.as_written(), "open");
}

#[test]
fn an_assertion_about_a_rule_reads_as_one() {
    let journey = first();
    let Clause::Then { assertion, .. } = &journey.steps[0].clauses[1] else {
        panic!("expected an assertion");
    };
    assert_eq!(*assertion, Assertion::Fires { rule: "BorrowCopy".to_owned(), negated: false });

    let Clause::Then { assertion, .. } = &journey.steps[1].clauses[1] else {
        panic!("expected an assertion");
    };
    assert_eq!(*assertion, Assertion::Fires { rule: "LoanFallsOverdue".to_owned(), negated: true });
}

#[test]
fn seeing_names_one_value_on_one_surface() {
    // Not "somewhere on screen". A step asking whether a word was anywhere would
    // be answered by the wrong thing and pass.
    let journey = first();
    let Clause::Sees { actor, subject, surface, negated, .. } = &journey.steps[0].clauses[4] else {
        panic!("expected an observation");
    };
    assert_eq!(
        (actor.as_str(), subject.as_written().as_str(), surface.as_str()),
        ("ada", "loan.status", "MemberShelf")
    );
    assert!(!negated);
}

/// `after:` names the journey this one continues from. It is also a clause —
/// `after 1.hour` — and the two are told apart the way every block key is: a
/// colon, and a place above the steps rather than under one.
#[test]
fn a_journey_can_say_which_journey_it_continues_from() {
    let journeys = parse("journey B {\n    after: A\n    1. they act\n        then x = 1\n}\n")
        .expect("parses");
    assert_eq!(journeys[0].after().map(|ground| ground.journey.as_str()), Some("A"));
}

#[test]
fn an_ordinary_journey_continues_from_nothing() {
    assert!(first().after().is_none());
    assert!(first().uses.is_empty());
}

/// The clause is untouched: `after 1.hour` under a step is still time passing.
#[test]
fn after_under_a_step_is_still_time_passing() {
    let journeys =
        parse("journey B {\n    1. a day goes by\n        after 1.day\n}\n").expect("parses");
    assert!(journeys[0].after().is_none());
    assert!(matches!(journeys[0].steps[0].clauses[0], Clause::After { .. }));
}

#[test]
fn a_journey_continues_from_one_journey() {
    let error = parse("journey B {\n    after: A\n    after: C\n}\n").expect_err("only one");
    assert!(error.message.contains("this is the second"), "{error:?}");
}

#[test]
fn continuing_from_nothing_named_is_refused() {
    let error = parse("journey B {\n    after:\n}\n").expect_err("names none");
    assert!(error.message.contains("names none"), "{error:?}");
}

// --- uses: another journey as setup -----------------------------------

fn uses_of(source: &str) -> Vec<inspect_journey::Use> {
    parse(source).expect("parses").remove(0).uses
}

fn renamed(pairs: &[(&str, &str)]) -> Option<Vec<inspect_journey::Rename>> {
    Some(
        pairs
            .iter()
            .map(|(from, to)| inspect_journey::Rename {
                from: (*from).to_owned(),
                to: (*to).to_owned(),
            })
            .collect(),
    )
}

/// One line per use, each naming a journey and which of its names this one
/// takes over, and as what.
#[test]
fn a_journey_can_use_others_and_rename_what_it_takes() {
    let uses = uses_of(
        "journey L {\n    uses: SignsUp with user as ines\n    uses: SignsUp with user as omar, \
         account as theirs\n    uses: StocksTheShelf\n}\n",
    );
    let read: Vec<_> =
        uses.iter().map(|used| (used.journey.as_str(), used.renames.clone(), used.line)).collect();
    assert_eq!(
        read,
        vec![
            ("SignsUp", renamed(&[("user", "ines")]), 2),
            ("SignsUp", renamed(&[("user", "omar"), ("account", "theirs")]), 3),
            ("StocksTheShelf", renamed(&[]), 4),
        ]
    );
}

/// `after:` is the use that keeps every name, and walks first wherever it is
/// written, so everything later sees one list in the order it runs.
#[test]
fn after_is_the_first_use_and_keeps_every_name() {
    let uses = uses_of("journey L {\n    uses: B with x as y\n    after: A\n}\n");
    assert_eq!(uses.len(), 2);
    assert_eq!((uses[0].journey.as_str(), uses[0].renames.clone(), uses[0].line), ("A", None, 3));
    assert_eq!(uses[1].journey, "B");
}

/// Written below a step, it would walk before step 1 and read after it.
#[test]
fn a_use_goes_above_the_steps() {
    let error = parse("journey B {\n    1. one\n        then x = 1\n    uses: A\n}\n")
        .expect_err("below the steps");
    assert_eq!(error.line, 4);
    assert!(error.message.contains("above the steps"), "{error:?}");
}

/// A name is letters, digits and `_` anywhere but first: `second_copy` is one.
#[test]
fn a_use_hands_over_names_with_underscores() {
    let uses = uses_of("journey L {\n    uses: Shelves with copy as second_copy\n}\n");
    assert_eq!(uses[0].renames, renamed(&[("copy", "second_copy")]));
    let uses = uses_of("journey L {\n    uses: Shelves with _copy as copy_2\n}\n");
    assert_eq!(uses[0].renames, renamed(&[("_copy", "copy_2")]));
}

#[test]
fn using_nothing_named_is_refused() {
    let error = parse("journey B {\n    uses:\n}\n").expect_err("names none");
    assert!(error.message.contains("names none"), "{error:?}");
}

#[test]
fn a_use_is_one_journey_and_what_it_hands_over() {
    for (written, says) in [
        ("uses: A B", "`uses: Journey with name as other`"),
        ("uses: A with", "`with` names nothing"),
        ("uses: A with user", "`user as other`"),
        ("uses: A with user as", "`user as other`"),
        ("uses: A with user as ines omar", "`user as other`"),
        ("uses: A with user as ines,", "an empty pair"),
        ("uses: A with user as x.y", "`x.y` is not a name"),
        ("uses: A with user.name as y", "`user.name` is not a name"),
        ("uses: A with user as config", "`config` is the spec's"),
        ("uses: A, with user as y", "`A,` is not a journey's name"),
        ("uses: A with user as ines, user as omar", "`user` is handed over twice"),
        ("uses: A with user as ines, other as ines", "`ines` is given twice"),
    ] {
        let error = parse(&format!("journey B {{\n    {written}\n}}\n")).expect_err(written);
        assert!(error.message.contains(says), "{written}: {error:?}");
        assert_eq!(error.line, 2, "{written}");
    }
}

// --- the world a file lays out ------------------------------------------

const WITH_A_WORLD: &str = "\
world {
    cast:
        ada:  Member
        copy: catalogue/Copy
    given:
        copy.status = available
}

journey AMemberBorrows {
    1. they borrow it
        ada does MemberBorrows(ada, copy) on MemberShelf
}

journey AMemberHasNothing {
    world: none
    1. they borrow it
        ada does MemberBorrows(ada, copy) on MemberShelf
}
";

#[test]
fn every_journey_in_the_file_takes_its_world() {
    let journeys = parse(WITH_A_WORLD).expect("parses");
    let shared = journeys[0].inherits.as_ref().expect("inherits");
    assert_eq!(shared.cast.len(), 2);
    assert_eq!(shared.given.len(), 1);
}

/// The opt-out, which the design needs: a journey about somebody who has no
/// identity yet cannot start from a world where they have one, and belongs in
/// the file with the others about them.
#[test]
fn a_journey_can_decline_it() {
    let journeys = parse(WITH_A_WORLD).expect("parses");
    assert!(journeys[1].inherits.is_none(), "`world: none` starts from nothing");
}

/// Declining and there being nothing to decline are the same at the walk and
/// must not be the same in the file: the first is a decision.
#[test]
fn a_file_with_no_world_leaves_every_journey_with_none() {
    let journeys =
        parse("journey J {\n    1. they act\n        ada does A() on S\n}\n").expect("parses");
    assert!(journeys[0].inherits.is_none());
}

#[test]
fn a_world_says_nothing_but_who_is_there_and_how_things_stand() {
    let error = parse("world {\n    1. they act\n}\n").expect_err("no steps in a world");
    assert!(error.message.contains("`cast:` and `given:`"), "{error:?}");
}

/// One per file. Two would leave a reader working out which a journey took by
/// counting lines.
#[test]
fn a_file_lays_out_one_world() {
    let error = parse("world {\n}\nworld {\n}\n").expect_err("only one");
    assert!(error.message.contains("this is the second"), "{error:?}");
}

/// Before the journeys that take it. One declared below them would change what
/// they mean from further down the page, and reading order is the only order
/// there is here.
#[test]
fn a_world_comes_before_the_journeys_that_take_it() {
    let error = parse("journey J {\n    1. they act\n        ada does A() on S\n}\nworld {\n}\n")
        .expect_err("too late");
    assert!(error.message.contains("already has one above"), "{error:?}");
}

#[test]
fn a_journey_takes_the_world_or_declines_it_and_nothing_else() {
    let error = parse("journey J {\n    world: some\n}\n").expect_err("no third option");
    assert!(error.message.contains("`world: none`"), "{error:?}");
}

/// `cannot do`, the mirror of `cannot see`. A journey has no other way to say
/// that a block working is the point of the step.
#[test]
fn an_act_can_be_written_as_one_that_cannot_happen() {
    let journeys = parse(
        "journey J {\n    1. they cannot ask again\n        bruno cannot do \
         MemberAsksToChat(bruno, ada) on GroupMembers\n}\n",
    )
    .expect("parses");
    let Clause::Does { actor, trigger, negated, .. } = &journeys[0].steps[0].clauses[0] else {
        panic!("expected an act");
    };
    assert_eq!((actor.as_str(), trigger.as_str(), *negated), ("bruno", "MemberAsksToChat", true));
}

#[test]
fn an_ordinary_act_is_not_negated() {
    let Clause::Does { negated, .. } = &first().steps[0].clauses[0] else {
        panic!("expected an act");
    };
    assert!(!negated);
}

/// An act the spec refuses makes nothing, so there is nothing to catch — and a
/// name bound to whatever happened to be created anyway would be the worst of
/// both.
#[test]
fn an_act_that_cannot_happen_cannot_catch_anything() {
    let error = parse(
        "journey J {\n    1. they cannot\n        bruno cannot do Ask(bruno) on S creating \
         it: Thing\n}\n",
    )
    .expect_err("creates nothing");
    assert!(error.message.contains("creates nothing to name"), "{error:?}");
}

/// `bruno sees proposal.decision on GroupMembers in room` — which instance of
/// the surface's context they are at. Split off the *tail*, because `in` is a
/// word a subject may contain and a surface name is one word.
#[test]
fn seeing_can_say_which_one_it_is_looking_at() {
    let journeys = parse(
        "journey J {\n    1. they open the room they were invited to\n        bruno sees \
         proposal.decision on GroupMembers in room\n}\n",
    )
    .expect("parses");
    let Clause::Sees { subject, surface, contexts, .. } = &journeys[0].steps[0].clauses[0] else {
        panic!("expected an observation");
    };
    assert_eq!(
        (subject.as_written().as_str(), surface.as_str(), contexts.as_slice()),
        ("proposal.decision", "GroupMembers", ["room".to_owned()].as_slice())
    );
}

/// A surface with two contexts is at two things, and `in` names both.
#[test]
fn seeing_can_name_several_contexts() {
    let journeys = parse(
        "journey J {\n    1. they look at a link\n        ada sees link.label on \
         DeviceManagement in ada, link\n}\n",
    )
    .expect("parses");
    let Clause::Sees { surface, contexts, .. } = &journeys[0].steps[0].clauses[0] else {
        panic!("expected an observation");
    };
    assert_eq!(surface, "DeviceManagement");
    assert_eq!(contexts, &["ada".to_owned(), "link".to_owned()]);
}

#[test]
fn naming_several_and_leaving_one_empty_is_refused() {
    let error = parse(
        "journey J {\n    1. they look\n        ada sees l.label on DeviceManagement in ada, \n}\n",
    )
    .expect_err("one names nothing");
    assert!(error.message.contains("names nothing"), "{error:?}");
}

/// And a line that does not say which reads exactly as it did before: the
/// whole tail is the surface.
#[test]
fn seeing_without_one_names_no_context() {
    let Clause::Sees { surface, contexts, .. } = &first().steps[0].clauses[4] else {
        panic!("expected an observation");
    };
    assert_eq!((surface.as_str(), contexts.is_empty()), ("MemberShelf", true));
}

#[test]
fn saying_which_one_and_naming_nothing_is_refused() {
    let error = parse(
        "journey J {\n    1. they look\n        bruno sees p.decision on GroupMembers in \n}\n",
    )
    .expect_err("names nothing");
    assert!(error.message.contains("names nothing"), "{error:?}");
}

/// An act's surface is where it happens, and an act says *which* one with its
/// arguments. Without this the surface is `GroupMembers in room` and the
/// reader is told there is no such surface, which sends them looking for a
/// spelling mistake in a line that has none.
#[test]
fn an_act_that_says_in_is_told_what_in_is_for() {
    let error = parse(
        "journey J {\n    1. they propose\n        bruno does MemberProposes(room) on \
         GroupMembers in room\n}\n",
    )
    .expect_err("an act does not take a context");
    assert!(error.message.contains("`GroupMembers` is it"), "{error:?}");
}

#[test]
fn the_ending_is_prose_and_stays_prose() {
    let journey = first();
    assert_eq!(journey.ends, ["The copy is back on the shelf and Ada owes nothing."]);
}

// --- what a file gets wrong -------------------------------------------------
//
// A journey is written by somebody describing what a person should be able to
// do, and often by an agent. Every message here names the line and says what
// was expected, because the alternative is a tool that says "syntax error" to
// something that is one comma from working.

fn refuse(source: &str) -> String {
    parse(source).expect_err("this should not parse").to_string()
}

#[test]
fn a_journey_that_is_never_closed_says_which_one() {
    let error = refuse("journey Unfinished {\n    goal: nothing\n");
    assert!(error.contains("line 1"), "{error}");
    assert!(error.contains("Unfinished"), "{error}");
    assert!(error.contains("never closed"), "{error}");
}

#[test]
fn a_step_without_a_number_is_not_a_step() {
    // Which makes it a clause, and there is no clause there — so the error is
    // about the line somebody actually wrote rather than about a missing one.
    let error = refuse("journey J {\n    they borrow it\n}\n");
    assert!(error.contains("line 2"), "{error}");
}

#[test]
fn an_act_with_no_surface_says_so() {
    // An act happens somewhere. A trigger fired at no boundary is a system
    // event, and the whole point of a journey is that a person did it.
    let error =
        refuse("journey J {\n    1. they borrow it\n        ada does MemberBorrows(ada)\n}\n");
    assert!(error.contains("line 3"), "{error}");
    assert!(error.contains("on <Surface>"), "{error}");
}

#[test]
fn an_act_with_unclosed_arguments_says_so() {
    let error =
        refuse("journey J {\n    1. x\n        ada does MemberBorrows(ada on MemberShelf\n}\n");
    assert!(error.contains("closed with `)`"), "{error}");
}

#[test]
fn a_clause_that_asserts_nothing_says_so() {
    let error = refuse("journey J {\n    1. x\n        then loan\n}\n");
    assert!(error.contains("asserts nothing"), "{error}");
}

#[test]
fn an_after_that_is_not_a_duration_says_so() {
    // `after 3` is a number, not a length of time, and the difference is the
    // whole of what the clause does.
    let error = refuse("journey J {\n    1. x\n        after 3\n}\n");
    assert!(error.contains("not a duration"), "{error}");
}

#[test]
fn a_clause_written_before_any_step_is_refused_rather_than_absorbed() {
    // Prose runs on across lines, so this would otherwise become another
    // sentence of the goal — and a journey that runs with fewer assertions than
    // somebody wrote is the false green this design exists to refuse.
    let error = refuse("journey J {\n    goal: g\n    then loan.status = open\n}\n");
    assert!(error.contains("line 3"), "{error}");
    assert!(error.contains("belongs under a step"), "{error}");
}

/// The reproduction as filed: the goal wraps onto a line whose first word is
/// `then`, and the line is prose (issue #43).
#[test]
fn a_goal_wrapping_onto_then_is_still_prose() {
    let source = "journey GoalWrapsOntoThen {\n    goal: The member prints a card, and the desk\n          then hands it over.\n    cast:\n        ada: s/Member\n    1. print\n        ada does PrintCard(ada) on Desk\n}\n";
    let journeys = parse(source).expect("a wrapped goal is prose");
    assert_eq!(journeys[0].goal, ["The member prints a card, and the desk", "then hands it over."]);
    assert_eq!(journeys[0].steps.len(), 1);
}

/// The same for `ends:`, and for the other two words.
#[test]
fn ends_wrapping_onto_any_clause_word_is_still_prose() {
    for word in ["then", "after", "stipulate"] {
        let source = format!(
            "journey J {{\n    1. s\n        then a.b = c\n    ends: and somebody\n        {word} reads it twice\n}}\n"
        );
        let journeys = parse(&source).unwrap_or_else(|error| panic!("{word}: {error:?}"));
        assert_eq!(journeys[0].ends[1], format!("{word} reads it twice"));
    }
}

/// Deeper than the key is not enough to be prose: a line that reads as a
/// clause is one, written before any step, and is refused.
#[test]
fn a_clause_indented_under_the_goal_is_still_refused() {
    for clause in ["then loan.status = open", "after 1.day", "stipulate a.b = c"] {
        let error = refuse(&format!("journey J {{\n    goal: g\n        {clause}\n}}\n"));
        assert!(error.contains("belongs under a step"), "{clause}: {error}");
    }
}

/// Level with the key, a clause word is refused whether or not the rest
/// reads as a clause: it is not a wrapped line.
#[test]
fn a_clause_word_level_with_the_goal_is_refused() {
    let error = refuse("journey J {\n    goal: g\n    then hands it over\n}\n");
    assert!(error.contains("belongs under a step"), "{error}");
    // It may equally be prose the author meant to wrap, so the message says
    // how to write that too.
    assert!(error.contains("if it continues `goal:`, indent it under the prose"), "{error}");
}

/// The same hint for `ends:`, naming the block it is under.
#[test]
fn a_clause_word_level_with_ends_gets_the_same_hint() {
    let error = refuse(
        "journey J {\n    1. s\n        then a.b = c\n    ends: and somebody\n    after reading it\n}\n",
    );
    assert!(error.contains("line 5"), "{error}");
    assert!(error.contains("belongs under a step"), "{error}");
    assert!(error.contains("if it continues `ends:`, indent it under the prose"), "{error}");
}

/// A whole clause already deeper than the key would be refused however far it
/// were indented, so telling its author to indent it would send them in a
/// circle: it is told to move instead.
#[test]
fn a_whole_clause_under_the_goal_is_told_to_move_not_indent() {
    let error = refuse("journey J {\n    goal: g\n        then loan.status = open\n}\n");
    assert!(error.contains("belongs under a step: move it there"), "{error}");
    assert!(!error.contains("indent"), "{error}");
}

/// Level with the key, a whole clause is told the same: indenting it would
/// only reach the refusal above. Which message wins depends on the order the
/// two checks run in, so this pins it.
#[test]
fn a_whole_clause_level_with_the_goal_is_told_to_move_not_indent() {
    let error = refuse("journey J {\n    goal: g\n    then loan.status = open\n}\n");
    assert!(error.contains("line 3"), "{error}");
    assert!(error.contains("belongs under a step: move it there"), "{error}");
    assert!(!error.contains("indent"), "{error}");
}

/// A known limit, pinned: prose that happens to read as a clause — `then the
/// bell fires` parses as an assertion about a rule named `the bell` — is
/// refused even deeper than the key. Indenting cannot help, so the message
/// offers the way out that can: rewording the line.
#[test]
fn prose_that_reads_as_a_clause_is_told_to_reword() {
    for wrap in ["then the bell fires", "then hands it in person", "then a < b, roughly"] {
        let error = refuse(&format!(
            "journey J {{\n    goal: The member rings, and the desk\n        {wrap}\n}}\n"
        ));
        assert!(error.contains("line 3"), "{wrap}: {error}");
        assert!(
            error.contains("if it is prose, reword it so the line does not open with `then`"),
            "{wrap}: {error}"
        );
        assert!(!error.contains("move it under a step"), "{wrap}: {error}");
    }
}

/// `goal:` alone on its line, with the prose beneath it: a clause word deeper
/// than the key wraps, as it does after inline prose. This is deliberate and
/// differs from the triage plan on #43, which asked for this layout to be
/// refused with a hint; the rule as landed in #44 keys on the key's indent,
/// not on the prose column, and this layout follows from that.
#[test]
fn goal_alone_on_its_line_wraps_onto_then() {
    let source = "journey J {\n    goal:\n        The member prints a card, and the desk\n        then hands it over.\n}\n";
    let journeys = parse(source).expect("a goal written beneath its key is prose");
    assert_eq!(journeys[0].goal, ["The member prints a card, and the desk", "then hands it over."]);
}

/// A known gap, pinned so it cannot change unnoticed: a line opening with a
/// clause word, deeper than the key, that does *not* read as a clause is taken
/// as prose — so a clause with a typo written before any step is absorbed into
/// the goal rather than refused. No indentation rule can tell it apart from a
/// hanging indent that wraps onto `then` (see
/// `ends_wrapping_onto_any_clause_word_is_still_prose`); closing this is a
/// grammar decision, not a parser fix.
#[test]
fn a_malformed_clause_under_the_goal_is_read_as_prose() {
    let journeys = parse("journey J {\n    goal: g\n        then loan.status open\n}\n")
        .expect("the gap: a malformed clause deeper than the key is prose");
    assert_eq!(journeys[0].goal, ["g", "then loan.status open"]);
}

#[test]
fn prose_that_merely_reads_like_a_clause_is_still_prose() {
    // "they see" and "they do" are how anybody writes a goal, and only the
    // three words that open a clause and nothing else are refused.
    let journeys =
        parse("journey J {\n    goal: they see it and they do too\n}\n").expect("this is prose");
    assert_eq!(journeys[0].goal, ["they see it and they do too"]);
}

#[test]
fn a_file_that_does_not_start_with_a_journey_says_what_was_expected() {
    let error = refuse("cast:\n    ada: Member\n");
    assert!(error.contains("journey <Name>"), "{error}");
}

// --- the shapes of a value ---------------------------------------------------

fn only_clause(text: &str) -> Clause {
    let source = format!("journey J {{\n    1. x\n        {text}\n}}\n");
    let mut journeys = parse(&source).expect("parses");
    journeys.remove(0).steps.remove(0).clauses.remove(0)
}

#[test]
fn the_comparison_operators_are_read_longest_first() {
    // `<=` must not be read as `<` with a stray `=`, and `!=` must not be read
    // as a bare `=` — which is the classic way a hand-written operator table
    // silently inverts an assertion.
    for (written, expected) in [
        ("=", Comparison::Equal),
        ("!=", Comparison::NotEqual),
        ("<", Comparison::Less),
        ("<=", Comparison::LessOrEqual),
        (">", Comparison::Greater),
        (">=", Comparison::GreaterOrEqual),
    ] {
        let Clause::Then { assertion: Assertion::Compare { operator, .. }, .. } =
            only_clause(&format!("then member.open_loan_count {written} 5"))
        else {
            panic!("expected a comparison for `{written}`");
        };
        assert_eq!(operator, expected, "`{written}` was read as `{}`", operator.as_str());
    }
}

#[test]
fn a_set_of_things_already_named_is_a_set() {
    let Clause::Does { arguments, .. } =
        only_clause("ada does PersonDeletes(ada, {note, other}) on Conversation")
    else {
        panic!("expected an act");
    };
    assert_eq!(arguments.len(), 2, "the comma inside the braces is not an argument break");
    assert_eq!(arguments[1].as_written(), "{note, other}");
}

#[test]
fn a_bare_word_stays_a_name_for_the_walker_to_settle() {
    // `open` is a state a spec declares and `copy` is somebody the journey
    // cast, and they are the same shape. A parser that guessed would hand the
    // *name* `copy` to a rule expecting the copy — so both stay names, and the
    // walker, which knows what the journey has bound, decides.
    let Clause::Then { assertion: Assertion::Compare { right, .. }, .. } =
        only_clause("then loan.status = open")
    else {
        panic!("expected a comparison");
    };
    assert_eq!(
        right,
        Term::Path(inspect_journey::Path { root: "open".to_owned(), segments: Vec::new() })
    );

    let Clause::Then { assertion: Assertion::Compare { right, .. }, .. } =
        only_clause("then loan.status = other.status")
    else {
        panic!("expected a comparison");
    };
    assert_eq!(right.as_written(), "other.status");
}

#[test]
fn a_written_literal_is_still_a_literal() {
    // Only the shapes that cannot be a name: quoted text, numbers, durations,
    // and the three words the language spells out.
    for (written, expected) in [
        ("\"Ada\"", Value::Str("Ada".to_owned())),
        ("5", Value::Int(5)),
        ("21.days", Value::Duration(inspect_sim::Duration::of_millis(21 * 86_400_000))),
        ("true", Value::Bool(true)),
        ("null", Value::Null),
    ] {
        let Clause::Then { assertion: Assertion::Compare { right, .. }, .. } =
            only_clause(&format!("then a.b = {written}"))
        else {
            panic!("expected a comparison for `{written}`");
        };
        assert_eq!(right, Term::Literal(expected), "`{written}`");
    }
}

#[test]
fn a_comment_is_dropped_wherever_it_sits() {
    let Clause::Then { assertion, .. } = only_clause("then loan.status = open  -- for now") else {
        panic!("expected an assertion");
    };
    assert_eq!(
        assertion,
        Assertion::Compare {
            left: inspect_journey::Path {
                root: "loan".to_owned(),
                segments: vec!["status".to_owned()]
            },
            operator: Comparison::Equal,
            right: Term::Path(inspect_journey::Path {
                root: "open".to_owned(),
                segments: Vec::new(),
            }),
        }
    );
}

#[test]
fn a_wrapped_clause_is_one_clause() {
    // The act, the surface and what it caught, on three lines, because one line
    // with all of it is not something anybody reads.
    let source = "journey J {\n    1. x\n        ada does MemberBorrows(ada, copy)\n            on MemberShelf\n            creating loan: Loan\n}\n";
    let journeys = parse(source).expect("parses");
    assert_eq!(journeys[0].steps[0].clauses.len(), 1);
    let Clause::Does { surface, creating, .. } = &journeys[0].steps[0].clauses[0] else {
        panic!("expected an act");
    };
    assert_eq!(surface, "MemberShelf");
    let names: Vec<&str> = creating.iter().map(|caught| caught.cast.name.as_str()).collect();
    assert_eq!(names, ["loan"]);
}

#[test]
fn a_line_at_the_same_indent_is_the_next_clause_and_not_a_continuation() {
    let source = "journey J {\n    1. x\n        then a.b = open\n        then c.d = open\n}\n";
    let journeys = parse(source).expect("parses");
    assert_eq!(journeys[0].steps[0].clauses.len(), 2);
}

#[test]
fn two_dashes_inside_a_string_are_text_rather_than_a_comment() {
    // The comment cut ran before anything knew about quotes, so a title with a
    // dash in it lost its closing brace and was reported as a malformed field
    // list — an error about the shape of the line, when the fault was a dash
    // inside a literal. An em-dash in a title is not exotic; it is how people
    // write.
    let journeys = parse(
        "journey J {\n    given:\n        book: catalogue/Book { title: \"Ada -- a life\" }\n}",
    )
    .expect("a dash inside a string does not end the line");

    let Given::Instance { fields, .. } = &journeys[0].given[0] else {
        panic!("an instance: {:?}", journeys[0].given[0]);
    };
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].0, "title");
    assert_eq!(fields[0].1, Term::Literal(Value::Str("Ada -- a life".to_owned())));
}

#[test]
fn one_dash_is_not_a_comment() {
    // It takes two. A hyphen in a step title is ordinary English, and reading
    // it as the start of a comment silently truncates the title at the word —
    // the step still walks, and its heading has quietly lost half of itself.
    let journeys =
        parse("journey J {\n    1. they re-shelve it\n        after 1.day\n}").expect("parses");
    assert_eq!(journeys[0].steps[0].title, "they re-shelve it");
}

#[test]
fn a_real_comment_after_a_string_still_ends_the_line() {
    // The other direction, so the fix above cannot be "never cut at all".
    let journeys = parse(
        "journey J {\n    given:\n        book: catalogue/Book { title: \"Ada\" }  -- their life\n}",
    )
    .expect("parses");

    let Given::Instance { fields, .. } = &journeys[0].given[0] else {
        panic!("an instance");
    };
    assert_eq!(fields[0].1, Term::Literal(Value::Str("Ada".to_owned())));
}

#[test]
fn a_cast_member_needs_both_halves() {
    // Half a cast line binds a name to nothing or nothing to a type, and every
    // clause that mentions it afterwards then reads against a hole. Refusing
    // the file is the only answer that leaves the author somewhere to look.
    for text in ["ada:", ": Member", ":"] {
        let message = refuse(&format!("journey J {{\n    cast:\n        {text}\n}}"));
        assert!(message.contains("name and a type"), "{text}: {message}");
    }
}

#[test]
fn a_given_carries_the_fields_it_was_written_with() {
    // The instance form. Dropping the fields would leave an instance of the
    // right type with none of the state the journey said it starts in, and
    // every later assertion about that state would answer undecided.
    let journeys =
        parse("journey J {\n    given:\n        note: Message { author: ada, body: \"hello\" }\n}")
            .expect("it parses");
    let Some(Given::Instance { name, type_expr, fields, .. }) = journeys[0].given.first() else {
        panic!("a given instance: {:#?}", journeys[0].given)
    };
    assert_eq!(name, "note");
    assert_eq!(type_expr, "Message");
    assert_eq!(fields.len(), 2, "{fields:#?}");
    assert_eq!(fields[0].0, "author");
    assert_eq!(fields[1], ("body".to_owned(), Term::Literal(Value::Str("hello".to_owned()))));
}

#[test]
fn an_empty_field_list_is_an_instance_with_no_state_rather_than_an_error() {
    let journeys =
        parse("journey J {\n    given:\n        note: Message { }\n}").expect("it parses");
    let Some(Given::Instance { fields, .. }) = journeys[0].given.first() else {
        panic!("a given instance")
    };
    assert!(fields.is_empty());
}

#[test]
fn a_brace_closes_and_the_comma_after_it_separates_again() {
    // `X(copy, {a, b}, member)` is three arguments. A splitter that opened on
    // `{` and never closed would swallow everything after it into the second,
    // and the trigger would be called with two arguments where the spec
    // declares three — silently, and matched positionally.
    let Clause::Does { arguments, .. } =
        only_clause("ada does Post(copy, {one, two}, ada) on Wall")
    else {
        panic!("an act")
    };
    assert_eq!(arguments.len(), 3, "{arguments:#?}");
    assert_eq!(arguments[0], Term::Path(path_of("copy")));
    assert_eq!(arguments[2], Term::Path(path_of("ada")));
    let Term::Set(items) = &arguments[1] else { panic!("a set: {:#?}", arguments[1]) };
    assert_eq!(items.len(), 2);
}

/// A bare name, as `term` would read it.
fn path_of(name: &str) -> inspect_journey::Path {
    let Clause::Then { assertion: Assertion::Compare { left, .. }, .. } =
        only_clause(&format!("then {name} = x"))
    else {
        panic!("a comparison")
    };
    left
}

#[test]
fn an_assignment_keeps_everything_to_the_right_of_the_equals() {
    // Off by one either way and the value carries the operator with it, which
    // parses as a name rather than failing — so the field is set to something
    // spelled `= "Ada"` and every comparison against it quietly says no.
    let journeys =
        parse("journey J {\n    given:\n        ada.name = \"Ada\"\n}").expect("it parses");
    assert_eq!(
        journeys[0].given.first(),
        Some(&Given::Assign {
            path: path_of("ada.name"),
            value: Term::Literal(Value::Str("Ada".to_owned())),
            line: 3,
        })
    );
}

#[test]
fn a_given_written_as_a_comparison_is_refused_rather_than_split() {
    // `given` states what is so, and `>=` states a range. Splitting on the `=`
    // inside it would bind a field named `ada.open_loan_count >` — a name
    // nothing will ever read, so the journey would run with that precondition
    // silently absent.
    for text in ["ada.open_loan_count >= 3", "ada.name != \"Ada\"", "ada.count <= 3"] {
        let message = refuse(&format!("journey J {{\n    given:\n        {text}\n}}"));
        assert!(message.contains("expected"), "{text}: {message}");
    }
}

#[test]
fn a_given_line_knows_which_line_it_was_on() {
    // What the report points at. Every given on line zero sends the author to
    // the top of the file for a fault three screens down.
    let journeys =
        parse("journey J {\n    given:\n        ada.name = \"Ada\"\n        note: Message { }\n}")
            .expect("it parses");
    let lines: Vec<usize> = journeys[0].given.iter().map(Given::line).collect();
    assert_eq!(lines, vec![3, 4]);
}

/// Issue #10. A set is a value a `given` can hold, and the brace that opens it
/// was taken for the brace that opens an instance's fields — so the line was
/// read as a cast entry and refused as `expected <name>: <Type>`, an error
/// about a shape the author never wrote.
mod set_literals_in_given {
    use super::*;

    fn given_set(written: &str) -> Vec<Term> {
        let source = format!("journey J {{\n    given:\n        r.tags = {written}\n}}");
        let journeys = parse(&source).unwrap_or_else(|error| panic!("`{written}`: {error}"));
        match journeys[0].given.first() {
            Some(Given::Assign { path, value: Term::Set(items), line: 3 }) => {
                assert_eq!(path, &path_of("r.tags"));
                items.clone()
            }
            other => panic!("`{written}`: expected a set assigned to r.tags, got {other:#?}"),
        }
    }

    fn text(value: &str) -> Term {
        Term::Literal(Value::Str(value.to_owned()))
    }

    #[test]
    fn a_set_of_strings_is_an_assignment() {
        assert_eq!(given_set("{\"a\", \"b\"}"), vec![text("a"), text("b")]);
        assert_eq!(given_set("{\"a\"}"), vec![text("a")]);
    }

    #[test]
    fn a_set_of_names_is_an_assignment() {
        assert_eq!(given_set("{a, b}"), vec![Term::Path(path_of("a")), Term::Path(path_of("b"))]);
    }

    #[test]
    fn an_empty_set_is_an_assignment() {
        assert!(given_set("{}").is_empty());
        assert!(given_set("{ }").is_empty());
    }

    /// A world's `given:` is read by the same line reader, and was refused the
    /// same way.
    #[test]
    fn a_world_takes_a_set_too() {
        let journeys = parse(
            "world {\n    cast:\n        r: Repo\n    given:\n        r.tags = {\"a\"}\n}\n\
             journey J {\n    1. look\n        then r.flag = false\n}",
        )
        .expect("it parses");
        let world = journeys[0].inherits.as_ref().expect("the journey takes the world");
        assert!(
            matches!(world.given.first(), Some(Given::Assign { value: Term::Set(items), .. }) if items.len() == 1),
            "{:#?}",
            world.given
        );
    }

    /// The instance form is told apart by where the brace is: after a
    /// `name: Type`, with no `=` before it. An `=` *inside* the braces is part
    /// of a field's value and must not turn the instance into an assignment.
    #[test]
    fn an_instance_whose_field_holds_an_equals_sign_is_still_an_instance() {
        let journeys =
            parse("journey J {\n    given:\n        note: Message { body: \"a = b\" }\n}")
                .expect("it parses");
        let Some(Given::Instance { name, fields, .. }) = journeys[0].given.first() else {
            panic!("a given instance: {:#?}", journeys[0].given)
        };
        assert_eq!(name, "note");
        assert_eq!(fields[0], ("body".to_owned(), text("a = b")));
    }

    /// A set left open is still a mistake, and the message says what kind.
    #[test]
    fn an_unclosed_set_says_so() {
        let message = refuse("journey J {\n    given:\n        r.tags = {\"a\", \"b\"\n}");
        assert!(message.contains("set"), "{message}");
        assert!(!message.contains("<name>: <Type>"), "{message}");
    }
}

#[test]
fn a_comparison_spelled_the_way_a_programmer_types_it_is_refused() {
    // `==` is not this grammar, and splitting on the first `=` inside it would
    // read the second one as the start of the value — an assertion comparing a
    // path against something spelled `= open`, which is not what anybody wrote
    // and would quietly answer no forever.
    for text in ["then loan.status == open", "then a == b"] {
        let message = refuse(&format!("journey J {{\n    1. they look\n        {text}\n}}"));
        assert!(message.contains("asserts nothing"), "{text}: {message}");
    }
}

#[test]
fn a_comparison_the_grammar_does_have_still_reads() {
    // So the refusal above is a refusal of `==` rather than of comparisons.
    let Clause::Then { assertion: Assertion::Compare { operator, right, .. }, .. } =
        only_clause("then loan.status = open")
    else {
        panic!("a comparison")
    };
    assert_eq!(operator, Comparison::Equal);
    assert_eq!(right, Term::Path(path_of("open")));
}

/// The ways a journey says it should be shown.
///
/// Declaring them is the difference between evidence a harness happened to
/// produce and evidence the journey asked for: the panel can offer the control
/// before a single picture exists, and a tag outside the declaration is
/// something to report rather than a second axis nobody meant.
mod shows {
    use inspect_journey::parse;

    fn one(body: &str) -> Result<Vec<inspect_journey::Journey>, inspect_journey::ParseError> {
        parse(&format!(
            "journey Reading {{\n    goal: something\n{body}\n    1. they look\n        then a.b = c\n}}\n"
        ))
    }

    #[test]
    fn a_journey_declares_the_ways_it_should_be_shown() {
        let journeys = one("    shows:\n        theme: dark, light").expect("it parses");
        let axis = journeys[0].shows.first().expect("one axis");

        assert_eq!(axis.key, "theme");
        assert_eq!(axis.values, ["dark", "light"]);
        assert_eq!(axis.line, 4);
    }

    #[test]
    fn a_journey_may_declare_several() {
        let journeys =
            one("    shows:\n        theme: dark, light\n        platform: ios, android")
                .expect("it parses");
        let keys: Vec<&str> = journeys[0].shows.iter().map(|a| a.key.as_str()).collect();

        // In the order they were written: the author chose which question a
        // reader meets first, and sorting them would take that away.
        assert_eq!(keys, ["theme", "platform"]);
    }

    #[test]
    fn declaring_nothing_is_the_ordinary_case() {
        let journeys = one("").expect("it parses");
        assert!(journeys[0].shows.is_empty());
    }

    /// A control offering one option is a control that does nothing.
    #[test]
    fn an_axis_with_one_value_is_refused() {
        let error = one("    shows:\n        theme: dark").expect_err("it must refuse");
        assert!(error.to_string().contains("at least two values"), "{error}");
    }

    #[test]
    fn an_axis_with_no_values_is_refused() {
        assert!(one("    shows:\n        theme:").is_err());
    }

    #[test]
    fn an_axis_with_no_name_is_refused() {
        let error = one("    shows:\n        : dark, light").expect_err("it must refuse");
        assert!(error.to_string().contains("needs a name"), "{error}");
    }

    #[test]
    fn a_line_that_is_not_an_axis_at_all_is_refused() {
        let error = one("    shows:\n        just some words").expect_err("it must refuse");
        assert!(error.to_string().contains("<name>: <value>"), "{error}");
    }

    /// Two identical options in one dropdown is a typo, and it would be a
    /// dropdown where one of the two entries could never be reached.
    #[test]
    fn an_axis_listing_a_value_twice_is_refused() {
        let error =
            one("    shows:\n        theme: dark, light, dark").expect_err("it must refuse");
        assert!(error.to_string().contains("same value twice"), "{error}");
    }

    #[test]
    fn an_error_names_the_line_it_is_on() {
        let error = one("    shows:\n        theme: dark").expect_err("it must refuse");
        assert_eq!(error.line, 4);
    }

    #[test]
    fn the_block_ends_where_the_next_one_begins() {
        let journeys = parse(
            "journey Reading {\n    shows:\n        theme: dark, light\n\n    cast:\n        ada: Member\n\n    1. they look\n        then a.b = c\n}\n",
        )
        .expect("it parses");

        assert_eq!(journeys[0].shows.len(), 1);
        assert_eq!(journeys[0].cast.len(), 1);
    }
}

/// Naming a moment.
///
/// The one arithmetic in the grammar, and the reason it exists: a rule guarded
/// by `requires: x.expires_at > now` cannot be reached from a world where
/// `expires_at` holds an integer, because an integer cannot be ordered against
/// a timestamp. Before this, every rule with a deadline in it was unreachable.
mod clock {
    use inspect_journey::{Given, Term, parse};

    fn given_value(written: &str) -> Term {
        let source = format!(
            "journey Reading {{\n    goal: x\n    given:\n        inv.expires_at = {written}\n\n    1. a step\n        then inv.status = live\n}}\n"
        );
        let journeys = parse(&source).unwrap_or_else(|error| panic!("`{written}`: {error}"));
        match journeys[0].given.first().expect("one given") {
            Given::Assign { value, .. } => value.clone(),
            other => panic!("expected an assignment, got {other:?}"),
        }
    }

    fn offset(written: &str) -> i64 {
        match given_value(written) {
            Term::Clock { offset, .. } => {
                assert_eq!(offset.months, 0, "`{written}` is fixed time");
                offset.millis
            }
            other => panic!("`{written}` is not a clock term: {other:?}"),
        }
    }

    #[test]
    fn bare_now_is_the_clock_where_it_stands() {
        assert_eq!(offset("now"), 0);
    }

    #[test]
    fn a_moment_after_now() {
        assert_eq!(offset("now + 1.day"), 86_400_000);
        assert_eq!(offset("now + 2.hours"), 7_200_000);
    }

    #[test]
    fn a_moment_before_now() {
        assert_eq!(offset("now - 1.day"), -86_400_000);
        assert_eq!(offset("now - 30.minutes"), -1_800_000);
    }

    /// Calendar months stay months, so the walk can move them on the
    /// calendar where it reads them.
    #[test]
    fn a_moment_months_either_side_of_now() {
        let months = |written: &str| match given_value(written) {
            Term::Clock { offset, .. } => offset,
            other => panic!("`{written}` is not a clock term: {other:?}"),
        };
        assert_eq!(months("now + 1.month"), inspect_sim::Duration::of_months(1));
        assert_eq!(months("now - 2.years"), inspect_sim::Duration::of_months(-24));
    }

    #[test]
    fn it_keeps_what_the_author_wrote() {
        match given_value("now + 1.day") {
            Term::Clock { written, .. } => assert_eq!(written, "now + 1.day"),
            other => panic!("{other:?}"),
        }
    }

    /// Silence here would leave the line reading as the bare name `now`, which
    /// resolves to nothing and reports as an unbound cast member — an error
    /// about the journey when the fault is in the line.
    #[test]
    fn now_followed_by_something_that_is_not_a_duration_is_refused() {
        for written in ["now + 1.fortnight", "now + banana", "now * 2", "now 1.day", "now +"] {
            let source = format!(
                "journey R {{\n    goal: x\n    given:\n        a.b = {written}\n\n    1. s\n        then a.b = c\n}}\n"
            );
            assert!(parse(&source).is_err(), "`{written}` should not read as a moment");
        }
    }

    /// `nowhere` opens with the same three letters and is an ordinary word.
    #[test]
    fn a_word_that_merely_starts_with_now_is_not_a_moment() {
        assert!(matches!(given_value("nowhere"), Term::Path(_)));
    }

    #[test]
    fn a_duration_on_its_own_is_still_a_duration() {
        assert!(matches!(given_value("1.day"), Term::Literal(_)));
    }
}

/// `stipulate may_invite(chat, ines) = true` — the grammar half.
mod stipulating_a_call {
    use inspect_journey::{Clause, Subject, Term, parse};

    fn clause(written: &str) -> Clause {
        let source = format!(
            "journey R {{\n    goal: x\n\n    1. a step\n        stipulate {written}\n}}\n"
        );
        let journeys = parse(&source).unwrap_or_else(|error| panic!("`{written}`: {error}"));
        journeys[0].steps[0].clauses[0].clone()
    }

    #[test]
    fn a_call_is_read_as_a_call() {
        let Clause::Stipulate { subject, .. } = clause("may_invite(chat, ines) = true") else {
            panic!("not a stipulation");
        };
        let Subject::Call { name, arguments } = subject else { panic!("{subject:?}") };

        assert_eq!(name, "may_invite");
        assert_eq!(arguments.len(), 2);
        assert_eq!(arguments[0].as_written(), "chat");
    }

    #[test]
    fn a_call_with_no_arguments_is_still_a_call() {
        let Clause::Stipulate { subject, .. } = clause("in_maintenance() = false") else {
            panic!("not a stipulation");
        };
        let Subject::Call { name, arguments } = subject else { panic!("{subject:?}") };

        assert_eq!(name, "in_maintenance");
        assert!(arguments.is_empty());
    }

    /// The form that was there first, and still is.
    #[test]
    fn a_path_is_still_read_as_a_path() {
        let Clause::Stipulate { subject, .. } = clause("ada.is_at_limit = false") else {
            panic!("not a stipulation");
        };
        assert!(matches!(subject, Subject::Path(_)));
    }

    #[test]
    fn a_call_may_take_a_literal() {
        let Clause::Stipulate { subject, .. } = clause("within_hours(9, 17) = true") else {
            panic!("not a stipulation");
        };
        let Subject::Call { arguments, .. } = subject else { panic!("{subject:?}") };
        assert!(matches!(arguments[0], Term::Literal(_)));
    }

    #[test]
    fn a_call_that_never_closes_is_refused() {
        let source =
            "journey R {\n    goal: x\n\n    1. s\n        stipulate may_invite(a, b = true\n}\n";
        let error = parse(source).expect_err("it must refuse");
        assert!(error.to_string().contains("does not close it"), "{error}");
    }

    #[test]
    fn a_call_with_no_name_is_refused() {
        let source = "journey R {\n    goal: x\n\n    1. s\n        stipulate (a, b) = true\n}\n";
        let error = parse(source).expect_err("it must refuse");
        assert!(error.to_string().contains("needs a name"), "{error}");
    }

    #[test]
    fn the_written_form_reads_back_as_it_was_written() {
        let Clause::Stipulate { subject, .. } = clause("may_invite(chat, ines) = true") else {
            panic!("not a stipulation");
        };
        assert_eq!(subject.as_written(), "may_invite(chat, ines)");
    }
}

/// `where` under `creating`, on its own line or several, answers a call for
/// what the act makes (issue #18).
#[test]
fn an_act_can_say_what_a_call_answers_for_what_it_makes() {
    let journeys = parse(
        "journey J {\n    1. they open one\n        repo does Open(repo) on Tracker\n            \
         creating issue: Issue\n            where audience(issue) = {}\n            \
         where muted(issue, repo) = false\n}\n",
    )
    .expect("parses");
    let Clause::Does { creating, surface, .. } = &journeys[0].steps[0].clauses[0] else {
        panic!("expected an act");
    };
    assert_eq!(surface, "Tracker");
    let [caught] = creating.as_slice() else { panic!("one catch: {creating:?}") };
    assert_eq!(caught.cast.name, "issue");
    let answering = &caught.answering;
    let written: Vec<String> = answering.iter().map(inspect_journey::Where::as_written).collect();
    assert_eq!(written, ["audience(issue)", "muted(issue, repo)"]);
    assert_eq!(answering[0].value, Term::Set(Vec::new()));
    assert_eq!(answering[1].value, Term::Literal(Value::Bool(false)));
}

/// An act with no `where` answers nothing.
#[test]
fn an_act_without_where_answers_nothing() {
    let Clause::Does { creating, .. } = &first().steps[0].clauses[0] else {
        panic!("expected an act");
    };
    assert!(creating.iter().all(|caught| caught.answering.is_empty()));
}

/// Without `creating` there is nothing for it to wait for, and it would
/// otherwise read as part of the surface's name.
#[test]
fn where_without_creating_is_refused_and_says_where_it_belongs() {
    let error = parse(
        "journey J {\n    1. they open one\n        repo does Open(repo) on Tracker\n            \
         where audience(repo) = {}\n}\n",
    )
    .expect_err("nothing to wait for");
    assert!(error.message.contains("belongs under `creating"), "{error:?}");
}

/// A field of what the act makes is what the specification writes, and a
/// journey overruling it mid-act would be a `then` that cannot fail.
#[test]
fn where_about_a_field_is_refused() {
    let error = parse(
        "journey J {\n    1. they open one\n        repo does Open(repo) on Tracker\n            \
         creating issue: Issue\n            where issue.notified = true\n}\n",
    )
    .expect_err("a field");
    assert!(error.message.contains("names a field"), "{error:?}");
    assert!(error.message.contains("`stipulate` it after the act"), "{error:?}");
}

/// A call about anything else could be said before the act, and is.
#[test]
fn where_about_something_else_is_refused() {
    let error = parse(
        "journey J {\n    1. they open one\n        repo does Open(repo) on Tracker\n            \
         creating issue: Issue\n            where audience(repo) = {}\n}\n",
    )
    .expect_err("not about the issue");
    assert!(error.message.contains("is not about `issue`"), "{error:?}");
    assert!(error.message.contains("before the act"), "{error:?}");
}

/// A `where` that is not `<call> = <value>` says what it expected.
#[test]
fn where_without_an_answer_is_refused() {
    let error = parse(
        "journey J {\n    1. they open one\n        repo does Open(repo) on Tracker\n            \
         creating issue: Issue\n            where audience(issue)\n}\n",
    )
    .expect_err("no answer");
    assert!(error.message.contains("expected `where <call> = <value>`"), "{error:?}");
}

/// `where` level with the act rather than under its `creating` is the likeliest
/// slip, and is told where it goes rather than that there is no clause here.
#[test]
fn where_level_with_the_act_says_it_belongs_under_creating() {
    let error = parse(
        "journey J {\n    1. they open one\n        repo does Open(repo) on Tracker\n            \
         creating issue: Issue\n        where audience(issue) = {}\n}\n",
    )
    .expect_err("a where on its own");
    assert!(error.message.contains("indented under the act's `creating"), "{error:?}");
    assert!(!error.message.contains("no clause here"), "{error:?}");
}

/// A `where` inside a quoted answer is part of the answer.
#[test]
fn a_where_whose_answer_quotes_where_parses() {
    let journeys = parse(
        "journey J {\n    1. they open one\n        repo does Open(repo) on Tracker\n            \
         creating issue: Issue\n            where label(issue) = \"x where y\"\n}\n",
    )
    .expect("parses");
    let Clause::Does { creating, .. } = &journeys[0].steps[0].clauses[0] else {
        panic!("expected an act");
    };
    let answering = &creating[0].answering;
    assert_eq!(answering.len(), 1);
    assert_eq!(answering[0].value, Term::Literal(Value::Str("x where y".to_owned())));
}

/// A quoted answer does not throw off where the next `where` begins.
#[test]
fn a_where_after_a_quoted_answer_is_split_where_it_begins() {
    let journeys = parse(
        "journey J {\n    1. they open one\n        repo does Open(repo) on Tracker\n            \
         creating issue: Issue\n            where label(issue) = \"a \u{e9}\"\n            \
         where tag(issue) = \"b\"\n}\n",
    )
    .expect("parses");
    let Clause::Does { creating, .. } = &journeys[0].steps[0].clauses[0] else {
        panic!("expected an act");
    };
    let answering = &creating[0].answering;
    let read: Vec<(String, &Term)> =
        answering.iter().map(|answer| (answer.as_written(), &answer.value)).collect();
    assert_eq!(
        read,
        [
            ("label(issue)".to_owned(), &Term::Literal(Value::Str("a \u{e9}".to_owned()))),
            ("tag(issue)".to_owned(), &Term::Literal(Value::Str("b".to_owned()))),
        ]
    );
}

/// Issue #19: a call in `given` is an answer, not a path to a name nobody
/// bound. With or without a leading `stipulate`, which means the same there.
#[test]
fn a_call_in_given_is_an_answer() {
    for written in ["allowed(b, code) = true", "stipulate allowed(b, code) = true"] {
        let source = format!(
            "journey J {{\n    cast:\n        b: Box\n    given:\n        {written}\n    1. one\n        \
             then b.done = false\n}}\n"
        );
        let journeys = parse(&source).unwrap_or_else(|error| panic!("`{written}`: {error}"));
        let Some(Given::Answer { answer, line: 5 }) = journeys[0].given.first() else {
            panic!("`{written}` is an answer: {:#?}", journeys[0].given)
        };
        assert_eq!(answer.as_written(), "allowed(b, code)");
        assert_eq!(answer.value, Term::Literal(Value::Bool(true)));
    }
}

/// The file's world takes the same lines, which is the point of it: said once
/// for every journey that reaches a rule guarded by the call.
#[test]
fn a_call_in_the_worlds_given_is_an_answer() {
    let journeys = parse(
        "world {\n    cast:\n        b: Box\n    given:\n        allowed(b) = true\n}\n\
         journey J {\n    1. one\n        then b.done = false\n}\n",
    )
    .expect("parses");
    let world = journeys[0].inherits.as_ref().expect("takes the world");
    assert!(
        matches!(world.given.first(), Some(Given::Answer { answer, .. }) if answer.call == "allowed"),
        "{:#?}",
        world.given
    );
}

/// `stipulate` leading a path in `given` is the path, unchanged.
#[test]
fn stipulate_before_a_path_in_given_is_the_assignment() {
    let journeys = parse(
        "journey J {\n    cast:\n        b: Box\n    given:\n        stipulate b.done = true\n    \
         1. one\n        then b.done = true\n}\n",
    )
    .expect("parses");
    assert!(
        matches!(journeys[0].given.first(), Some(Given::Assign { path, .. }) if path.as_written() == "b.done"),
        "{:#?}",
        journeys[0].given
    );
}

#[test]
fn an_unclosed_call_in_given_is_refused_with_the_line() {
    let error = parse(
        "journey J {\n    cast:\n        b: Box\n    given:\n        allowed(b = true\n    1. one\n        \
         then b.done = true\n}\n",
    )
    .expect_err("an unclosed call");
    assert_eq!(error.line, 5);
    assert!(error.message.contains("opens a call and does not close it"), "{error}");
}

/// Issue #31: a second `creating` under an act is a second name, not the rest
/// of the first one's type — and each `where` belongs to the line above it.
#[test]
fn each_creating_line_under_an_act_is_a_name_of_its_own() {
    let journeys = parse(
        "journey J {\n    1. pack\n        ada does Pack(\"x\") on Desk\n            \
         creating box: a/Box\n                where weight(box) = 1\n            \
         creating tag: a/Tag\n                where colour(tag) = \"red\"\n\
         \x20               where size(tag, box) = 2\n}\n",
    )
    .expect("parses");
    let Clause::Does { creating, surface, arguments, .. } = &journeys[0].steps[0].clauses[0] else {
        panic!("expected an act");
    };
    assert_eq!(surface, "Desk");
    assert_eq!(arguments.len(), 1);
    let read: Vec<(&str, &str, Vec<String>)> = creating
        .iter()
        .map(|caught| {
            (
                caught.cast.name.as_str(),
                caught.cast.type_expr.as_str(),
                caught.answering.iter().map(inspect_journey::Where::as_written).collect(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            ("box", "a/Box", vec!["weight(box)".to_owned()]),
            ("tag", "a/Tag", vec!["colour(tag)".to_owned(), "size(tag, box)".to_owned()]),
        ]
    );
}

/// Written on one line, the same: the line is joined before it is read.
#[test]
fn two_creating_on_one_line_are_two_names() {
    let journeys = parse(
        "journey J {\n    1. pack\n        ada does Pack(\"x\") on Desk creating box: Box \
         creating tag: Tag\n}\n",
    )
    .expect("parses");
    let Clause::Does { creating, .. } = &journeys[0].steps[0].clauses[0] else {
        panic!("expected an act");
    };
    let read: Vec<(&str, &str)> = creating
        .iter()
        .map(|caught| (caught.cast.name.as_str(), caught.cast.type_expr.as_str()))
        .collect();
    assert_eq!(read, [("box", "Box"), ("tag", "Tag")]);
}

/// An argument that says `creating` is an argument.
#[test]
fn creating_inside_a_quoted_argument_is_not_a_catch() {
    let journeys = parse(
        "journey J {\n    1. pack\n        ada does Pack(\"a creating b: C\") on Desk\n            \
         creating box: Box\n}\n",
    )
    .expect("parses");
    let Clause::Does { creating, arguments, surface, .. } = &journeys[0].steps[0].clauses[0] else {
        panic!("expected an act");
    };
    assert_eq!(surface, "Desk");
    assert_eq!(arguments, &[Term::Literal(Value::Str("a creating b: C".to_owned()))]);
    assert_eq!(creating.len(), 1);
}

/// One name caught twice would leave the first quietly replaced.
#[test]
fn one_name_caught_twice_by_an_act_is_refused() {
    let error = parse(
        "journey J {\n    1. pack\n        ada does Pack(\"x\") on Desk\n            \
         creating box: Box\n            creating box: Tag\n}\n",
    )
    .expect_err("the same name twice");
    assert!(error.message.contains("catches `box` twice"), "{error:?}");
}

/// A `where` under the second line naming only the first line's instance is
/// about something that line did not make, and is told which line it belongs
/// under — not to `stipulate` it, which could not name an instance the act has
/// yet to make.
#[test]
fn a_where_is_about_the_line_it_is_under() {
    let error = parse(
        "journey J {\n    1. pack\n        ada does Pack(\"x\") on Desk\n            \
         creating box: Box\n            creating tag: Tag\n                \
         where weight(box) = 1\n}\n",
    )
    .expect_err("about the box, under the tag");
    assert!(
        error.message.contains(
            "`where weight(box)` is about `box`, not `tag` — put it under `creating box: …`"
        ),
        "{error:?}"
    );
    assert!(!error.message.contains("stipulate"), "{error:?}");
}

/// About nothing the act catches at all: that one is for `stipulate`.
#[test]
fn a_where_about_no_line_of_the_act_is_for_stipulate() {
    let error = parse(
        "journey J {\n    1. pack\n        ada does Pack(\"x\") on Desk\n            \
         creating box: Box\n            creating tag: Tag\n                \
         where weight(crate) = 1\n}\n",
    )
    .expect_err("about neither");
    assert!(error.message.contains("is not about `tag`"), "{error:?}");
    assert!(error.message.contains("`stipulate` it before the act"), "{error:?}");
}

/// Still nothing to catch from an act that cannot happen, however many lines.
#[test]
fn a_refused_act_catches_nothing_on_any_line() {
    let error = parse(
        "journey J {\n    1. pack\n        ada cannot do Pack(\"x\") on Desk\n            \
         creating box: Box\n            creating tag: Tag\n}\n",
    )
    .expect_err("a refused act");
    assert!(error.message.contains("creates nothing to name"), "{error:?}");
}
