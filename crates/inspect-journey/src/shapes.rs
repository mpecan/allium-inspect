//! What a walk comes back as.
//!
//! The shapes a report is made of, kept apart from the walking that fills them
//! in. Every one of them crosses the wire — the browser draws this and the CLI
//! prints it — so they are the contract, and a change here is a change two
//! consumers see.
//!
//! Read them in the order a reader meets them: what the journey stands on,
//! what it was told, what its file laid out, who is in it, and then the steps.

use std::collections::BTreeSet;

use inspect_sim::world::World;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    check::{self, Verdict},
    journey::{Clause, Journey},
    run::Outcome,
};

/// Where a name in a journey came from.
///
/// Worth distinguishing because the three are read differently. A cast member
/// is somebody the journey declared up front; a given is an instance it
/// described in detail; and a catch is a thing that did not exist until a step
/// created it — which is the only one whose absence is a fault rather than a
/// choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub enum Origin {
    /// Named in the `cast` block.
    Cast,
    /// Described in the `given` block.
    Given,
    /// Caught by a step: `creating loan: Loan`.
    Caught,
    /// Handed over by a journey this one uses: `uses: SignsUp with user as ines`.
    Used,
}

/// Something a journey was told rather than shown, and by whom.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct Stipulation {
    /// The fact, as the journey put it: `ada.is_at_limit = false`.
    pub said: String,
    /// The journey that said it, when it was not this one.
    ///
    /// A chain carries its stipulations forward. Without this a reader has no
    /// way to tell what *this* journey was told from what it walked in on, and
    /// the rule that nothing passes invisibly would hold for one journey and
    /// not for two.
    pub through: Option<String>,
    /// Who said otherwise before it, when a journey it stands on set the same
    /// thing: `TightLimit`. The later is what holds, and a reader shown only
    /// that would not know the setup had disagreed with itself.
    ///
    /// Left out of the JSON when there is none, so a report from a set that
    /// never overrode anything reads as it always did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub over: Option<String>,
}

/// A journey this one stands on — through `after:` or a `uses:` line — and how
/// that one came out.
///
/// `Ground` rather than anything about standing: `Standing` is already the
/// word for where a *step's* evidence stands, and two of them in one report
/// would be two vocabularies for a reader to keep apart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct Ground {
    pub journey: String,
    /// The same name with its words apart, for a heading.
    pub title: String,
    /// How the journey it stands on came out, over all of its steps.
    pub verdict: Verdict,
    pub held: usize,
    pub of: usize,
    /// The line that named it.
    pub line: usize,
    /// `after:`, which keeps every name the journey bound, rather than a
    /// `uses:` line, which keeps only what it hands over.
    pub kept: bool,
    /// What a `uses:` line handed over, in the order it wrote them.
    pub handed: Vec<Handed>,
    /// What the line asked for, as written — the same as `handed` unless some
    /// of it was refused. Empty for `after:`, which asks for nothing by name.
    pub asked: Vec<Handed>,
    /// Why the line was refused, when it was: each refusal the checker made of
    /// it. Kept on the use it is about, so a row that handed over nothing
    /// because it was refused does not read as a use that held.
    pub refused: Vec<String>,
    /// What its `given:` block set, and what the `given:` blocks of the
    /// journeys under it set — the position it started from.
    ///
    /// A ground that holds only because it was handed its starting state
    /// would otherwise read exactly like one the spec supports. Only what
    /// [`Walk::stipulated`] does not already list — a field set, an instance
    /// described — and only a line that wrote something.
    ///
    /// Left out of the JSON when there is none, so a report from a set whose
    /// grounds give nothing reads as it always did.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Started>>", optional)]
    pub given: Vec<Started>,
    /// What the journey it stands on stood on, as it came out *here*: walked
    /// in the world the lines before it left, under this walk's clock.
    ///
    /// Not the same as that journey's own walk. Walked alone it starts from
    /// nothing; under another it may find the only copy already taken, or the
    /// clock moved on, and fail where alone it held. Its verdict carries up
    /// into [`Ground::verdict`]; this says where it went wrong, so a reader
    /// is not shown a chain that held under a row that did not.
    ///
    /// Each one's `refused` is filled from the journey that wrote its line.
    /// Left out of the JSON when there is none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Ground>>", optional)]
    pub under: Vec<Ground>,
}

/// One `given:` line a journey this one stands on started from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct Started {
    /// The line as written: `user.name = "someone"`.
    pub said: String,
    /// The journey under the ground that wrote it, when it was not the ground
    /// itself, the way a stipulation names it: `Inner (as u)`.
    pub through: Option<String>,
    /// Written in the `world` of that journey's file rather than in its own
    /// `given:`, by a world the journey being walked does not take — so its
    /// own ledger of the file's lines cannot say it.
    ///
    /// Left out of the JSON when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub from_the_file: bool,
}

