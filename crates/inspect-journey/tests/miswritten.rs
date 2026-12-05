//! A journey written wrong is not a specification that lacks something.
//!
//! A `uses:` line naming no journey, a step whose actor nobody cast, a cast
//! member of a kind the spec has never heard of: each of these is fixed in the
//! `.journey` file. Reported as `unspecified`, they sent an author looking in
//! the `.allium` files for a typo in the journey, and swelled the count a team
//! reads as "what the spec still lacks" with journey typos.
//!
//! So they are `miswritten`, and each test here pairs one with the spec gap it
//! must not be confused with: the line that is still `unspecified`, because a
//! spec gaining what it names is what would make it hold.

#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::LENDING;
use inspect_journey::{Strictness, Verdict, Walk, check, parse, passes, render, walk};

/// What the checker says about the one journey in `source`, by verdict.
fn checked(source: &str) -> Vec<(Verdict, String)> {
    let journeys = parse(source).expect("the journey parses");
    let (graph, program, _) = common::library(LENDING);
    check(journeys.last().expect("one"), &journeys, &graph, &program)
        .into_iter()
        .map(|note| (note.verdict, note.message))
        .collect()
}

/// The last journey in `source`, walked with every journey in it to stand on.
fn walked(source: &str) -> Walk {
    let journeys = parse(source).expect("the journeys parse");
    let (graph, program, sources) = common::library(LENDING);
    walk(journeys.last().expect("one"), &journeys, &graph, &program, &sources)
}

fn verdicts_of(notes: &[(Verdict, String)], verdict: Verdict) -> Vec<&str> {
    notes.iter().filter(|(said, _)| *said == verdict).map(|(_, message)| message.as_str()).collect()
}

// --- what is the journey's -----------------------------------------------

/// An actor nobody in the journey is: no spec could ever make that line hold,
/// so the spec is the wrong place to send the reader.
#[test]
fn an_actor_nobody_cast_is_the_journeys_to_fix() {
    let notes = checked(
        "\
journey Ghost {
    cast:
        ada: Member
        copy: catalogue/Copy
    1. somebody borrows
        bob does MemberBorrows(ada, copy) on MemberShelf
}",
    );
    let wrong = verdicts_of(&notes, Verdict::Miswritten);
    assert!(wrong.iter().any(|message| message.contains("`bob` is nobody")), "{notes:?}");
    assert!(verdicts_of(&notes, Verdict::Unspecified).is_empty(), "{notes:?}");
}

/// A cast member of a kind the spec does not have: the walk cannot make
/// anybody of it, so every step that names them reads against nobody. The fix
/// is the journey's cast line.
#[test]
fn a_cast_member_of_no_kind_the_spec_has_is_the_journeys_to_fix() {
    let notes = checked(
        "\
journey Phantom {
    cast:
        ada: Wizard
}",
    );
    assert_eq!(
        notes,
        [(Verdict::Miswritten, "no entity or actor called `Wizard`".to_owned())],
        "{notes:?}"
    );
}

/// A `given` instance is a cast member declared inline, and the same fault.
#[test]
fn a_given_instance_of_no_kind_the_spec_has_is_the_journeys_to_fix() {
    let notes = checked(
        "\
journey Phantom {
    given:
        ghost: Phantom { name: \"boo\" }
}",
    );
    assert!(
        notes
            .iter()
            .any(|(verdict, message)| *verdict == Verdict::Miswritten
                && message.contains("`Phantom`")),
        "{notes:?}"
    );
}

/// A refused `uses:` line — a name the used journey never binds.
#[test]
fn a_hand_over_of_a_name_never_bound_is_the_journeys_to_fix() {
    let notes = checked(
        "\
journey SomeoneJoins {
    cast:
        user: Member
}

journey Misnamed {
    uses: SomeoneJoins with member as ada
}",
    );
    assert!(
        notes.iter().any(|(verdict, message)| *verdict == Verdict::Miswritten
            && message.contains("binds no `member`")),
        "{notes:?}"
    );
}

/// A `uses:` naming no journey, and journeys standing on each other in a
/// circle: both the walk's to say, and both the journey file's.
#[test]
fn a_use_of_no_journey_and_a_circle_are_the_journeys_to_fix() {
    let nowhere = walked(
        "\
journey Lost {
    uses: Nowhere
}",
    );
    assert_eq!(nowhere.notes.len(), 1, "{:#?}", nowhere.notes);
    assert_eq!(nowhere.notes[0].verdict, Verdict::Miswritten);
    assert_eq!(nowhere.verdict(), Verdict::Miswritten);

    let circle = walked(
        "\
journey Egg {
    after: Hen
}

