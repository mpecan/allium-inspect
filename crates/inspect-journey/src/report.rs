//! Saying what became of a journey, to a person or to an agent.
//!
//! A journey is the demand written first, so the report is a ledger of what the
//! specification still owes rather than a pass or a fail. What a reader is
//! looking for, in order: what this journey was told rather than shown, which
//! steps hold, and what the rest are waiting on.

use crate::{check::Verdict, run::Walk};

/// How strictly a run should be taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Strictness {
    /// Every step gets a status and the run succeeds. The mode a journey is
    /// *written* in: you write the walk, and the missing steps are the backlog.
    #[default]
    Report,
    /// A step the spec cannot support is a failure. The mode a finished journey
    /// is defended in, and the one a build gate would use — on the journeys
    /// somebody has decided are done, rather than on all of them.
    Strict,
}

impl Verdict {
    /// The word a report prints.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Verdict::Specified => "holds",
            Verdict::Undecided => "undecided",
            Verdict::Refused => "refused",
            Verdict::Unspecified => "unspecified",
            Verdict::Miswritten => "miswritten",
            Verdict::Unexposed => "unexposed",
            Verdict::Remark => "remark",
        }
    }

    /// Whether `Strictness::Strict` should fail on this.
    ///
    /// Undecided is not a failure in either mode. A real spec cannot decide
    /// derived values, and a gate that failed on those would fail on every
    /// journey ever written.
    #[must_use]
    pub fn is_failure(self) -> bool {
        matches!(
            self,
            Verdict::Refused | Verdict::Unspecified | Verdict::Unexposed | Verdict::Miswritten
        )
    }

    /// Whether a step or a journey with this verdict is counted as holding.
    ///
    /// Only what the spec supports. A step whose verdict is `remark` is an act
    /// no rule waits for: not a failure, and not the spec supporting anything
    /// either, so it is not counted. A remark `check` makes about a line is
    /// not a verdict at all — it is an aside ([`crate::Walked::asides`]) — so
    /// a step every line of which the spec supports holds beside one.
    ///
    /// One definition, because every count of what held — the summary line,
    /// the ground a journey stands on, the JSON and the server's tally — has
    /// to give the same answer for the same step.
    #[must_use]
    pub fn holds(self) -> bool {
        self == Verdict::Specified
    }
}

/// Whether a set of walks passes at this strictness.
///
/// `Report` excuses the backlog and nothing else. A journey written wrong is
/// not backlog: like one that will not parse, it is a journey nobody can read
/// an answer from yet, and a run that exited 0 on it would let a typo stand
/// in for a requirement indefinitely.
#[must_use]
pub fn passes(walks: &[Walk], strictness: Strictness) -> bool {
    match strictness {
        Strictness::Report => !walks.iter().any(|walk| walk.verdict() == Verdict::Miswritten),
        Strictness::Strict => !walks.iter().any(|walk| walk.verdict().is_failure()),
    }
}

