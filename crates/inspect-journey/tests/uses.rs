//! `uses:` — another journey walked as setup, as often as it is needed, under
//! the names this journey gives what it hands over.
//!
//! One test per rule in the plan, each written so that it would pass if the
//! rule were broken the obvious way: two `user`s landing on one name, a name
//! read that nothing handed over, a person handed in made twice.
//!
//! Against the recorded `allium` output and the real simulator, so what passes
//! here is a journey the specification actually supports.

#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::LENDING;
use inspect_journey::{Origin, Verdict, Walk, parse, render, walk};

/// The journeys every test here builds on.
const SETUP: &str = "\
journey SomeoneJoins {
    cast:
        user: Member
    given:
        user.name = \"someone\"
    1. they are on the books
        then user.open_loan_count = 0
}

journey ACopyIsShelved {
    cast:
        copy: catalogue/Copy
    given:
        copy.status = available
}

journey SomeoneBorrowsACopy {
    cast:
        user: Member
        copy: catalogue/Copy
    given:
        copy.status = available
    1. they borrow it
        user does MemberBorrows(user, copy) on MemberShelf
            creating loan: Loan
        then loan.status = open
}

journey AFortnight {
    1. two weeks go by
        after 14.days
}

journey AWeek {
    1. a week goes by
        after 7.days
}
";

/// Walk the journey called `name`, with [`SETUP`] read beside `source`.
fn walked(source: &str, name: &str) -> Walk {
    let journeys = parse(&format!("{SETUP}\n{source}")).expect("the journeys parse");
    let journey = journeys.iter().find(|journey| journey.name == name).expect("named");
    let (graph, program, sources) = common::library(LENDING);
    walk(journey, &journeys, &graph, &program, &sources)
}

/// The line the `n`th line of a source handed to [`walked`] lands on.
fn at(n: usize) -> usize {
    SETUP.lines().count() + 1 + n
}

/// Every line of every step, and every note, with what it said.
fn said(walk: &Walk) -> Vec<(Verdict, String, Option<String>)> {
    walk.steps
        .iter()
        .flat_map(|step| step.outcomes.iter())
        .chain(walk.notes.iter())
        .map(|outcome| (outcome.verdict, outcome.about.clone(), outcome.detail.clone()))
        .collect()
}

fn held(walk: &Walk) {
    assert_eq!(walk.verdict(), Verdict::Specified, "{:#?}", said(walk));
}

/// The instance a name was bound to, as the cast list reports it.
fn entity(walk: &Walk, name: &str) -> String {
    let members: Vec<_> = walk.cast.iter().filter(|member| member.name == name).collect();
    assert_eq!(members.len(), 1, "`{name}` listed once: {:#?}", walk.cast);
    members[0].entity.clone().expect("bound to something")
}

/// How many instances of `entity` the world holds once the journey is walked.
fn instances(walk: &Walk, entity: &str) -> usize {
    let last = walk.steps.last().expect("a step");
    last.world.entities.values().filter(|instance| instance.entity == entity).count()
}

// --- rules 1 and 2: order, and names private unless taken ---------------

/// The case `after:` cannot say: two people who each signed up. Each use makes
/// its own `user`, and each hands it over under its own name.
#[test]
fn one_journey_used_twice_makes_two_people_under_two_names() {
    let walk = walked(
        "\
journey AdaLendsToBea {
    uses: SomeoneJoins with user as ada
    uses: SomeoneJoins with user as bea
    uses: ACopyIsShelved with copy as book
    1. ada borrows the book
        ada does MemberBorrows(ada, book) on MemberShelf
            creating loan: Loan
        then loan.member = ada
        then book.status = on_loan
}",
        "AdaLendsToBea",
    );
    held(&walk);
    assert_ne!(entity(&walk, "ada"), entity(&walk, "bea"), "two people, not one");
    assert_eq!(instances(&walk, "Member"), 2);
    let used: Vec<_> =
        walk.cast.iter().filter(|member| member.origin == Origin::Used).map(|m| &m.name).collect();
    assert_eq!(used, ["ada", "bea", "book"]);
    // The names the uses kept to themselves are not this journey's.
    assert!(walk.cast.iter().all(|member| member.name != "user"), "{:#?}", walk.cast);

    let ground: Vec<_> = walk
        .ground
        .iter()
        .map(|ground| (ground.journey.as_str(), ground.line, ground.kept, ground.as_said()))
        .collect();
    assert_eq!(
        ground,
        [
            ("SomeoneJoins", at(2), false, "SomeoneJoins (as ada)".to_owned()),
            ("SomeoneJoins", at(3), false, "SomeoneJoins (as bea)".to_owned()),
            ("ACopyIsShelved", at(4), false, "ACopyIsShelved (as book)".to_owned()),
        ]
    );
    assert!(walk.ground.iter().all(|ground| ground.verdict == Verdict::Specified));
}

/// Every line refers to the person it names: `loan.member = bea` is false of
/// a loan ada took out, which it would not be if the two were one.
#[test]
fn each_name_resolves_to_the_person_its_use_made() {
    let walk = walked(
        "\
journey NotBeasLoan {
    uses: SomeoneJoins with user as ada
    uses: SomeoneJoins with user as bea
    uses: ACopyIsShelved with copy as book
    1. ada borrows the book
        ada does MemberBorrows(ada, book) on MemberShelf
            creating loan: Loan
        then loan.member = bea
}",
        "NotBeasLoan",
    );
    assert_eq!(walk.steps[0].outcomes[1].verdict, Verdict::Refused, "{:#?}", said(&walk));
}

/// A use with no `with` adds to the world and lends this journey no names:
/// `user` is somebody, and nobody this journey can name.
#[test]
fn a_name_a_use_did_not_hand_over_is_nobody_here() {
    let walk = walked(
        "\
journey WhoIsUser {
    uses: SomeoneJoins
    1. they are still on the books
        then user.open_loan_count = 0
}",
        "WhoIsUser",
    );
    assert_ne!(walk.verdict(), Verdict::Specified, "{:#?}", said(&walk));
    assert_eq!(instances(&walk, "Member"), 1, "the use still made them");
    // Said as what it is — a name the use kept — rather than as nobody, which
    // would send the reader off to cast a second one. And as the journey's to
    // fix: no spec makes a line about nobody here hold.
    let kept = format!(
        "`user` is a name `SomeoneJoins` keeps to itself, on line {}: hand it over with \
         `uses: SomeoneJoins with user as user`",
        at(2)
    );
    let line = &walk.steps[0].outcomes[0];
    assert_eq!(line.verdict, Verdict::Miswritten, "{line:#?}");
    assert_eq!(line.detail.as_deref(), Some(kept.as_str()), "{line:#?}");
    let act = walked(
        "\
journey WhoActs {
    uses: SomeoneJoins
    1. they return nothing
        user does MemberReturns(user) on MemberShelf
}",
        "WhoActs",
    );
    let refused = &act.steps[0].outcomes[0];
    assert_eq!(refused.verdict, Verdict::Miswritten, "{refused:#?}");
    assert!(
        refused.detail.as_deref().is_some_and(|why| why.contains("keeps to itself")),
        "{refused:#?}"
    );
}