/// `user as ines`: one name a use handed over, and what it is called here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct Handed {
    pub from: String,
    pub to: String,
}

impl Ground {
    /// How a report names it: `SignsUp`, or `SignsUp (as ines)`.
    #[must_use]
    pub fn as_said(&self) -> String {
        let named: Vec<&str> = self.handed.iter().map(|handed| handed.to.as_str()).collect();
        if named.is_empty() {
            self.journey.clone()
        } else {
            format!("{} (as {})", self.journey, named.join(", "))
        }
    }

    /// Whether a journey somewhere under this one is written wrong.
    ///
    /// [`beneath`] makes that undecided one floor up, which is right for the
    /// verdict and wrong for the words: a ground undecided because of a typo
    /// two files away is not somewhere the spec does not support, and saying
    /// so sends its reader to the `.allium` files. This is what says which.
    #[must_use]
    pub fn written_wrong_below(&self) -> bool {
        self.under
            .iter()
            .any(|under| under.verdict == Verdict::Miswritten || under.written_wrong_below())
    }
}

/// One line the file's world laid out, and what this journey did with it.
///
/// The three cases a reader has to be able to tell apart, and the third is the
/// dangerous one: what the journey said, what it inherited, and what it
/// inherited **and then changed**.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct Inherited {
    /// The line as the world wrote it: `ada.status = active`.
    pub said: String,
    /// Where in the file it was written.
    pub line: usize,
    /// Whether this journey went on to set the same thing itself.
    ///
    /// Allowed and reported, not forbidden. Eight journeys wanting the same
    /// two-member membership and one wanting it `departed` is the ordinary
    /// case; forbidding the override splits the file, and allowing it silently
    /// is the thing that must not happen.
    pub overridden: bool,
}

/// Somebody or something the journey named, and what it resolved to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct CastMember {
    /// What the journey calls them: `ada`, `loan`.
    pub name: String,
    /// As written, so `catalogue/Copy` keeps its module.
    pub type_expr: String,
    /// The instance in the world, once there was one.
    ///
    /// `None` when a step that was supposed to create it did not — which is
    /// the whole reason this is an option rather than a string.
    pub entity: Option<String>,
    pub origin: Origin,
    pub line: usize,
}

/// What became of one step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct Walked {
    pub number: u32,
    pub title: String,
    /// Where the step is written, for going there.
    ///
    /// The step's own heading rather than its first clause, because that is the
    /// line a reader scrubbing the walk wants the source strip to land on.
    pub line: usize,
    pub outcomes: Vec<Outcome>,
    /// What `check` remarked on this step's lines, which is worth reading and
    /// is no part of the step's verdict.
    ///
    /// Kept apart from `outcomes` on purpose. A remark there would be the
    /// step's verdict whenever nothing worse happened, and two different
    /// things would then read alike: an act that wakes no rule, which the
    /// walk reports `remark` and does not count as holding, and an act whose
    /// every line the spec supports, beside a word worth a second look — a
    /// bare word nobody cast that no rule compares, or an emission some
    /// listener cannot bind *if* it is reached. The second holds, and says so;
    /// the aside is shown under it, in `walk` and in the browser alike, so a
    /// remark `check` makes is never one the walk keeps quiet about.
    pub asides: Vec<Outcome>,
    /// What this step's answers relied on a convention for, each once: a
    /// `then` weighing `13.months` against `390.days`, or a rule the step
    /// set off whose condition did. No part of the step's verdict — an
    /// assumption decides an answer, it does not withhold one — and never
    /// left unsaid, or a reader could not tell a computed answer from an
    /// assumed one.
    #[serde(default)]
    pub assumed: Vec<inspect_sim::Assumption>,
    /// What the step touched in the spec, as the graph's ids, in the order it
    /// touched them: the trigger an act set off, each rule that woke and what
    /// became of it, and what was made. So a step can be drawn as a route
    /// through the spec rather than only read as sentences about one.
    #[serde(default)]
    pub touched: Vec<crate::touched::Touch>,
    /// The world as it stood when this step finished.
    ///
    /// Kept per step rather than only at the end, because the question a
    /// journey raises about a value is *when* it became that — and a single
    /// final state answers "what is Ada's loan now" while hiding the step that
    /// made it so.
    pub world: World,
}

impl Walked {
    /// The worst thing that happened in this step.
    /// How the journey came out, over its steps, its notes — and the ground.
    ///
    /// A journey that continues from another can never come out better than
    /// the one it stands on. Every step here was answered in a world that one
    /// built, so a green report over a broken foundation is the invisible pass
    /// this design exists to refuse — just with more distance between the two
    /// halves of it than usual.
    #[must_use]
    pub fn verdict(&self) -> Verdict {
        worst(self.outcomes.iter().map(|outcome| outcome.verdict))
    }
}