/// The walks, for a person.
#[must_use]
pub fn render(walks: &[Walk]) -> String {
    let mut out = String::new();
    for walk in walks {
        let holds = walk.steps.iter().filter(|step| step.verdict().holds()).count();
        // The readable name in the heading, because a column of PascalCase is
        // work nobody should be doing. The identifier is one line down, on the
        // journeys that carry a `from the file` ledger, and in the JSON — and
        // it is what an evidence marker and the panel both key on.
        out.push_str(&format!("{}  —  {} of {} steps hold\n", walk.title, holds, walk.steps.len()));

        // The ground before anything else, because everything below is answered
        // in a world this journey did not make. A list of lines cannot be given
        // for it — the end state of another journey is a world — so what is
        // given instead is the thing that decides whether any of this means
        // anything: whether the ground itself held.
        for standing in &walk.ground {
            // A ground written wrong says nothing about the spec yet: the fix
            // is in a journey file, and saying otherwise sends the reader to
            // the `.allium` files for a typo.
            let how = match standing.verdict {
                verdict if verdict.holds() => String::new(),
                Verdict::Miswritten => {
                    ", and it is written wrong — fix its journey file first".to_owned()
                }
                // Undecided only because of a typo further down is the same
                // fault one floor removed, and the same file to go to.
                Verdict::Undecided if standing.written_wrong_below() => {
                    ", and a journey below it is written wrong — fix that one first".to_owned()
                }
                _ => ", so this begins somewhere the spec does not fully support".to_owned(),
            };
            // `after` names the journey; a use names what it handed over too,
            // because the same journey used twice is two different grounds.
            let (key, named) = if standing.kept {
                ("after", standing.journey.clone())
            } else {
                let handed: Vec<String> = standing
                    .handed
                    .iter()
                    .map(|handed| format!("{} as {}", handed.from, handed.to))
                    .collect();
                let named = if handed.is_empty() {
                    standing.journey.clone()
                } else {
                    format!("{} with {}", standing.journey, handed.join(", "))
                };
                ("uses ", named)
            };
            out.push_str(&format!(
                "    {key}  {named}  —  {} of {} steps held{how}\n",
                standing.held, standing.of
            ));
            // What it started from, under it: a ground that holds because it
            // was handed its position reads like one the spec supports unless
            // the position is said beside it.
            for line in &standing.given {
                let whose = line
                    .through
                    .as_ref()
                    .map_or_else(String::new, |journey| format!("through {journey}  "));
                let file = if line.from_the_file { "from the file  " } else { "" };
                out.push_str(&format!("          given  {whose}{file}{}\n", line.said));
            }
        }

        // What it was told rather than shown, first and always. An agent can
        // make any journey pass; it cannot make one pass invisibly.
        //
        // The world the *file* laid out comes first of all, because it was
        // there before the journey said anything — and a step holding on
        // account of a line elsewhere in the file is the same passing
        // invisibly, one level further out. Marked where the journey went on
        // to change it, which is the case worth catching: inherited and then
        // quietly made to mean something else.
        for line in &walk.inherited {
            let mark = if line.overridden { "overridden " } else { "" };
            out.push_str(&format!("    from the file  {mark}{}\n", line.said));
        }
        for told in &walk.stipulated {
            let whose = told
                .through
                .as_ref()
                .map_or_else(String::new, |journey| format!("through {journey}  "));
            let over = told
                .over
                .as_ref()
                .map_or_else(String::new, |earlier| format!("  (over {earlier})"));
            out.push_str(&format!("    stipulated  {whose}{}{over}\n", told.said));
        }

        // What is wrong with the journey outside its steps, before the steps.
        // A cast the spec cannot supply makes every step below it meaningless,
        // so a reader who stops at the first line has still been told.
        //
        // Only its own: what came up from a journey below was said on that
        // journey's lines, which it prints under its own header, and the
        // ground row above already says this one stands on it.
        for note in walk.own_notes() {
            out.push_str(&format!("    {}  {}\n", note.verdict.as_str(), note.about));
            if let Some(detail) = &note.detail {
                out.push_str(&format!("          {detail}\n"));
            }
        }

        for step in &walk.steps {
            out.push_str(&format!(
                "  {:>2}. {:<48} {}\n",
                step.number,
                truncate(&step.title, 48),
                step.verdict().as_str()
            ));
            for outcome in &step.outcomes {
                if outcome.verdict == Verdict::Specified {
                    continue;
                }
                out.push_str(&format!("        {}\n", outcome.about));
                if let Some(detail) = &outcome.detail {
                    out.push_str(&format!("          {detail}\n"));
                }
            }
            // Under the step's own lines, marked, and not in its verdict.
            for aside in &step.asides {
                out.push_str(&format!("        {}  {}\n", aside.verdict.as_str(), aside.about));
                if let Some(detail) = &aside.detail {
                    out.push_str(&format!("          {detail}\n"));
                }
            }
            // What an answer relied on a convention for: decided, and said.
            for assumed in &step.assumed {
                let what = assumed.expression.as_deref().unwrap_or("an answer in this step");
                out.push_str(&format!("        assumed  {what}\n"));
                out.push_str(&format!("          {}\n", assumed.convention));
            }
        }
        out.push('\n');
    }
    out
}