/// `after:` runs first wherever it is written, and keeps every name.
#[test]
fn after_and_uses_together_walk_after_first() {
    let walk = walked(
        "\
journey BothKeys {
    uses: SomeoneJoins with user as bea
    after: SomeoneJoins
    1. two people
        then user.open_loan_count = 0
        then bea.open_loan_count = 0
}",
        "BothKeys",
    );
    held(&walk);
    assert_ne!(entity(&walk, "user"), entity(&walk, "bea"));
    let order: Vec<_> = walk.ground.iter().map(|ground| ground.kept).collect();
    assert_eq!(order, [true, false]);
}

// --- rule 3: a name taken twice ------------------------------------------

/// A use hands over `ada` and the journey casts its own `ada` as well: two
/// people under one name, and whichever was laid out last would win.
#[test]
fn a_name_a_use_hands_over_cannot_be_cast_again() {
    let walk = walked(
        "\
journey TwoAdas {
    uses: SomeoneJoins with user as ada
    cast:
        ada: Member
    1. who is ada
        then ada.open_loan_count = 0
}",
        "TwoAdas",
    );
    let note = walk.notes.iter().find(|note| note.line == at(4)).expect("the cast line");
    assert_eq!(note.verdict, Verdict::Miswritten);
    let used = format!("used on line {}", at(2));
    assert!(note.detail.as_deref().is_some_and(|why| why.contains(&used)), "{note:#?}");
}

// --- rule 4: handing in somebody who already exists ----------------------

/// Ada joins, then borrows twice. Each borrowing's `user` *is* Ada: handed in,
/// not made again, so both loans are theirs and there is one member.
#[test]
fn a_person_handed_in_is_the_same_person() {
    let walk = walked(
        "\
journey AdaBorrowsTwice {
    uses: SomeoneJoins with user as ada
    uses: SomeoneBorrowsACopy with user as ada, loan as first
    uses: SomeoneBorrowsACopy with user as ada, loan as second
    1. both are theirs
        then first.member = ada
        then second.member = ada
        then ada.open_loan_count = 2
}",
        "AdaBorrowsTwice",
    );
    held(&walk);
    assert_eq!(instances(&walk, "Member"), 1, "one Ada");
    assert_eq!(instances(&walk, "Loan"), 2);
    assert_ne!(entity(&walk, "first"), entity(&walk, "second"));
    // Listed once, where they were first handed over.
    entity(&walk, "ada");
}

/// Only a cast member can be handed in. A name the used journey makes in a
/// step is made there whatever is handed in, so the line is refused rather
/// than letting `first` quietly mean the second loan.
#[test]
fn a_name_the_use_makes_itself_cannot_be_handed_in() {
    let walk = walked(
        "\
journey OneNameTwoLoans {
    uses: SomeoneBorrowsACopy with loan as first
    uses: SomeoneBorrowsACopy with loan as first
    1. whose
        then first.status = open
}",
        "OneNameTwoLoans",
    );
    let note = walk.notes.iter().find(|note| note.line == at(3)).expect("the second use");
    assert_eq!(note.verdict, Verdict::Miswritten);
    let why = note.detail.clone().unwrap_or_default();
    assert!(why.contains(&format!("already named, on line {}", at(2))), "{why}");
    assert!(why.contains("`loan` of `SomeoneBorrowsACopy` is not in its own `cast`"), "{why}");
}

/// `with nobody as x`: the used journey binds no such name, and the line says
/// which names it does bind.
#[test]
fn handing_over_a_name_the_use_does_not_bind_is_refused() {
    let walk = walked(
        "\
journey Misnamed {
    uses: SomeoneJoins with member as ada
}",
        "Misnamed",
    );
    let note = walk.notes.iter().find(|note| note.line == at(2)).expect("the use line");
    let why = note.detail.clone().unwrap_or_default();
    assert!(why.contains("`SomeoneJoins` binds no `member`"), "{why}");
    assert!(why.contains("`user`"), "{why}");
    assert_eq!(walk.ground[0].handed, [], "nothing handed over");
    // Named as written, as the report names a use, rather than `line 2`: the
    // note is what a diagnostic quotes, and a number says nothing about which
    // line of the journey it was.
    assert_eq!(note.about, "uses SomeoneJoins with member as ada");
}

/// A note on a `uses:` line that hands nothing over names the use alone, as
/// the report does — never a bare `line 3`, and never a `with` that was not
/// written.
#[test]
fn a_note_on_a_bare_use_names_the_journey_it_uses() {
    let journeys = parse("journey Bare {\n    uses: SomeoneJoins\n}\n").expect("parses");
    let notes = inspect_journey::notes_outside_steps(
        &journeys[0],
        &[inspect_journey::Note {
            line: 2,
            verdict: Verdict::Unspecified,
            message: "refused".to_owned(),
        }],
    );
    assert_eq!(notes[0].about, "uses SomeoneJoins");
}

// --- rule 5: the file's world is laid out once ----------------------------

/// The world's people belong to the file, not to whichever use laid it out:
/// the journey using one sees the same `librarian`, and there is one of them.
#[test]
fn a_file_world_laid_out_inside_a_use_is_still_this_journeys() {
    let source = "\
world {
    cast:
        librarian: Member
    given:
        librarian.name = \"Lin\"
}

journey SomeoneOpensUp {
    1. they are there
        then librarian.name = \"Lin\"
}

journey AfterOpening {
    uses: SomeoneOpensUp
    1. still them
        then librarian.name = \"Lin\"
}
";
    let journeys = parse(source).expect("parses");
    let (graph, program, sources) = common::library(LENDING);
    let walk = walk(&journeys[1], &journeys, &graph, &program, &sources);
    held(&walk);
    assert_eq!(instances(&walk, "Member"), 1, "laid out once");
}