journey Hen {
    after: Egg
}",
    );
    assert!(
        circle.notes.iter().any(|note| note.verdict == Verdict::Miswritten
            && note.detail.as_deref().is_some_and(|why| why.contains("in a circle"))),
        "{:#?}",
        circle.notes
    );
}

/// A world line naming somebody only the journey casts: the order things are
/// laid out in is the file's, and no spec could change it.
#[test]
fn a_world_line_naming_the_journeys_own_cast_is_the_journeys_to_fix() {
    let notes = checked(
        "\
world {
    cast:
        copy: catalogue/Copy
    given:
        copy.status = ada
}

journey Early {
    cast:
        ada: Member
}",
    );
    assert!(
        notes.iter().any(|(verdict, message)| *verdict == Verdict::Miswritten
            && message.contains("laid out before")),
        "{notes:?}"
    );
}

// --- and what is still the spec's ----------------------------------------

/// The other side of every test above. A surface, a rule, a field or an entity
/// to be one of that the spec does not have yet is still the backlog — and an
/// act that catches a kind the spec does not have is a step *demanding* it,
/// which is the spec's to supply, unlike a cast that presumes it.
#[test]
fn what_a_step_demands_of_the_spec_is_still_unspecified() {
    let notes = checked(
        "\
journey Demands {
    cast:
        ada: Member
        copy: catalogue/Copy
    1. they renew
        ada does MemberRenews(ada) on MemberShelf
            creating renewal: Renewal
        then RenewLoan fires
        then ada.nickname = \"a\"
}",
    );
    assert!(verdicts_of(&notes, Verdict::Miswritten).is_empty(), "{notes:?}");
    let gaps = verdicts_of(&notes, Verdict::Unspecified);
    for expected in ["`MemberRenews`", "`RenewLoan`", "`nickname`", "`Renewal`"] {
        assert!(gaps.iter().any(|gap| gap.contains(expected)), "{expected}: {notes:?}");
    }
}

// --- where it sits --------------------------------------------------------

/// The journey's verdict is miswritten whatever else it says: every other line
/// is answered against a journey that is not the one its author meant, so a
/// refusal beside it is not yet a conclusion about the spec.
#[test]
fn a_miswritten_line_outranks_every_verdict_about_the_spec() {
    let walk = walked(
        "\
journey Busy {
    uses: Nowhere
    cast:
        ada: Member
        copy: catalogue/Copy
    1. they poke a surface the spec does not have
        ada does MemberBorrows(ada, copy) on Nowhere
}",
    );
    assert_eq!(walk.steps[0].verdict(), Verdict::Unspecified, "the step is still the spec's");
    assert_eq!(walk.verdict(), Verdict::Miswritten);
}

/// `--report` is the mode a journey is written in, and it excuses the backlog.
/// A journey written wrong is not backlog — it is a journey that cannot be
/// read yet, like one that will not parse — so it is not excused.
#[test]
fn report_mode_does_not_excuse_a_journey_written_wrong() {
    let lost = walked("journey Lost {\n    uses: Nowhere\n}");
    assert!(!passes(std::slice::from_ref(&lost), Strictness::Report));
    assert!(!passes(std::slice::from_ref(&lost), Strictness::Strict));

    let gap = walked(
        "\
journey Gap {
    cast:
        ada: Member
    1. they renew
        ada does MemberRenews(ada) on MemberShelf
}",
    );
    assert_eq!(gap.verdict(), Verdict::Unspecified);
    assert!(passes(std::slice::from_ref(&gap), Strictness::Report), "the backlog is excused");
    assert!(!passes(std::slice::from_ref(&gap), Strictness::Strict));
}

/// The text report names it in its own word, beside the note.
#[test]
fn the_report_says_miswritten() {
    let text = render(&[walked("journey Lost {\n    uses: Nowhere\n}")]);
    assert!(text.contains("miswritten  uses Nowhere"), "{text}");
    assert!(!text.contains("unspecified"), "{text}");
}

/// A journey standing on one written wrong does not begin somewhere "the spec
/// does not fully support": it begins somewhere a journey file has to be fixed.
#[test]
fn a_ground_written_wrong_is_not_blamed_on_the_spec() {
    let text = render(&[walked(
        "\
journey Lost {
    uses: Nowhere
}

journey OnTop {
    after: Lost
}",
    )]);
    assert!(!text.contains("the spec does not fully support"), "{text}");
    assert!(text.contains("journey file"), "{text}");
}