fn truncate(text: &str, at: usize) -> String {
    if text.chars().count() <= at {
        return text.to_owned();
    }
    let kept: String = text.chars().take(at.saturating_sub(1)).collect();
    format!("{kept}…")
}

/// One stipulation, with what it overrode only when it overrode something, so
/// a report from a set that never did reads as it always did.
fn stipulation(told: &crate::run::Stipulation) -> serde_json::Value {
    let mut said = serde_json::json!({ "said": told.said, "through": told.through });
    if let Some(over) = &told.over
        && let Some(fields) = said.as_object_mut()
    {
        fields.insert("over".to_owned(), serde_json::Value::String(over.clone()));
    }
    said
}

/// A ground, with what it started from only when it started from something,
/// so a report from a set whose grounds give nothing reads as it always did.
fn given(standing: &crate::run::Ground, mut said: serde_json::Value) -> serde_json::Value {
    if !standing.given.is_empty()
        && let Some(fields) = said.as_object_mut()
    {
        fields.insert("given".to_owned(), serde_json::json!(standing.given));
    }
    said
}

/// A walk's notes: its own as they are, then what came up from a journey it
/// stands on, marked `carried`, as seen from on top ([`crate::run::beneath`])
/// and with no `line` — the line is that journey's, maybe in another file, and
/// a reader handed it would go to the wrong one.
fn notes(walk: &Walk) -> Vec<serde_json::Value> {
    let own = walk.own_notes().map(|note| {
        serde_json::json!({
            "line": note.line,
            "verdict": note.verdict.as_str(),
            "about": note.about,
            "detail": note.detail,
        })
    });
    let carried = walk.carried.iter().map(|note| {
        serde_json::json!({
            "verdict": crate::run::beneath(note.verdict).as_str(),
            "about": note.about,
            "detail": note.detail,
            "carried": true,
        })
    });
    own.chain(carried).collect()
}