// --- rule 6: the clock adds up --------------------------------------------

/// A fortnight and then a week: the clock this journey starts on has moved
/// three weeks, because each use walks in the world the one before it left.
#[test]
fn the_clock_carries_from_one_use_to_the_next() {
    const DAY: i64 = 24 * 60 * 60 * 1000;
    let now = |source: &str, name: &str| walked(source, name).steps[0].world.now;
    let both = "\
journey ThreeWeeksLater {
    uses: AFortnight
    uses: AWeek
    1. look
        then 1 = 1
}";
    assert_eq!(now(both, "ThreeWeeksLater"), 21 * DAY);
    let one = "\
journey TwoWeeksLater {
    uses: AFortnight
    1. look
        then 1 = 1
}";
    assert_eq!(now(one, "TwoWeeksLater"), 14 * DAY);
}

// --- rule 7: configuration carried, and an override said -----------------

/// Two uses set one parameter differently. The later wins, as it does in the
/// world, and the ledger says what it overrode.
#[test]
fn a_later_use_setting_a_parameter_again_is_listed_as_an_override() {
    let walk = walked(
        "\
journey TightLimit {
    given:
        config.loan_limit = 1
}

journey LooseLimit {
    given:
        config.loan_limit = 3
}

journey BothLimits {
    uses: TightLimit
    uses: LooseLimit
    uses: SomeoneJoins with user as ada
    1. the looser one holds
        then ada.is_at_limit = false
}",
        "BothLimits",
    );
    held(&walk);
    let told: Vec<_> = walk
        .stipulated
        .iter()
        .map(|told| (told.said.as_str(), told.through.as_deref(), told.over.as_deref()))
        .collect();
    assert_eq!(
        told,
        [
            ("config.loan_limit = 1", Some("TightLimit"), None),
            ("config.loan_limit = 3", Some("LooseLimit"), Some("TightLimit")),
        ]
    );
    let report = render(std::slice::from_ref(&walk));
    assert!(report.contains("over TightLimit"), "{report}");
}

// --- rule 8: every use is ground ------------------------------------------

/// A use whose step does not hold caps this journey however its own steps
/// come out, and the report names the use.
#[test]
fn a_use_that_does_not_hold_caps_the_journey_and_is_named() {
    let walk = walked(
        "\
journey ItNeverOpened {
    cast:
        copy: catalogue/Copy
    given:
        copy.status = available
    1. they see it on the shelf
        then copy.status = on_loan
}

journey StandsOnIt {
    uses: ItNeverOpened with copy as book
    uses: SomeoneJoins with user as ada
    1. ada is fine
        then ada.open_loan_count = 0
}",
        "StandsOnIt",
    );
    assert_eq!(walk.steps[0].verdict(), Verdict::Specified);
    assert_eq!(walk.ground[0].verdict, Verdict::Refused);
    assert_eq!(walk.verdict(), Verdict::Refused);
    let report = render(std::slice::from_ref(&walk));
    assert!(
        report.contains(
            "uses   ItNeverOpened with copy as book  —  0 of 1 steps held, so this begins \
             somewhere the spec does not fully support"
        ),
        "{report}"
    );
    assert!(
        report.contains("uses   SomeoneJoins with user as ada  —  1 of 1 steps held\n"),
        "{report}"
    );
}

/// A use's own ground is in its verdict: standing on a journey that stood on
/// something broken is standing on something broken.
#[test]
fn a_break_two_uses_down_still_caps_the_journey() {
    let walk = walked(
        "\
journey Broken {
    1. never
        then 1 = 2
}

journey Middle {
    uses: Broken
}

journey Top {
    uses: Middle
}",
        "Top",
    );
    assert_eq!(walk.ground.len(), 1, "only what it names: {:#?}", walk.ground);
    assert_ne!(walk.ground[0].verdict, Verdict::Specified, "{:#?}", walk.ground);
    assert_ne!(walk.verdict(), Verdict::Specified);
}

// --- rule 9: stipulations travel with their source ------------------------

#[test]
fn what_a_use_was_told_is_listed_through_it_and_its_names() {
    let walk = walked(
        "\
journey ALimitOfOne {
    cast:
        user: Member
    given:
        config.loan_limit = 1
}

journey Told {
    uses: ALimitOfOne with user as ada
}",
        "Told",
    );
    let through: Vec<_> = walk.stipulated.iter().map(|told| told.through.as_deref()).collect();
    assert_eq!(through, [Some("ALimitOfOne (as ada)")]);
}

// --- rule 10: circles across both keys ------------------------------------

#[test]
fn journeys_using_each_other_are_a_circle_and_are_still_walked() {
    let source = "\
journey Hen {
    uses: Egg
    1. a hen
        then 1 = 1
}

journey Egg {
    after: Hen
    1. an egg
        then 1 = 1
}
";
    let journeys = parse(source).expect("parses");
    let (graph, program, sources) = common::library(LENDING);
    for journey in &journeys {
        let walk = walk(journey, &journeys, &graph, &program, &sources);
        assert_eq!(walk.steps.len(), 1, "{} is still walked", journey.name);
        let circle = walk
            .notes
            .iter()
            .find(|note| note.detail.as_deref().is_some_and(|why| why.contains("in a circle")))
            .unwrap_or_else(|| panic!("{} reports the circle: {:#?}", journey.name, walk.notes));
        assert_eq!(circle.verdict, Verdict::Miswritten);
        assert_ne!(walk.verdict(), Verdict::Specified);
    }
}

#[test]
fn using_a_journey_nobody_wrote_is_said_on_its_line() {
    let walk = walked(
        "\
journey Orphan {
    uses: NobodyWroteThis with user as ada
}",
        "Orphan",
    );
    let note = walk.notes.iter().find(|note| note.line == at(2)).expect("on the use line");
    // Quoted as written, as every note on a `uses:` line is.
    assert_eq!(note.about, "uses NobodyWroteThis with user as ada");
    assert_eq!(note.detail.as_deref(), Some("no journey called `NobodyWroteThis` was read"));
    assert_eq!(walk.notes.len(), 1, "said once: {:#?}", walk.notes);
    assert!(walk.ground.is_empty());
}

// --- rule 11: a use's steps are run, not reported -------------------------