/// What became of a journey.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct Walk {
    /// The journey's name, which is its identity: an evidence marker says
    /// `journey: <name>.3`, and the panel finds a walk by it.
    pub name: String,
    /// The same name with its words apart, for a heading.
    ///
    /// Derived rather than declared. A journey already says what it is for in
    /// `goal:`, in the author's own words; a second place to write the same
    /// thing differently is a second place for them to disagree.
    pub title: String,
    /// Everybody the journey named, in the order the names were bound.
    pub cast: Vec<CastMember>,
    /// What the journey said it was for, and how it said it ends.
    ///
    /// Carried on the report rather than left in the source, because the whole
    /// question a reader has is whether the spec delivers *this* — and a list
    /// of verdicts with the intent stripped off cannot be read against it.
    pub goal: Vec<String>,
    pub ends: Vec<String>,
    /// Where the journey starts in its file, for going there.
    pub line: usize,
    pub steps: Vec<Walked>,
    /// What the journey was told rather than shown, always reported.
    ///
    /// Including everything the journeys it stands on were told, because an
    /// agent that could make this one pass by stipulating in the one before it
    /// would have found the loophole this rule exists to close.
    pub stipulated: Vec<Stipulation>,
    /// The journeys this one stands on, in the order they were walked, and
    /// how each came out: `after:` first, then each `uses:` line.
    ///
    /// A world is a list of lines and is reported line by line; the end state
    /// of another journey is a world and cannot be. What can be said is that
    /// the ground under this is itself checked, and what its verdict was —
    /// which is stronger than a list, and is why [`Walk::verdict`] can never
    /// come out better than any of it.
    pub ground: Vec<Ground>,
    /// Every line the file's `world` laid out, and what became of it.
    ///
    /// Empty unless the journey inherits one, because otherwise this would
    /// print a journey's own `given` block back at it and say nothing. When it
    /// does inherit, this is the whole of what makes that safe: a step holding
    /// because of a line somewhere else in the file is passing invisibly, and
    /// this is where it stops being invisible.
    pub inherited: Vec<Inherited>,
    /// What was wrong with the journey outside its steps.
    ///
    /// Counted in the verdict, because the flagship case of this whole design
    /// is a requirement nobody has met — and a cast naming a type the spec
    /// does not have is exactly that, one line before the steps begin.
    pub notes: Vec<Outcome>,
    /// Which of [`Walk::notes`] came up from a journey this one stands on.
    ///
    /// Their lines are that journey's lines, and it may be in another file, so
    /// whatever points a reader at a line of *this* journey's file leaves
    /// these out: the journey that said them is walked too, and says them
    /// where they were written. They stay in `notes` because they count —
    /// a use whose cast is nobody did not hold, and neither did this — but
    /// as seen from on top ([`beneath`]): written wrong down there is not
    /// written wrong here.
    ///
    /// Sent to the browser for that reason: the panel works out a journey's
    /// verdict itself, and without this it took a line of the journey below
    /// for one of this journey's own and told its author to fix it.
    #[serde(default)]
    pub carried: Vec<Outcome>,
}

impl Walk {
    /// The journey this one continues from, when it says `after:`.
    #[must_use]
    pub fn after(&self) -> Option<&Ground> {
        self.ground.iter().find(|ground| ground.kept)
    }

    /// How the journey came out: the worst of its steps, its own notes, and
    /// what it stands on as seen from on top of it ([`beneath`]).
    ///
    /// What a journey below it said on its own lines ([`Walk::carried`]) is
    /// seen from on top too. It is already in that journey's ground verdict;
    /// counting it as one of this journey's lines would make this journey's
    /// author the one told to fix it.
    #[must_use]
    pub fn verdict(&self) -> Verdict {
        worst(
            self.steps
                .iter()
                .map(Walked::verdict)
                .chain(self.own_notes().map(|note| note.verdict))
                .chain(self.carried.iter().map(|note| beneath(note.verdict)))
                .chain(self.ground.iter().map(|standing| beneath(standing.verdict))),
        )
    }

    /// The notes this journey said on its own lines.
    ///
    /// [`Walk::notes`] also holds what a journey it stands on said, on *that*
    /// journey's lines — another file's, maybe, where the same number is
    /// another line. Those are [`Walk::carried`], taken out one for one: a note
    /// said twice, once here and once below, is still said here once.
    pub fn own_notes(&self) -> impl Iterator<Item = &Outcome> {
        let mut carried: Vec<&Outcome> = self.carried.iter().collect();
        self.notes.iter().filter(move |note| match carried.iter().position(|said| said == note) {
            Some(at) => {
                carried.swap_remove(at);
                false
            }
            None => true,
        })
    }
}