/// The order, every pair, both ways round: what a journey file gets wrong,
/// then what the spec forbids, then what it lacks, then what it hides, then
/// what this tool could not tell.
#[test]
fn every_pair_is_ranked_the_same_way_round_either_way_round() {
    let order = [
        Verdict::Miswritten,
        Verdict::Refused,
        Verdict::Unspecified,
        Verdict::Unexposed,
        Verdict::Undecided,
        Verdict::Remark,
        Verdict::Specified,
    ];
    for (at, worse) in order.iter().enumerate() {
        for better in &order[at + 1..] {
            for verdicts in [[*worse, *better], [*better, *worse]] {
                let walk = Walk {
                    notes: verdicts
                        .iter()
                        .map(|verdict| inspect_journey::Outcome {
                            line: 1,
                            verdict: *verdict,
                            about: "x".to_owned(),
                            detail: None,
                        })
                        .collect(),
                    ..walked("journey Empty {\n}")
                };
                assert_eq!(walk.verdict(), *worse, "{verdicts:?}");
            }
        }
    }
}

/// An unexposed step is a failure in strict mode, and an undecided one beside
/// it used to hide it: undecided outranked unexposed, and is not a failure, so
/// a journey with both passed the strict gate. The browser always ranked them
/// the other way.
#[test]
fn an_undecided_line_does_not_hide_an_unexposed_one_from_the_strict_gate() {
    let mut walk = walked("journey Empty {\n}");
    for verdict in [Verdict::Unexposed, Verdict::Undecided] {
        walk.notes.push(inspect_journey::Outcome {
            line: 1,
            verdict,
            about: "x".to_owned(),
            detail: None,
        });
    }
    assert!(!passes(&[walk], Strictness::Strict));
}

// --- standing on one written wrong ----------------------------------------

/// The journey written wrong, and two that stand on it: one directly, and one
/// through the first. Neither of those two has a line to fix.
const ON_A_MISTAKE: &str = "\
journey Broken {
    cast:
        ada: Member
        copy: catalogue/Copy
    1. somebody borrows
        bob does MemberBorrows(ada, copy) on MemberShelf
}

journey OnTop {
    after: Broken
}

journey HigherStill {
    uses: OnTop
}";

fn walked_named(source: &str, name: &str) -> Walk {
    let journeys = parse(source).expect("the journeys parse");
    let (graph, program, sources) = common::library(LENDING);
    let journey = journeys.iter().find(|journey| journey.name == name).expect("named");
    walk(journey, &journeys, &graph, &program, &sources)
}

/// A correct journey on a broken one does not hold — its steps were answered
/// in a world nobody meant — but it is not written wrong either, and calling
/// it so sends its author to fix a file that has nothing in it to fix. What
/// can be said of it is that it could not be decided: undecided, which is not
/// the journey file's fault and not excused away as a pass either.
#[test]
fn a_journey_on_one_written_wrong_is_undecided_not_miswritten() {
    let broken = walked_named(ON_A_MISTAKE, "Broken");
    assert_eq!(broken.verdict(), Verdict::Miswritten);

    let on_top = walked_named(ON_A_MISTAKE, "OnTop");
    assert_eq!(on_top.ground[0].verdict, Verdict::Miswritten, "the ground is what it is");
    assert_eq!(on_top.verdict(), Verdict::Undecided, "{:#?}", on_top.notes);
    assert!(!on_top.verdict().holds());
    assert!(passes(std::slice::from_ref(&on_top), Strictness::Report));

    // Two floors up, the journey in between is still not the one to fix.
    let higher = walked_named(ON_A_MISTAKE, "HigherStill");
    assert_eq!(higher.ground[0].journey, "OnTop");
    assert_eq!(higher.ground[0].verdict, Verdict::Undecided, "{:#?}", higher.ground);
    assert_eq!(higher.verdict(), Verdict::Undecided);
}

/// A `uses:` or `after:` naming no journey is said by `check` as well as by
/// the walk: `allium-journey check` asks the checker only, and it approved the
/// line the walk refused.
#[test]
fn the_checker_says_a_use_of_no_journey_is_the_journeys_to_fix() {
    let notes = checked("journey Lost {\n    uses: Nowhere\n}");
    assert_eq!(
        verdicts_of(&notes, Verdict::Miswritten),
        ["no journey called `Nowhere` was read"],
        "{notes:?}"
    );
    let after = checked("journey Lost {\n    after: Nowhere\n}");
    assert_eq!(verdicts_of(&after, Verdict::Miswritten).len(), 1, "{after:?}");
}

/// A circle, the same: each journey in it is told, on its own line, and one
/// that merely stands on a circle is not.
#[test]
fn the_checker_says_a_circle_on_every_journey_in_it() {
    let source = "\
journey Egg {
    after: Hen
}

journey Hen {
    uses: Egg
}