#[test]
fn a_uses_steps_are_not_this_journeys() {
    let walk = walked(
        "\
journey OnlyMine {
    uses: SomeoneJoins with user as ada
    1. mine
        then ada.open_loan_count = 0
}",
        "OnlyMine",
    );
    assert_eq!(walk.steps.len(), 1);
    assert_eq!(walk.steps[0].title, "mine");
    assert_eq!((walk.ground[0].held, walk.ground[0].of), (1, 1));
}

// --- the fixture ----------------------------------------------------------

/// The fixture the documentation describes: every journey in it holds, two
/// joined people are two members, and a person handed in twice is one.
#[test]
fn the_fixture_walks_as_the_reference_says() {
    let journeys = parse(include_str!("fixtures/uses.journey")).expect("parses");
    let (graph, program, sources) = common::library(LENDING);
    let walks: Vec<Walk> = journeys
        .iter()
        .map(|journey| walk(journey, &journeys, &graph, &program, &sources))
        .collect();
    for walk in &walks {
        held(walk);
    }
    let lends = walks.iter().find(|walk| walk.name == "InesLendsOmarABook").expect("there");
    assert_eq!(instances(lends, "Member"), 2);
    let twice = walks.iter().find(|walk| walk.name == "InesBorrowsTwice").expect("there");
    assert_eq!((instances(twice, "Member"), instances(twice, "Loan")), (1, 2));
    let report = render(&walks);
    assert!(
        report.contains(
            "Ines Lends Omar A Book  —  1 of 1 steps hold\n    uses   SomeoneJoins with user as ines  \
             —  1 of 1 steps held\n          given  user.name = \"someone\"\n"
        ),
        "{report}"
    );
}

// --- found in review ------------------------------------------------------

/// A use whose own `uses:` line was refused did not hold, even with no steps:
/// walked alone it says so, and standing under another its verdict is the
/// only place that can be said.
#[test]
fn a_use_refused_outside_its_steps_caps_the_journey_standing_on_it() {
    let walk = walked(
        "\
journey Middle {
    uses: SomeoneJoins with nobody as ghost
}

journey Top {
    uses: Middle
}",
        "Top",
    );
    assert_eq!(walk.ground[0].verdict, Verdict::Miswritten, "{:#?}", walk.ground);
    assert_ne!(walk.verdict(), Verdict::Specified);
}

/// A name the used journey's file world binds is one it can hand over: the
/// walk binds it there, and the checker has to agree.
#[test]
fn a_name_from_the_used_journeys_file_world_can_be_handed_over() {
    let source = "\
world {
    cast:
        librarian: Member
}

journey OpensUp {
    1. they are there
        then librarian.open_loan_count = 0
}

journey Elsewhere {
    world: none
    uses: OpensUp with librarian as helper
    1. the same person, by another name
        then helper.open_loan_count = 0
}
";
    let journeys = parse(source).expect("parses");
    let (graph, program, sources) = common::library(LENDING);
    let walk = walk(&journeys[1], &journeys, &graph, &program, &sources);
    held(&walk);
    assert_eq!(walk.ground[0].handed.len(), 1);
}

/// The file's world names `ada`, and a use hands over `ada` too: two people
/// under one name, and which one a line meant would depend on which file the
/// used journey sat in.
#[test]
fn a_name_a_use_hands_over_cannot_be_one_the_file_world_names() {
    let source = "\
world {
    cast:
        ada: Member
}

journey SomeoneJoins {
    world: none
    cast:
        user: Member
}

journey Clash {
    uses: SomeoneJoins with user as ada
}
";
    let journeys = parse(source).expect("parses");
    let (graph, program, sources) = common::library(LENDING);
    let walk = walk(&journeys[1], &journeys, &graph, &program, &sources);
    let note = walk.notes.iter().find(|note| note.line == 3).expect("the world's line");
    assert!(note.detail.as_deref().is_some_and(|why| why.contains("used on line 13")), "{note:#?}");
}

/// Handing a copy in as a member is not handing in somebody who already
/// exists: it is a second kind of thing under the first's name.
#[test]
fn only_somebody_of_the_cast_members_type_can_be_handed_in() {
    let walk = walked(
        "\
journey AMemberMadeOfACopy {
    uses: ACopyIsShelved with copy as thing
    uses: SomeoneJoins with user as thing
    1. look
        then 1 = 1
}",
        "AMemberMadeOfACopy",
    );
    let note = walk.notes.iter().find(|note| note.line == at(3)).expect("the second use");
    let why = note.detail.clone().unwrap_or_default();
    assert!(why.contains("`thing` is a `catalogue/Copy`"), "{why}");
    assert!(why.contains("`user` of `SomeoneJoins` is a `Member`"), "{why}");
    // And the walk does not write a member's fields onto a copy.
    assert_eq!(instances(&walk, "Member"), 1, "a member of their own");
}

/// A journey used twice says what it says twice: once in the report, or the
/// panel cannot key the list — and once is all a reader needs.
#[test]
fn a_journey_used_twice_is_reported_once() {
    let walk = walked(
        "\
journey Limits {
    after: NobodyWroteThis
    given:
        config.loan_limit = 3
}

journey Twice {
    uses: Limits
    uses: Limits
    1. look
        then 1 = 1
}",
        "Twice",
    );
    let told: Vec<_> = walk.stipulated.iter().map(|told| told.said.as_str()).collect();
    assert_eq!(told, ["config.loan_limit = 3"]);
    let missing: Vec<_> =
        walk.notes.iter().filter(|note| note.about == "after NobodyWroteThis").collect();
    assert_eq!(missing.len(), 1, "{:#?}", walk.notes);
    // And the row of each use says it did not hold, not only the journey.
    assert!(walk.ground.iter().all(|ground| ground.verdict == Verdict::Miswritten));
}

/// A use whose file has a world, walked from a journey whose file has none:
/// that world's lines are the use's, and this journey's ledger is empty.
#[test]
fn a_uses_file_world_is_not_listed_as_this_journeys() {
    let world = "\
world {
    cast:
        librarian: Member
}

journey OpensUp {
    1. they are there
        then librarian.open_loan_count = 0
}
";
    let mut journeys = parse(world).expect("parses");
    journeys.extend(
        parse("journey Elsewhere {\n    uses: OpensUp\n    1. x\n        then 1 = 1\n}\n")
            .expect("parses"),
    );
    let (graph, program, sources) = common::library(LENDING);
    let walk = walk(&journeys[1], &journeys, &graph, &program, &sources);
    assert!(walk.inherited.is_empty(), "{:#?}", walk.inherited);
}