/// What a verdict below a journey makes of the journey standing on it.
///
/// Everything carries up as it is but **miswritten**, which becomes
/// **undecided**. The fault is in another journey's file, so the one on top
/// has nothing to fix and must not be told it has — no ✎, no error, no
/// failing `--report`. Nor does it hold: its steps were answered in a world
/// its ground's author did not mean, and whether the spec supports it is not
/// known until that file is fixed. Undecided says exactly that. The journey
/// written wrong still fails every run it is walked in, under its own name.
#[must_use]
pub fn beneath(verdict: Verdict) -> Verdict {
    match verdict {
        Verdict::Miswritten => Verdict::Undecided,
        other => other,
    }
}

/// Check notes that sit on no step clause, as outcomes.
///
/// `walk_step` reports the notes on a clause line and nothing else, so a
/// cast member whose type the spec does not have was computed and then
/// dropped by every consumer. Shared with `--check`, because a cast the spec
/// cannot supply is the same fault whether or not anybody ran the journey.
#[must_use]
pub fn notes_outside_steps(journey: &Journey, notes: &[check::Note]) -> Vec<Outcome> {
    let clause_lines: BTreeSet<usize> =
        journey.steps.iter().flat_map(|step| step.clauses.iter().map(Clause::line)).collect();
    notes
        .iter()
        .filter(|note| note.verdict != Verdict::Specified && !clause_lines.contains(&note.line))
        .map(|note| Outcome {
            line: note.line,
            verdict: note.verdict,
            about: describes(journey, note.line),
            detail: Some(note.message.clone()),
        })
        .collect()
}

/// What a journey line outside the steps is about, for reporting.
///
/// The check reports a line and a message; a reader needs to know which part
/// of the journey the line *was*. A `uses:` line, cast and `given` — the
/// journey's own or its file's world — are the places a note can land outside
/// a step, so those are the ones it names.
fn describes(journey: &Journey, line: usize) -> String {
    if let Some(member) = journey.cast.iter().find(|member| member.line == line) {
        return format!("cast {}: {}", member.name, member.type_expr);
    }
    // As the text report names a use, so a refused hand-over is quoted the
    // same way wherever it is read.
    if let Some(used) = journey.uses.iter().find(|used| used.line == line) {
        let Some(renames) = &used.renames else {
            return format!("after {}", used.journey);
        };
        let handed: Vec<String> =
            renames.iter().map(|rename| format!("{} as {}", rename.from, rename.to)).collect();
        return if handed.is_empty() {
            format!("uses {}", used.journey)
        } else {
            format!("uses {} with {}", used.journey, handed.join(", "))
        };
    }
    // The file's world too: the checker reads a word the world writes, and a
    // note about one is a note about a `given` line like any other.
    let world = journey.inherits.as_ref().map(|shared| shared.given.as_slice()).unwrap_or_default();
    match journey.given.iter().chain(world).find(|given| given.line() == line) {
        Some(crate::journey::Given::Instance { name, type_expr, .. }) => {
            format!("given {name}: {type_expr}")
        }
        Some(crate::journey::Given::Assign { path, value, .. }) => {
            format!("given {} = {}", path.as_written(), value.as_written())
        }
        Some(crate::journey::Given::Answer { answer, .. }) => {
            format!("given {} = {}", answer.as_written(), answer.value.as_written())
        }
        None => format!("line {line}"),
    }
}

/// Whether the world stopped changing on its own.
///
/// Reaching the bound used to push a sentence into `undecided`, which is a list
/// of *rule names* matched by exact equality — so it matched nothing, nothing
/// read it, and the two tests asserting it never appeared could not fail.
pub(crate) enum Settled {
    Yes,
    No { rounds: usize },
}

/// The worst of several, in the order a reader cares about them.
///
/// **Miswritten first.** Every other verdict is an answer about the spec, and
/// a journey written wrong has had its other lines answered against a journey
/// that is not the one its author meant — a refusal beside a `uses:` line that
/// handed over nobody is not yet a conclusion about the spec. It is also the
/// one fix that has to come first, and the one `--report` does not excuse, so
/// a lesser-looking verdict must not stand in front of it.
///
/// Then what the spec forbids, what it lacks and what it hides — the three
/// that fail a strict run — and only then **undecided**, which does not. It
/// used to rank above unexposed, which let one undecided line hide an
/// unexposed one from the strict gate, and disagreed with the browser.
pub(crate) fn worst(verdicts: impl Iterator<Item = Verdict>) -> Verdict {
    fn rank(verdict: Verdict) -> u8 {
        match verdict {
            Verdict::Specified => 0,
            Verdict::Remark => 1,
            Verdict::Undecided => 2,
            Verdict::Unexposed => 3,
            Verdict::Unspecified => 4,
            Verdict::Refused => 5,
            Verdict::Miswritten => 6,
        }
    }
    verdicts.max_by_key(|verdict| rank(*verdict)).unwrap_or(Verdict::Specified)
}