journey Watcher {
    after: Egg
}";
    let journeys = parse(source).expect("parses");
    let (graph, program, _) = common::library(LENDING);
    let circle = |name: &str| -> Vec<inspect_journey::Note> {
        let journey = journeys.iter().find(|journey| journey.name == name).expect("named");
        check(journey, &journeys, &graph, &program)
            .into_iter()
            .filter(|note| note.message.contains("in a circle"))
            .collect()
    };
    let egg = circle("Egg");
    assert_eq!(egg.len(), 1, "{egg:?}");
    assert_eq!(egg[0].verdict, Verdict::Miswritten);
    assert!(egg[0].message.ends_with("Egg → Hen → Egg"), "{egg:?}");
    assert!(egg[0].message.contains("continue from each other"), "{egg:?}");
    let hen = circle("Hen");
    assert!(hen[0].message.ends_with("Hen → Egg → Hen"), "{hen:?}");
    assert!(hen[0].message.contains("stand on each other"), "{hen:?}");
    assert!(circle("Watcher").is_empty(), "standing on a circle is not being in one");
}

/// Said once when walked: the checker and the walk both know of it, and a
/// note said twice is a reader counting two faults.
#[test]
fn a_use_of_no_journey_is_said_once_when_walked() {
    let walk = walked("journey Lost {\n    uses: Nowhere\n}");
    assert_eq!(walk.notes.len(), 1, "{:#?}", walk.notes);
    let walk = walked("journey Lost {\n    after: Nowhere\n}");
    assert_eq!(walk.notes.len(), 1, "{:#?}", walk.notes);
    assert_eq!(walk.notes[0].about, "after Nowhere");
}

/// A circle is said once on the walked journey's own line — by the checker —
/// and, when it is further down, carried up so the journey standing on it is
/// told why it could not be decided, without being told to fix itself.
#[test]
fn a_circle_is_said_once_here_and_carried_up_from_below() {
    let itself = walked("journey Ouroboros {\n    after: Ouroboros\n}");
    let circles: Vec<_> = itself
        .notes
        .iter()
        .filter(|note| note.detail.as_deref().is_some_and(|why| why.contains("in a circle")))
        .collect();
    assert_eq!(circles.len(), 1, "{:#?}", itself.notes);
    assert_eq!(itself.verdict(), Verdict::Miswritten);

    let source = "\
journey Egg {
    after: Hen
}

journey Hen {
    after: Egg
}

journey Watcher {
    after: Egg
}";
    let watcher = walked_named(source, "Watcher");
    assert!(
        watcher.carried.iter().any(|note| note.verdict == Verdict::Miswritten
            && note.detail.as_deref().is_some_and(|why| why.contains("in a circle"))),
        "{:#?}",
        watcher.carried
    );
    assert_eq!(watcher.own_notes().count(), 0, "{:#?}", watcher.notes);
    assert_eq!(watcher.verdict(), Verdict::Undecided);
}

/// What came up from below is taken out of a journey's own notes one for one,
/// by what it says: its own line stays, and only the carried one goes.
#[test]
fn own_notes_leave_out_exactly_what_was_carried() {
    let note = |line: usize, verdict: Verdict| inspect_journey::Outcome {
        line,
        verdict,
        about: format!("line {line}"),
        detail: None,
    };
    let walk = Walk {
        notes: vec![note(2, Verdict::Unspecified), note(9, Verdict::Miswritten)],
        carried: vec![note(9, Verdict::Miswritten)],
        ..walked("journey Empty {\n}")
    };
    let own: Vec<_> = walk.own_notes().cloned().collect();
    assert_eq!(own, [note(2, Verdict::Unspecified)]);
    // Its own line counts as it is; the carried one only as seen from on top.
    assert_eq!(walk.verdict(), Verdict::Unspecified);
}

/// A `then` or `sees` reading a path that starts at a name nobody in the
/// journey is: no spec could make it hold, so it is the journey's to fix, the
/// same as an actor nobody cast — not a limit of this tool, which is what
/// undecided would say.
#[test]
fn a_path_from_a_name_nobody_cast_is_the_journeys_to_fix() {
    let source = "\
journey Stranger {
    cast:
        ada: Member
    1. ada looks
        then bob.open_loan_count = 0
        ada sees bob.open_loan_count on MemberShelf
        then ada.open_loan_count = 0
}";
    let notes = checked(source);
    let wrong = verdicts_of(&notes, Verdict::Miswritten);
    assert_eq!(wrong.len(), 2, "{notes:?}");
    assert!(wrong.iter().all(|message| message.contains("`bob` is nobody")), "{notes:?}");

    let walk = walked(source);
    assert_eq!(walk.verdict(), Verdict::Miswritten, "{:#?}", walk.steps);
    assert!(!passes(std::slice::from_ref(&walk), Strictness::Report));

    // `config` is the one root nobody casts.
    let config =
        checked("journey Configured {\n    1. it is set\n        then config.loan_limit = 3\n}");
    assert!(verdicts_of(&config, Verdict::Miswritten).is_empty(), "{config:?}");
}