/// Told inside a use of a use: listed through the use this journey wrote, and
/// the one it walked — never through a name this journey never wrote alone.
#[test]
fn a_stipulation_two_uses_down_says_the_way_it_came() {
    let walk = walked(
        "\
journey Inner {
    cast:
        user: Member
    given:
        config.loan_limit = 3
}

journey Wrap {
    uses: Inner with user as u
}

journey Outer {
    uses: Wrap
}",
        "Outer",
    );
    let through: Vec<_> = walk.stipulated.iter().map(|told| told.through.as_deref()).collect();
    assert_eq!(through, [Some("Wrap → Inner (as u)")]);
}

/// `stipulate` in a use's step is as much an override as a `given` line.
#[test]
fn a_parameter_stipulated_in_a_step_is_listed_over_what_it_replaced() {
    let walk = walked(
        "\
journey TightLimit {
    given:
        config.loan_limit = 1
}

journey LoosensInAStep {
    1. loosen
        stipulate config.loan_limit = 3
}

journey Both {
    uses: TightLimit
    uses: LoosensInAStep
}",
        "Both",
    );
    let over: Vec<_> = walk.stipulated.iter().map(|told| told.over.as_deref()).collect();
    assert_eq!(over, [None, Some("TightLimit")]);
}

/// A name a use handed over, read under its old name, is nobody here — and the
/// reader is told the name it goes by instead, not that it was kept, which
/// would send them to hand over what already was.
#[test]
fn a_name_handed_over_under_another_is_pointed_at_its_new_name() {
    let walk = walked(
        "\
journey OldName {
    uses: SomeoneJoins with user as ines
    1. under the old name
        then user.open_loan_count = 0
}",
        "OldName",
    );
    let line = &walk.steps[0].outcomes[0];
    let why = line.detail.clone().unwrap_or_default();
    assert!(!why.contains("keeps to itself"), "{why}");
    let pointed = format!(
        "`user` is what `SomeoneJoins` calls it; line {} hands it over as `ines`, so read `ines` here",
        at(2)
    );
    assert!(why.contains(&pointed), "{why}");
}

/// A name a refused hand-over was meant to bind is nobody, and says which line
/// was refused — one typo, one cause to chase, rather than a second problem.
#[test]
fn a_name_a_refused_hand_over_was_to_bind_points_at_the_refusal() {
    let walk = walked(
        "\
journey WrongName {
    uses: SomeoneJoins with member as ines
    1. they are on the books
        then ines.open_loan_count = 0
}",
        "WrongName",
    );
    let why = walk.steps[0].outcomes[0].detail.clone().unwrap_or_default();
    let pointed = format!(
        "`ines` was to be handed over on line {}, which was refused: `SomeoneJoins` binds no `member`",
        at(2)
    );
    assert!(why.contains(&pointed), "{why}");
}

/// A refused hand-over stays on the row of the use it was written on: the line
/// as written, and why it was refused. Left off, the row reads as a use that
/// handed over nothing and held — calmer than the line that was refused.
#[test]
fn a_refused_hand_over_is_listed_on_its_use() {
    let walk = walked(
        "\
journey WrongName {
    uses: SomeoneJoins with member as ines
    uses: ACopyIsShelved with copy as book
}",
        "WrongName",
    );
    let refused = &walk.ground[0];
    let asked: Vec<_> = refused.asked.iter().map(|it| (it.from.as_str(), it.to.as_str())).collect();
    assert_eq!(asked, [("member", "ines")]);
    assert!(refused.handed.is_empty(), "{refused:#?}");
    assert_eq!(refused.refused.len(), 1, "{refused:#?}");
    assert!(refused.refused[0].contains("binds no `member`"), "{refused:#?}");
    let fine = &walk.ground[1];
    let asked: Vec<_> = fine.asked.iter().map(|it| (it.from.as_str(), it.to.as_str())).collect();
    assert_eq!(asked, [("copy", "book")]);
    assert!(fine.refused.is_empty(), "{fine:#?}");
}

/// `after:` asks for nothing by name, so it has nothing to be refused.
#[test]
fn after_asks_for_no_names() {
    let walk = walked(
        "\
journey Next {
    after: SomeoneJoins
}",
        "Next",
    );
    assert!(walk.ground[0].asked.is_empty());
    assert!(walk.ground[0].refused.is_empty());
}

/// A `given` instance of the same name as one a use handed over is two
/// people under one name, as a cast member would be.
#[test]
fn a_name_a_use_hands_over_cannot_be_given_again() {
    let walk = walked(
        "\
journey GivenAgain {
    uses: SomeoneJoins with user as ada
    given:
        ada: Member { name: \"other\" }
}",
        "GivenAgain",
    );
    let note = walk.notes.iter().find(|note| note.line == at(4)).expect("the given line");
    let used = format!("used on line {}", at(2));
    assert!(note.detail.as_deref().is_some_and(|why| why.contains(&used)), "{note:#?}");
}

/// The JSON carries each `uses:` line with what it handed over, and says
/// nothing of uses for a journey that has only `after:`.
#[test]
fn the_json_report_lists_uses_only_where_there_are_some() {
    let lends = walked(
        "\
journey Lends {
    after: SomeoneJoins
    uses: SomeoneJoins with user as bea
}",
        "Lends",
    );
    let only_after = walked("journey OnlyAfter {\n    after: SomeoneJoins\n}", "OnlyAfter");
    let json = inspect_journey::as_json(&[lends, only_after]);
    assert_eq!(json[0]["uses"].as_array().map(Vec::len), Some(1), "{json:#}");
    assert_eq!(json[0]["uses"][0]["handed"][0]["to"], "bea");
    assert_eq!(json[0]["after"]["journey"], "SomeoneJoins");
    assert!(json[1].get("uses").is_none(), "{json:#}");
}

/// A call answered by one use and answered again by a later one: the later
/// answer is the one asked, and the ledger says whom it overrode.
#[test]
fn a_call_answered_again_by_a_later_use_is_listed_over_the_first() {
    let source = "\
journey Allows {
    cast:
        repo: Repo
    given:
        can(repo, code) = true
}

journey Forbids {
    cast:
        repo: Repo
    given:
        can(repo, code) = false
}