/// The walks, for whatever wrote them.
#[must_use]
pub fn as_json(walks: &[Walk]) -> serde_json::Value {
    serde_json::Value::Array(
        walks
            .iter()
            .map(|walk| {
                let mut said = serde_json::json!({
                    "journey": walk.name,
                    "title": walk.title,
                    "verdict": walk.verdict().as_str(),
                    "stipulated": walk.stipulated.iter().map(stipulation).collect::<Vec<_>>(),
                    "after": walk.after().map(|standing| given(standing, serde_json::json!({
                        "journey": standing.journey,
                        "verdict": standing.verdict.as_str(),
                        "held": standing.held,
                        "of": standing.of,
                    }))),
                    "inherited": walk.inherited.iter().map(|line| serde_json::json!({
                        "said": line.said,
                        "line": line.line,
                        "overridden": line.overridden,
                    })).collect::<Vec<_>>(),
                    "notes": notes(walk),
                    "steps": walk.steps.iter().map(|step| serde_json::json!({
                        "number": step.number,
                        "title": step.title,
                        "verdict": step.verdict().as_str(),
                        "outcomes": step.outcomes.iter().map(|outcome| serde_json::json!({
                            "line": outcome.line,
                            "verdict": outcome.verdict.as_str(),
                            "about": outcome.about,
                            "detail": outcome.detail,
                        })).collect::<Vec<_>>(),
                        "asides": step.asides.iter().map(|aside| serde_json::json!({
                            "line": aside.line,
                            "verdict": aside.verdict.as_str(),
                            "about": aside.about,
                            "detail": aside.detail,
                        })).collect::<Vec<_>>(),
                        "assumed": step.assumed.iter().map(|assumed| serde_json::json!({
                            "expression": assumed.expression,
                            "convention": assumed.convention,
                        })).collect::<Vec<_>>(),
                    })).collect::<Vec<_>>(),
                });
                // Only when there are any, so a report from a set that has
                // never written `uses:` reads as it always did.
                let uses: Vec<serde_json::Value> = walk
                    .ground
                    .iter()
                    .filter(|standing| !standing.kept)
                    .map(|standing| {
                        given(
                            standing,
                            serde_json::json!({
                                "journey": standing.journey,
                                "line": standing.line,
                                "handed": standing.handed.iter().map(|handed| serde_json::json!({
                                    "from": handed.from,
                                    "to": handed.to,
                                })).collect::<Vec<_>>(),
                                // What the line asked for, and why any of it was
                                // refused, so a use refused into handing over
                                // nothing does not read as one that held.
                                "asked": standing.asked.iter().map(|asked| serde_json::json!({
                                    "from": asked.from,
                                    "to": asked.to,
                                })).collect::<Vec<_>>(),
                                "refused": standing.refused,
                                "verdict": standing.verdict.as_str(),
                                "held": standing.held,
                                "of": standing.of,
                            }),
                        )
                    })
                    .collect();
                if !uses.is_empty()
                    && let Some(fields) = said.as_object_mut()
                {
                    fields.insert("uses".to_owned(), serde_json::Value::Array(uses));
                }
                said
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::{Outcome, Walked};

    fn outcome(verdict: Verdict, about: &str, detail: Option<&str>) -> Outcome {
        Outcome { line: 7, verdict, about: about.to_owned(), detail: detail.map(ToOwned::to_owned) }
    }

    fn walk(name: &str, steps: Vec<Walked>, stipulated: Vec<String>) -> Walk {
        Walk {
            name: name.to_owned(),
            cast: Vec::new(),
            goal: vec!["they do the thing".to_owned()],
            ends: vec!["the thing is done".to_owned()],
            line: 1,
            steps,
            title: crate::title::readable(name),
            stipulated: stipulated
                .into_iter()
                .map(|said| crate::run::Stipulation { said, through: None, over: None })
                .collect(),
            inherited: Vec::new(),
            ground: Vec::new(),
            notes: Vec::new(),
            carried: Vec::new(),
        }
    }

    fn ground(verdict: Verdict, held: usize, of: usize) -> crate::run::Ground {
        crate::run::Ground {
            journey: "SomeoneBorrowsACopy".to_owned(),
            title: "Someone Borrows A Copy".to_owned(),
            verdict,
            held,
            of,
            line: 2,
            kept: true,
            handed: Vec::new(),
            asked: Vec::new(),
            refused: Vec::new(),
            given: Vec::new(),
            under: Vec::new(),
        }
    }

    /// A list of lines cannot be given for the end state of another journey.
    /// What is given is whether the ground held — and when it did not, the
    /// line says so, because that is the one thing here a reader must not
    /// skim past.
    #[test]
    fn ground_that_held_is_reported_without_alarm() {
        let mut result = walk("J", vec![step(1, "they act", vec![])], Vec::new());
        result.ground = vec![ground(Verdict::Specified, 3, 3)];
        let out = render(&[result]);
        assert!(out.contains("after  SomeoneBorrowsACopy  —  3 of 3 steps held"), "{out}");
        assert!(!out.contains("does not fully support"), "{out}");
    }

    #[test]
    fn ground_that_did_not_hold_says_what_that_means_for_this_journey() {
        let mut result = walk("J", vec![step(1, "they act", vec![])], Vec::new());
        result.ground = vec![ground(Verdict::Undecided, 1, 3)];
        let out = render(&[result]);
        assert!(out.contains("after  SomeoneBorrowsACopy  —  1 of 3 steps held"), "{out}");
        assert!(out.contains("does not fully support"), "{out}");
    }

    /// A chain carries its stipulations forward, and whose they were is the
    /// half that keeps the rule about invisible passing true for two journeys
    /// as well as for one.
    #[test]
    fn a_stipulation_from_an_earlier_journey_says_whose_it_was() {
        let mut result = walk("J", vec![step(1, "they act", vec![])], Vec::new());
        result.stipulated = vec![
            crate::run::Stipulation {
                said: "ada.is_at_limit = false".to_owned(),
                through: Some("AMemberIsWithinTheirLimit".to_owned()),
                over: None,
            },
            crate::run::Stipulation {
                said: "copy.status = lost".to_owned(),
                through: None,
                over: None,
            },
        ];
        let out = render(&[result]);
        assert!(
            out.contains("stipulated  through AMemberIsWithinTheirLimit  ada.is_at_limit"),
            "{out}"
        );
        assert!(out.contains("stipulated  copy.status = lost"), "{out}");
    }

    fn step(number: u32, title: &str, outcomes: Vec<Outcome>) -> Walked {
        Walked {
            number,
            title: title.to_owned(),
            line: 9,
            outcomes,
            asides: Vec::new(),
            assumed: Vec::new(),
            touched: Vec::new(),
            world: inspect_sim::World::new(),
        }
    }

    fn borrowing(verdict: Verdict) -> Walk {
        walk(
            "ACopyGoesOut",
            vec![step(1, "they borrow it", vec![outcome(verdict, "ada does X on S", Some("why"))])],
            Vec::new(),
        )
    }

    #[test]
    fn every_verdict_has_a_word_of_its_own() {
        // A report where two of them print the same is a report that cannot be
        // read, and `unspecified` and `refused` are the two a reader most needs
        // to tell apart: one is work to do, the other is a disagreement.
        let words: Vec<&str> = [
            Verdict::Specified,
            Verdict::Undecided,
            Verdict::Refused,
            Verdict::Unspecified,
            Verdict::Unexposed,
            Verdict::Remark,
            Verdict::Miswritten,
        ]
        .into_iter()
        .map(Verdict::as_str)
        .collect();
        let mut unique = words.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), words.len(), "{words:?}");
        assert!(words.iter().all(|word| !word.is_empty()));
        assert_eq!(Verdict::Specified.as_str(), "holds");
        assert_eq!(Verdict::Unspecified.as_str(), "unspecified");
    }

    #[test]
    fn undecided_is_not_a_failure_in_either_mode() {
        // A real spec cannot decide its derived values, so a gate that failed
        // on those would fail on every journey ever written — and the writer
        // would turn the gate off, which is worse than not having one.
        assert!(!Verdict::Undecided.is_failure());
        assert!(!Verdict::Specified.is_failure());
        assert!(!Verdict::Remark.is_failure());
    }

    /// Only what the spec supports holds. A step whose verdict is a remark
    /// is an act no rule waits for, and is not counted; a step whose lines
    /// all hold beside an aside `check` made is, and the aside is printed
    /// under it, marked.
    #[test]
    fn only_a_supported_step_holds_and_an_aside_does_not_change_that() {
        let not = [
            Verdict::Remark,
            Verdict::Undecided,
            Verdict::Refused,
            Verdict::Unspecified,
            Verdict::Unexposed,
            Verdict::Miswritten,
        ];
        assert!(Verdict::Specified.holds());
        assert!(!not.into_iter().any(Verdict::holds));

        let mut aside = step(1, "they act", vec![outcome(Verdict::Specified, "they act", None)]);
        aside.asides = vec![outcome(Verdict::Remark, "ada does Tag(o, urgnet)", Some("a typo?"))];
        let steps = vec![
            aside,
            step(2, "they poke", vec![outcome(Verdict::Remark, "they poke", Some("no rule"))]),
        ];
        let out = render(&[walk("J", steps, Vec::new())]);
        assert!(out.contains("J  —  1 of 2 steps hold"), "{out}");
        assert!(
            out.contains("        remark  ada does Tag(o, urgnet)\n          a typo?"),
            "{out}"
        );
        let json = as_json(&[walk("J", vec![], Vec::new())]);
        assert_eq!(json[0]["steps"], serde_json::json!([]));
    }

    /// What a step assumed is printed under it, marked, with the convention
    /// on the next line, and carried in the JSON — and the step still holds.
    #[test]
    fn an_assumption_is_shown_under_its_step_and_does_not_change_it() {
        let mut held =
            step(1, "a day passes", vec![outcome(Verdict::Specified, "after 1.day", None)]);
        held.assumed = vec![inspect_sim::Assumption {
            convention: "taken at 30 days".to_owned(),
            expression: Some("Plan.term < 365.days".to_owned()),
            span: None,
        }];
        let walks = [walk("J", vec![held], Vec::new())];
        let out = render(&walks);
        assert!(out.contains("J  —  1 of 1 steps hold"), "{out}");
        assert!(
            out.contains("        assumed  Plan.term < 365.days\n          taken at 30 days\n"),
            "{out}"
        );
        let json = as_json(&walks);
        assert_eq!(
            json[0]["steps"][0]["assumed"],
            serde_json::json!([{ "expression": "Plan.term < 365.days", "convention": "taken at 30 days" }])
        );
    }

    /// The ground line agrees with the count beside it: a journey it stands on
    /// whose worst step is a remark did not hold end to end, and says so.
    #[test]
    fn the_ground_line_is_judged_by_the_same_test_as_the_count() {
        let mut on_remark = walk("J", vec![step(1, "they act", vec![])], Vec::new());
        on_remark.ground = vec![ground(Verdict::Remark, 0, 1)];
        let out = render(&[on_remark]);
        assert!(out.contains("0 of 1 steps held, so this begins somewhere"), "{out}");
        let mut on_firm = walk("J", vec![step(1, "they act", vec![])], Vec::new());
        on_firm.ground = vec![ground(Verdict::Specified, 1, 1)];
        let out = render(&[on_firm]);
        assert!(out.contains("1 of 1 steps held\n"), "{out}");
    }

    #[test]
    fn what_the_spec_cannot_support_is_a_failure() {
        assert!(Verdict::Refused.is_failure());
        assert!(Verdict::Unspecified.is_failure());
        assert!(Verdict::Unexposed.is_failure());
    }

    #[test]
    fn report_mode_passes_whatever_happened() {
        // The mode a journey is *written* in: you write the walk, and the steps
        // the spec cannot support are the backlog rather than an error.
        for verdict in [Verdict::Refused, Verdict::Unspecified, Verdict::Unexposed] {
            assert!(passes(&[borrowing(verdict)], Strictness::Report), "{verdict:?}");
        }
    }

    #[test]
    fn strict_mode_fails_on_what_the_spec_cannot_support() {
        assert!(!passes(&[borrowing(Verdict::Unspecified)], Strictness::Strict));
        assert!(!passes(&[borrowing(Verdict::Refused)], Strictness::Strict));
        assert!(!passes(&[borrowing(Verdict::Unexposed)], Strictness::Strict));
    }

    #[test]
    fn strict_mode_passes_a_journey_that_only_could_not_be_decided() {
        assert!(passes(&[borrowing(Verdict::Undecided)], Strictness::Strict));
        assert!(passes(&[borrowing(Verdict::Specified)], Strictness::Strict));
    }

    #[test]
    fn nothing_to_walk_passes_either_way() {
        assert!(passes(&[], Strictness::Strict));
        assert!(passes(&[], Strictness::Report));
    }

    #[test]
    fn a_report_counts_the_steps_that_hold() {
        // Deliberately lopsided. Two of four counted either way round reads as
        // correct whichever verdict is being counted, and the number a person
        // acts on is how much of their journey the spec already supports.
        let result = walk(
            "J",
            vec![
                step(1, "one", vec![outcome(Verdict::Specified, "a", None)]),
                step(2, "two", vec![outcome(Verdict::Specified, "b", None)]),
                step(3, "three", vec![outcome(Verdict::Refused, "c", Some("no"))]),
            ],
            Vec::new(),
        );
        let text = render(&[result]);
        assert!(text.contains("2 of 3 steps hold"), "{text}");
    }

    #[test]
    fn a_report_shows_only_the_lines_that_did_not_hold() {
        // A journey of forty steps that works is one line. What a reader came
        // for is the four that did not.
        let result = walk(
            "J",
            vec![step(
                1,
                "one",
                vec![
                    outcome(Verdict::Specified, "the part that worked", None),
                    outcome(Verdict::Refused, "the part that did not", Some("because")),
                ],
            )],
            Vec::new(),
        );
        let text = render(&[result]);
        assert!(!text.contains("the part that worked"), "{text}");
        assert!(text.contains("the part that did not"), "{text}");
        assert!(text.contains("because"), "{text}");
    }

    #[test]
    fn a_report_leads_with_what_it_was_told_rather_than_shown() {
        // The guardrail. An agent can make any journey pass; it cannot make one
        // pass invisibly, and this is where that is enforced.
        let result = walk(
            "J",
            vec![step(1, "one", vec![outcome(Verdict::Specified, "a", None)])],
            vec!["ada.is_at_limit = false".to_owned()],
        );
        let text = render(&[result]);
        let stipulation = text.find("stipulated").expect("the stipulation is reported");
        let first_step = text.find("1.").expect("the step is reported");
        assert!(stipulation < first_step, "the stipulations come first:\n{text}");
    }

    #[test]
    fn a_long_step_title_is_shortened_rather_than_wrapped() {
        let long = "they do a thing and then another thing and then a third thing entirely";
        let result = walk(
            "J",
            vec![step(1, long, vec![outcome(Verdict::Specified, "a", None)])],
            Vec::new(),
        );
        let text = render(&[result]);
        assert!(text.contains('…'), "{text}");
        assert!(!text.contains(long), "{text}");
        // The verdict still lines up, which is the whole reason for shortening.
        assert!(text.contains("holds"), "{text}");
    }

    #[test]
    fn a_title_that_fits_is_left_exactly_as_written() {
        let result = walk(
            "J",
            vec![step(1, "they borrow it", vec![outcome(Verdict::Specified, "a", None)])],
            Vec::new(),
        );
        let text = render(&[result]);
        assert!(text.contains("they borrow it"), "{text}");
        assert!(!text.contains('…'), "{text}");
    }

    #[test]
    fn the_json_carries_every_verdict_and_the_line_it_is_about() {
        // What an agent iterates on. A report it cannot get a line number out
        // of is one it cannot act on.
        let result = walk(
            "J",
            vec![step(
                3,
                "they wait",
                vec![outcome(Verdict::Unspecified, "ada does X on S", Some("no surface"))],
            )],
            vec!["ada.x = 1".to_owned()],
        );
        let document = as_json(&[result]);
        assert_eq!(document[0]["journey"], "J");
        assert_eq!(document[0]["verdict"], "unspecified");
        // An object rather than a bare string, because a chain carries its
        // stipulations forward and a reader has to be able to tell what *this*
        // journey was told from what it walked in on.
        assert_eq!(document[0]["stipulated"][0]["said"], "ada.x = 1");
        assert_eq!(document[0]["stipulated"][0]["through"], serde_json::Value::Null);
        assert_eq!(document[0]["steps"][0]["number"], 3);
        assert_eq!(document[0]["steps"][0]["outcomes"][0]["line"], 7);
        assert_eq!(document[0]["steps"][0]["outcomes"][0]["verdict"], "unspecified");
        assert_eq!(document[0]["steps"][0]["outcomes"][0]["detail"], "no surface");
    }

    #[test]
    fn the_json_keeps_the_lines_that_held_too() {
        // Unlike the text, which is for reading. An agent checking off what it
        // has achieved needs the whole walk.
        let result = walk(
            "J",
            vec![step(1, "one", vec![outcome(Verdict::Specified, "a", None)])],
            Vec::new(),
        );
        let document = as_json(&[result]);
        assert_eq!(document[0]["steps"][0]["outcomes"].as_array().expect("an array").len(), 1);
        assert_eq!(document[0]["steps"][0]["outcomes"][0]["detail"], serde_json::Value::Null);
    }

    /// A use carries what its line asked for and why any of it was refused,
    /// beside what it handed over — so a use that handed over nothing because
    /// it was refused does not read, in the JSON, as a use that held.
    #[test]
    fn a_use_in_the_json_says_what_it_asked_for_and_why_it_was_refused() {
        let mut result = walk("J", vec![step(1, "they act", vec![])], Vec::new());
        let mut refused = ground(Verdict::Specified, 1, 1);
        refused.kept = false;
        refused.asked =
            vec![crate::run::Handed { from: "member".to_owned(), to: "ines".to_owned() }];
        refused.refused = vec!["`SignsUp` binds no `member` to hand over".to_owned()];
        result.ground = vec![refused];
        let document = as_json(&[result]);
        let used = &document[0]["uses"][0];
        assert_eq!(used["handed"], serde_json::json!([]), "{document:#}");
        assert_eq!(used["asked"], serde_json::json!([{ "from": "member", "to": "ines" }]));
        assert_eq!(
            used["refused"],
            serde_json::json!(["`SignsUp` binds no `member` to hand over"])
        );
    }
}