journey Both {
    uses: Allows with repo as r
    uses: Forbids with repo as r
    1. the later answer is the one asked
        r cannot do Grant(r) on Settings
}
";
    let journeys = parse(source).expect("parses");
    let (graph, program, sources) = common::library(common::GRANTS);
    let walk = walk(&journeys[2], &journeys, &graph, &program, &sources);
    held(&walk);
    let told: Vec<_> = walk
        .stipulated
        .iter()
        .map(|told| (told.said.as_str(), told.through.as_deref(), told.over.as_deref()))
        .collect();
    assert_eq!(
        told,
        [
            ("can(repo, code) = true", Some("Allows (as r)"), None),
            ("can(repo, code) = false", Some("Forbids (as r)"), Some("Allows (as r)")),
        ]
    );
}

/// An instance the file's world *describes* in `given`, rather than casts, is
/// as much the file's as a cast member: laid out inside a use, it is still
/// this journey's to name.
#[test]
fn a_file_worlds_given_instance_laid_out_inside_a_use_is_still_named() {
    let source = "\
world {
    given:
        desk: Member { name: \"Desk\" }
}

journey SomeoneOpensUp {
    1. it is there
        then desk.name = \"Desk\"
}

journey AfterOpening {
    uses: SomeoneOpensUp
    1. still there
        then desk.name = \"Desk\"
}
";
    let journeys = parse(source).expect("parses");
    let (graph, program, sources) = common::library(LENDING);
    let walk = walk(&journeys[1], &journeys, &graph, &program, &sources);
    held(&walk);
    assert_eq!(instances(&walk, "Member"), 1, "laid out once");
}

/// What a used journey says outside its steps is its own lines, which may be
/// in another file: it is carried up for the verdict, and said to be carried,
/// so a document of this journey's file does not point at a line of another.
#[test]
fn what_a_used_journey_says_is_marked_as_carried() {
    let walk = walked(
        "\
journey Setup {
    uses: Missing
}

journey Consumer {
    uses: Setup
    1. look
        then 1 = 1
}",
        "Consumer",
    );
    let missing: Vec<_> = walk.notes.iter().filter(|note| note.about == "uses Missing").collect();
    assert_eq!(missing.len(), 1, "still counted: {:#?}", walk.notes);
    assert_eq!(walk.carried, [missing[0].clone()], "and said to be Setup's");
}

/// The journey's own notes are not carried, even beside a use that is.
#[test]
fn a_journeys_own_notes_are_not_carried() {
    let walk = walked(
        "\
journey Mid {
    after: Nope
}

journey Outer {
    after: Mid
    uses: AlsoNowhere
}",
        "Outer",
    );
    let carried: Vec<&str> = walk.carried.iter().map(|note| note.about.as_str()).collect();
    assert_eq!(carried, ["after Nope"], "{:#?}", walk.notes);
    assert!(walk.notes.iter().any(|note| note.about == "uses AlsoNowhere"), "{:#?}", walk.notes);
}

/// `after:` naming no journey is said on the `after:` line, as a `uses:` line
/// naming none is said on its own.
#[test]
fn an_after_naming_no_journey_is_said_on_its_line() {
    let walk = walked(
        "\
journey Lost {
    after: NobodyWroteThis
    1. look
        then 1 = 1
}",
        "Lost",
    );
    let note = walk
        .notes
        .iter()
        .find(|note| note.about == "after NobodyWroteThis")
        .expect("the after line is reported");
    assert_eq!(note.line, at(2), "{note:#?}");
}

// --- what a use started from (issue #65) -------------------------------------

/// What one ground's `given` set, as the report lists it under that ground:
/// each line as written, and the journey below it that wrote it, if any.
fn started(walk: &Walk, at: usize) -> Vec<(String, Option<String>)> {
    walk.ground[at].given.iter().map(|line| (line.said.clone(), line.through.clone())).collect()
}

/// A use that only holds because of where its `given` put it looks just like
/// one the spec supports, unless what it was given travels with it.
#[test]
fn a_use_lists_the_given_lines_it_started_from() {
    let walk = walked(
        "\
journey Lends {
    uses: SomeoneJoins with user as ines
    uses: ACopyIsShelved with copy as book
}",
        "Lends",
    );
    assert_eq!(started(&walk, 0), [("user.name = \"someone\"".to_owned(), None)]);
    assert_eq!(started(&walk, 1), [("copy.status = available".to_owned(), None)]);
}

/// `after:` is a use that keeps every name, and starts from its `given` as
/// much as a `uses:` line does.
#[test]
fn after_lists_the_given_lines_it_started_from() {
    let walk = walked("journey Then {\n    after: SomeoneJoins\n}", "Then");
    assert_eq!(started(&walk, 0), [("user.name = \"someone\"".to_owned(), None)]);
}

/// A line that sets a parameter, or answers a call, is already listed with
/// what the journey was told; a field and an instance are not, and are the
/// ones listed here. Once each.
#[test]
fn only_what_the_told_list_does_not_already_say_is_listed() {
    let walk = walked(
        "\
journey Shelved {
    cast:
        user: Member
    given:
        config.loan_limit = 1
        spare: catalogue/Copy { status: available }
        user.name = \"Uma\"
}

journey OnTop {
    uses: Shelved with user as uma
}",
        "OnTop",
    );
    assert_eq!(
        started(&walk, 0),
        [
            ("spare: catalogue/Copy { status: available }".to_owned(), None),
            ("user.name = \"Uma\"".to_owned(), None),
        ]
    );
    let told: Vec<&str> = walk.stipulated.iter().map(|told| told.said.as_str()).collect();
    assert_eq!(told, ["config.loan_limit = 1"]);
}

/// Two uses down, the line is listed under the use this journey wrote, and
/// says the way it came — as a stipulation two uses down does.
#[test]
fn a_given_line_two_uses_down_says_the_way_it_came() {
    let walk = walked(
        "\
journey Inner {
    cast:
        user: Member
    given:
        user.name = \"in\"
}

journey Wrap {
    uses: Inner with user as u
    cast:
        other: Member
    given:
        other.name = \"wrap\"
}

journey Outer {
    uses: Wrap
}",
        "Outer",
    );
    assert_eq!(
        started(&walk, 0),
        [
            ("user.name = \"in\"".to_owned(), Some("Inner (as u)".to_owned())),
            ("other.name = \"wrap\"".to_owned(), None),
        ]
    );
}

/// A line that wrote nothing is not a value anything started from, and a list
/// entry for it would be a receipt for nothing.
#[test]
fn a_given_line_that_wrote_nothing_is_not_listed() {
    let walk = walked(
        "\
journey Misshelved {
    cast:
        copy: catalogue/Copy
    given:
        copy.status = nowhere_at_all
        copy.status = available
}

journey OnTop {
    uses: Misshelved with copy as book
}",
        "OnTop",
    );
    assert_eq!(started(&walk, 0), [("copy.status = available".to_owned(), None)]);
}

/// A use whose journey gives nothing lists nothing, and the JSON says nothing
/// about it, so a report from a set that never wrote `given` reads as before.
#[test]
fn the_report_says_what_a_use_started_from_only_when_it_started_from_something() {
    let lends = walked(
        "\
journey Lends {
    uses: SomeoneJoins with user as ines
    uses: AFortnight
}",
        "Lends",
    );
    assert!(lends.ground[1].given.is_empty(), "{:#?}", lends.ground[1]);
    let text = render(std::slice::from_ref(&lends));
    assert!(text.contains("          given  user.name = \"someone\"\n"), "{text}");
    let json = inspect_journey::as_json(std::slice::from_ref(&lends));
    assert_eq!(json[0]["uses"][0]["given"][0]["said"], "user.name = \"someone\"", "{json:#}");
    assert!(json[0]["uses"][1].get("given").is_none(), "{json:#}");
    let wire = serde_json::to_value(&lends.ground[1]).expect("serialises");
    assert!(wire.get("given").is_none(), "{wire:#}");
}

/// A field the walk refused to write is not a value the instance started
/// with: the instance is listed with what was written into it, and nothing
/// else.
#[test]
fn a_given_instance_is_listed_with_only_the_fields_written_into_it() {
    let walk = walked(
        "\
journey Shelved {
    given:
        spare: catalogue/Copy { status: nowhere_at_all }
        member: Member { name: \"Mo\", status: nowhere_at_all }
}

journey OnTop {
    uses: Shelved
}",
        "OnTop",
    );
    assert_eq!(
        started(&walk, 0),
        [
            ("spare: catalogue/Copy".to_owned(), None),
            ("member: Member { name: \"Mo\" }".to_owned(), None),
        ]
    );
}

/// The lines of a file's world, as a use whose journey takes it started from
/// them, each with whether it came from the file.
fn from_the_file(walk: &Walk, at: usize) -> Vec<(String, Option<String>, bool)> {
    walk.ground[at]
        .given
        .iter()
        .map(|line| (line.said.clone(), line.through.clone(), line.from_the_file))
        .collect()
}

/// The world a use's file laid out is where the use started, and a journey
/// that declines that world has no ledger to say so: the row of the use
/// says it, marked as the file's.
#[test]
fn a_uses_file_world_is_listed_under_it_when_this_journey_declines_it() {
    let source = "\
world {
    cast:
        shelf: catalogue/Copy
    given:
        shelf.status = available
        config.loan_limit = 2
}

journey Shelved {
    given:
        extra: catalogue/Copy { status: available }
    1. it is there
        then shelf.status = available
}

journey OnTop {
    world: none
    uses: Shelved with shelf as book
}

journey Wrapped {
    world: none
    uses: OnTop
}
";
    let journeys = parse(source).expect("parses");
    let (graph, program, sources) = common::library(LENDING);
    let on_top = walk(&journeys[1], &journeys, &graph, &program, &sources);
    assert_eq!(
        from_the_file(&on_top, 0),
        [
            ("shelf.status = available".to_owned(), None, true),
            ("extra: catalogue/Copy { status: available }".to_owned(), None, false),
        ]
    );
    let text = render(std::slice::from_ref(&on_top));
    assert!(text.contains("given  from the file  shelf.status = available\n"), "{text}");
    let json = inspect_journey::as_json(std::slice::from_ref(&on_top));
    assert_eq!(json[0]["uses"][0]["given"][0]["from_the_file"], true, "{json:#}");
    assert!(json[0]["uses"][0]["given"][1].get("from_the_file").is_none(), "{json:#}");
    // And one use further down, it says the way it came as well.
    let wrapped = walk(&journeys[2], &journeys, &graph, &program, &sources);
    assert_eq!(
        from_the_file(&wrapped, 0)[0],
        ("shelf.status = available".to_owned(), Some("Shelved (as book)".to_owned()), true)
    );
}

/// A journey that takes the same world already lists its lines `from the
/// file`; the row of a use does not say them a second time.
#[test]
fn a_uses_file_world_is_not_listed_again_under_it_when_this_journey_takes_it() {
    let source = "\
world {
    cast:
        shelf: catalogue/Copy
    given:
        shelf.status = available
}

journey Shelved {
    1. it is there
        then shelf.status = available
}

journey OnTop {
    uses: Shelved
}
";
    let journeys = parse(source).expect("parses");
    let (graph, program, sources) = common::library(LENDING);
    let walk = walk(&journeys[1], &journeys, &graph, &program, &sources);
    assert!(walk.ground[0].given.is_empty(), "{:#?}", walk.ground[0]);
    assert!(walk.inherited.iter().any(|line| line.said == "shelf.status = available"));
}

/// The way a line came is said in the words the stipulations use for the same
/// use — what the line asked for — even when part of it was refused.
#[test]
fn a_given_line_says_the_way_it_came_as_a_stipulation_does() {
    let walk = walked(
        "\
journey Inner {
    cast:
        user: Member
    given:
        user.name = \"in\"
        config.loan_limit = 3
}

journey Wrap {
    uses: Inner with user as u, nobody as v
}

journey Outer {
    uses: Wrap
}",
        "Outer",
    );
    let told = walk.stipulated[0].through.clone();
    assert_eq!(told.as_deref(), Some("Wrap → Inner (as u, v)"), "{:#?}", walk.stipulated);
    assert_eq!(
        started(&walk, 0),
        [("user.name = \"in\"".to_owned(), Some("Inner (as u, v)".to_owned()))]
    );
}

/// A file's world is laid out once however many journeys under a use take it,
/// and is listed under the use once: through the journey that laid it out.
#[test]
fn a_file_world_two_journeys_under_a_use_take_is_listed_once() {
    let source = "\
world {
    cast:
        shelf: catalogue/Copy
    given:
        shelf.status = available
}

journey Inner {
    1. it is there
        then shelf.status = available
}

journey Wrap {
    uses: Inner
}

journey Outer {
    world: none
    uses: Wrap
}
";
    let journeys = parse(source).expect("parses");
    let (graph, program, sources) = common::library(LENDING);
    let outer = walk(&journeys[2], &journeys, &graph, &program, &sources);
    assert_eq!(
        from_the_file(&outer, 0),
        [("shelf.status = available".to_owned(), Some("Inner".to_owned()), true)]
    );
}

/// A journey used twice under a ground starts from its line twice: listed
/// once for each way it came, and once for a way it came twice.
#[test]
fn a_journey_used_twice_under_a_ground_lists_its_line_once_for_each_way_it_came() {
    let walk = walked(
        "\
journey Inner {
    cast:
        user: Member
    given:
        user.name = \"in\"
}

journey Twice {
    uses: Inner with user as a
    uses: Inner with user as b
}

journey Again {
    uses: Inner
    uses: Inner
}

journey Outer {
    uses: Twice
    uses: Again
}",
        "Outer",
    );
    assert_eq!(
        started(&walk, 0),
        [
            ("user.name = \"in\"".to_owned(), Some("Inner (as a)".to_owned())),
            ("user.name = \"in\"".to_owned(), Some("Inner (as b)".to_owned())),
        ]
    );
    assert_eq!(started(&walk, 1), [("user.name = \"in\"".to_owned(), Some("Inner".to_owned()))]);
}

/// A world line the used journey wrote over is not where it started: its own
/// line is, and only that is listed.
#[test]
fn a_file_world_line_the_used_journey_wrote_over_is_not_listed() {
    let source = "\
world {
    cast:
        shelf: catalogue/Copy
    given:
        shelf.status = available
        spare.status = available
}

journey Shelved {
    cast:
        spare: catalogue/Copy
    given:
        shelf.status = lost
    1. it is gone
        then shelf.status = lost
}

journey OnTop {
    world: none
    uses: Shelved
}
";
    let journeys = parse(source).expect("parses");
    let (graph, program, sources) = common::library(LENDING);
    let on_top = walk(&journeys[1], &journeys, &graph, &program, &sources);
    assert_eq!(from_the_file(&on_top, 0), [("shelf.status = lost".to_owned(), None, false)]);
}

/// A journey that takes its own file's world does not take the world of a
/// used journey's file: that one's lines are still listed under the use.
#[test]
fn a_uses_file_world_is_listed_under_it_when_this_journey_takes_another() {
    let theirs = "\
world {
    cast:
        shelf: catalogue/Copy
    given:
        shelf.status = available
}

journey Shelved {
    1. it is there
        then shelf.status = available
}
";
    let ours = "\
world {
    cast:
        librarian: Member
}

journey OnTop {
    uses: Shelved
}
";
    let mut journeys = parse(theirs).expect("parses");
    journeys.extend(parse(ours).expect("parses"));
    let (graph, program, sources) = common::library(LENDING);
    let on_top = walk(&journeys[1], &journeys, &graph, &program, &sources);
    assert!(on_top.inherited.iter().any(|line| line.said == "librarian: Member"), "{on_top:#?}");
    assert_eq!(from_the_file(&on_top, 0), [("shelf.status = available".to_owned(), None, true)]);
}

// --- what a use stood on, as it came out under this journey (#66) ---------

/// A journey two uses down can fail in the world the uses before it left and
/// hold walked alone. What the ground carries is how it came out *here*, so
/// the row that did not hold is not shown a chain under it that did.
#[test]
fn what_a_use_stood_on_is_how_it_came_out_here_not_alone() {
    let source = "\
journey NoRoomAtAll {
    given:
        config.loan_limit = 0
}

journey HasRoom {
    uses: SomeoneJoins with user as ada
    1. ada can borrow
        then ada.is_at_limit = false
}

journey Middle {
    uses: HasRoom
}

journey Top {
    uses: NoRoomAtAll
    uses: Middle
}";
    // Alone, each holds.
    held(&walked(source, "HasRoom"));
    held(&walked(source, "Middle"));

    let walk = walked(source, "Top");
    let middle = &walk.ground[1];
    assert_eq!(middle.journey, "Middle");
    assert_ne!(middle.verdict, Verdict::Specified, "{middle:#?}");
    let names: Vec<_> = middle.under.iter().map(|ground| ground.journey.as_str()).collect();
    assert_eq!(names, ["HasRoom"], "{middle:#?}");
    let has_room = &middle.under[0];
    assert_eq!(has_room.verdict, Verdict::Refused, "{has_room:#?}");
    assert_eq!((has_room.held, has_room.of), (0, 1));
    // And under that, what it stood on, every level down.
    let deeper: Vec<_> = has_room.under.iter().map(|ground| ground.journey.as_str()).collect();
    assert_eq!(deeper, ["SomeoneJoins"]);
    assert!(walk.ground[0].under.is_empty(), "{:#?}", walk.ground[0]);
}

/// A refused hand-over two levels down is said on the row it was written on,
/// by the journey that wrote it — not left for a reader to guess from a mark.
#[test]
fn a_refused_hand_over_under_a_use_is_listed_on_its_row() {
    let walk = walked(
        "\
journey WrongName {
    uses: SomeoneJoins with member as ines
}

journey Top {
    uses: WrongName
}",
        "Top",
    );
    let under = &walk.ground[0].under;
    assert_eq!(under.len(), 1, "{:#?}", walk.ground);
    assert_eq!(under[0].refused.len(), 1, "{:#?}", under[0]);
    assert!(under[0].refused[0].contains("binds no `member`"), "{:#?}", under[0]);
    // The top row's own line was not refused: its refusals are its own walk's.
    assert!(walk.ground[0].refused.is_empty(), "{:#?}", walk.ground[0]);
}

/// The JSON says what a use stood on only when it stood on something.
#[test]
fn the_report_says_what_a_use_stood_on_only_when_it_stood_on_something() {
    let walk = walked(
        "\
journey Middle {
    uses: SomeoneJoins with user as ada
}

journey Top {
    uses: Middle
    uses: AWeek
}",
        "Top",
    );
    let json = serde_json::to_value(&walk.ground).expect("serialises");
    assert_eq!(json[0]["under"][0]["journey"], "SomeoneJoins", "{json:#}");
    assert!(json[1].get("under").is_none(), "{json:#}");
}
