//! The documents this command prints.
//!
//! `allium analyse specs/` prints one `{command, spec_file, diagnostics,
//! findings}` object per file, streamed rather than wrapped in an array. This
//! prints the same shape, one per `.journey` file, so a caller that already
//! reads allium's output reads this with the same code.
//!
//! Which half a thing goes in follows allium's own split. A **diagnostic** is
//! about the file — where it is wrong, with a line to point at. A **finding**
//! is about the system — free-form, tagged with a `type` and a `summary`. A
//! journey that will not parse is a diagnostic; a journey that walks is a
//! finding, and the steps it could not complete are diagnostics against the
//! lines that named them.

use inspect_journey::{Verdict, Walk};
use serde_json::{Value, json};

/// How loud a diagnostic is, in the words allium prints.
///
/// A step the spec cannot support is a **warning**, not an error: a journey is
/// written before the thing it demands, so a gap is the ordinary state of one
/// and calling it an error would make the ordinary state look broken. An
/// undecided step is **info** — it is a limit of this tool rather than
/// anything about the spec. Only a fault in the journey itself is an error: a
/// journey that could not be read, and a line that is **miswritten**.
#[must_use]
pub fn severity_of(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Miswritten => "error",
        Verdict::Refused | Verdict::Unspecified | Verdict::Unexposed => "warning",
        Verdict::Undecided | Verdict::Remark => "info",
        Verdict::Specified => "info",
    }
}

/// The document for one journey file.
#[must_use]
pub fn document(command: &str, file: &str, walks: &[Walk], error: Option<&str>) -> Value {
    let mut diagnostics = Vec::new();
    if let Some(message) = error {
        diagnostics.push(json!({
            "code": "allium.journey.unreadable",
            "location": { "file": file, "line": line_of(message), "col": 1 },
            "message": message,
            "severity": "error",
        }));
    }
    for walk in walks {
        // What the walk said outside every step — a refused `uses:` line, a
        // cast the spec cannot supply — first, because it sits above the
        // steps in the file. Without these a journey could read unspecified
        // with no diagnostic saying why.
        diagnostics.extend(walk.own_notes().filter_map(|note| diagnostic(file, walk, note)));
        // A journey this one stands on that did not hold, on the line that
        // named it: what went wrong inside it is said where it was written,
        // in its own file's document, and here is only where this file met it.
        diagnostics
            .extend(walk.ground.iter().filter_map(|ground| fell_through(file, walk, ground)));
        for step in &walk.steps {
            diagnostics.extend(
                step.outcomes.iter().chain(&step.asides).filter_map(|o| diagnostic(file, walk, o)),
            );
            // A decided answer that relied on a convention: no reason the
            // step fails, and never left unsaid.
            for assumed in &step.assumed {
                let what = assumed.expression.as_deref().unwrap_or("an answer in this step");
                diagnostics.push(json!({
                    "code": "allium.journey.assumed",
                    "location": { "file": file, "line": step.line, "col": 1 },
                    "message": format!(
                        "{}: `{what}` was decided by convention — {}",
                        walk.name, assumed.convention
                    ),
                    "severity": "info",
                }));
            }
        }
    }

    json!({
        "command": command,
        "spec_file": file,
        "diagnostics": diagnostics,
        "findings": walks.iter().map(finding).collect::<Vec<_>>(),
    })
}

/// A use or `after:` whose journey did not hold, as a diagnostic on its line.
///
/// Under the verdict it gives *this* journey ([`inspect_journey::beneath`]):
/// a ground written wrong is an error in its own file's document, and here
/// only the reason this one could not be decided.
fn fell_through(file: &str, walk: &Walk, ground: &inspect_journey::Ground) -> Option<Value> {
    if ground.verdict.holds() {
        return None;
    }
    let here = inspect_journey::beneath(ground.verdict);
    let line = if ground.kept {
        format!("after {}", ground.journey)
    } else if ground.asked.is_empty() {
        format!("uses {}", ground.journey)
    } else {
        let asked: Vec<String> =
            ground.asked.iter().map(|handed| format!("{} as {}", handed.from, handed.to)).collect();
        format!("uses {} with {}", ground.journey, asked.join(", "))
    };
    let steps = if ground.of == 1 { "step" } else { "steps" };
    let how = if ground.verdict == Verdict::Miswritten {
        format!(
            "is written wrong, so this could not be decided — fix `{}`'s journey file first",
            ground.journey
        )
    } else if ground.verdict == Verdict::Undecided && ground.written_wrong_below() {
        // Undecided only because of a typo further down: the same journey
        // file to go to, and not the spec's to answer for.
        "stands on a journey written wrong, so this could not be decided — fix that one first"
            .to_owned()
    } else {
        format!("came out {}", verdict_name(ground.verdict))
    };
    Some(json!({
        "code": code_of(here),
        "location": { "file": file, "line": ground.line, "col": 1 },
        "message": format!(
            "{}: `{line}` — `{}` {how}, {} of {} {steps} held",
            walk.name, ground.journey, ground.held, ground.of,
        ),
        "severity": severity_of(here),
    }))
}

/// One line of a walk as a diagnostic, or nothing for a line that held.
///
/// The one conversion for step outcomes, asides and the notes outside the
/// steps, so the three cannot come to disagree on what a verdict is called or
/// how loud it is. A note on no line points at the journey's own header, so a
/// diagnostic always has somewhere to point.
fn diagnostic(file: &str, walk: &Walk, outcome: &inspect_journey::Outcome) -> Option<Value> {
    if outcome.verdict == Verdict::Specified {
        return None;
    }
    let line = if outcome.line == 0 { walk.line } else { outcome.line };
    Some(json!({
        "code": code_of(outcome.verdict),
        "location": { "file": file, "line": line, "col": 1 },
        "message": message_of(&walk.name, outcome),
        "severity": severity_of(outcome.verdict),
    }))
}

/// One journey, as a finding.
///
/// `type` and `summary` beside type-specific evidence, which is the shape
/// every finding allium emits already has.
fn finding(walk: &Walk) -> Value {
    let holds = walk.steps.iter().filter(|step| step.verdict().holds()).count();
    let mut found = json!({
        "type": "journey",
        "summary": format!(
            "{}: {holds} of {} steps hold",
            walk.name,
            walk.steps.len(),
        ),
        "journey": walk.name,
        "line": walk.line,
        "verdict": verdict_name(walk.verdict()),
        "goal": walk.goal.join(" "),
        "ends": walk.ends.join(" "),
        "stipulated": walk.stipulated,
        "steps": walk.steps.iter().map(|step| json!({
            "number": step.number,
            "title": step.title,
            "verdict": verdict_name(step.verdict()),
            "outcomes": step.outcomes.iter().map(|outcome| json!({
                "line": outcome.line,
                "verdict": verdict_name(outcome.verdict),
                "about": outcome.about,
                "detail": outcome.detail,
            })).collect::<Vec<_>>(),
            "asides": step.asides.iter().map(|aside| json!({
                "line": aside.line,
                "verdict": verdict_name(aside.verdict),
                "about": aside.about,
                "detail": aside.detail,
            })).collect::<Vec<_>>(),
            "assumed": step.assumed.iter().map(|assumed| json!({
                "expression": assumed.expression,
                "convention": assumed.convention,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    });
    // The journeys a `uses:` line walked as setup, and how each came out —
    // only when there are any, so a set that never wrote one reads as it
    // always did.
    let uses: Vec<Value> = walk
        .ground
        .iter()
        .filter(|ground| !ground.kept)
        .map(|ground| {
            started(
                ground,
                json!({
                    "journey": ground.journey,
                    "line": ground.line,
                    "handed": ground.handed,
                    // What the line asked for, and why any of it was refused:
                    // a use that handed over nothing because it was refused
                    // must not read as a use that held.
                    "asked": ground.asked,
                    "refused": ground.refused,
                    "verdict": verdict_name(ground.verdict),
                    "held": ground.held,
                    "of": ground.of,
                }),
            )
        })
        .collect();
    if let Some(fields) = found.as_object_mut() {
        if !uses.is_empty() {
            fields.insert("uses".to_owned(), Value::Array(uses));
        }
        // The journey `after:` continues from, the same way — and with where
        // it started, which is the whole of what makes it safe to stand on.
        // Only when there is one, as with `uses`.
        if let Some(after) = walk.after() {
            let entry = json!({
                "journey": after.journey,
                "line": after.line,
                "verdict": verdict_name(after.verdict),
                "held": after.held,
                "of": after.of,
            });
            fields.insert("after".to_owned(), started(after, entry));
        }
    }
    found
}

/// A ground's entry, with what it started from only when it started from
/// something: a ground that holds because it was handed its position reads
/// like one the spec supports unless the position travels with it.
fn started(ground: &inspect_journey::Ground, mut entry: Value) -> Value {
    if !ground.given.is_empty()
        && let Some(fields) = entry.as_object_mut()
    {
        fields.insert("given".to_owned(), json!(ground.given));
    }
    entry
}

/// A dotted code, as allium spells its own.
fn code_of(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Specified => "allium.journey.holds",
        Verdict::Undecided => "allium.journey.undecided",
        Verdict::Refused => "allium.journey.refused",
        Verdict::Unspecified => "allium.journey.unspecified",
        Verdict::Miswritten => "allium.journey.miswritten",
        Verdict::Unexposed => "allium.journey.unexposed",
        Verdict::Remark => "allium.journey.remark",
    }
}

fn verdict_name(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Specified => "specified",
        Verdict::Undecided => "undecided",
        Verdict::Refused => "refused",
        Verdict::Unspecified => "unspecified",
        Verdict::Miswritten => "miswritten",
        Verdict::Unexposed => "unexposed",
        Verdict::Remark => "remark",
    }
}

/// What a reader is told about one line, in one sentence.
fn message_of(journey: &str, outcome: &inspect_journey::Outcome) -> String {
    let head = format!("{journey}: `{}`", outcome.about);
    match &outcome.detail {
        Some(detail) => format!("{head} — {detail}"),
        None => head,
    }
}

/// The line a parse error names, so the diagnostic can point at it.
///
/// The parser reports `line 12: expected …`, which is the only place the number
/// exists — it is prose by the time it reaches here.
fn line_of(message: &str) -> usize {
    message
        .split_once("line ")
        .and_then(|(_, rest)| rest.split(|c: char| !c.is_ascii_digit()).next())
        .and_then(|digits| digits.parse().ok())
        .unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk_of(name: &str, outcomes: Vec<(Verdict, &str)>) -> Walk {
        Walk {
            name: name.to_owned(),
            title: inspect_journey::title::readable(name),
            cast: Vec::new(),
            goal: vec!["they do the thing".to_owned()],
            ends: vec!["it is done".to_owned()],
            line: 4,
            stipulated: Vec::new(),
            inherited: Vec::new(),
            ground: Vec::new(),
            notes: Vec::new(),
            carried: Vec::new(),
            steps: vec![inspect_journey::Walked {
                number: 1,
                title: "they do it".to_owned(),
                line: 8,
                touched: Vec::new(),
                world: inspect_sim::World::new(),
                outcomes: outcomes
                    .into_iter()
                    .map(|(verdict, about)| inspect_journey::Outcome {
                        line: 9,
                        verdict,
                        about: about.to_owned(),
                        detail: Some("because".to_owned()),
                    })
                    .collect(),
                asides: Vec::new(),
                assumed: Vec::new(),
            }],
        }
    }

    fn ground(kept: bool) -> inspect_journey::Ground {
        inspect_journey::Ground {
            journey: "SignsUp".to_owned(),
            title: "Signs Up".to_owned(),
            verdict: Verdict::Specified,
            held: 1,
            of: 1,
            line: 2,
            kept,
            handed: if kept {
                Vec::new()
            } else {
                vec![inspect_journey::Handed { from: "user".to_owned(), to: "ines".to_owned() }]
            },
            asked: Vec::new(),
            refused: Vec::new(),
            given: Vec::new(),
            under: Vec::new(),
        }
    }

    /// Each `uses:` line, with what it handed over — and no `uses` key at all
    /// for a journey that only continues from another, so a set that never
    /// wrote one reads as it always did.
    #[test]
    fn a_finding_lists_its_uses_only_when_it_has_some() {
        let mut walk = walk_of("J", vec![(Verdict::Specified, "then x = 1")]);
        walk.ground = vec![ground(true), ground(false)];
        let found = finding(&walk);
        let uses = found["uses"].as_array().expect("listed");
        assert_eq!(uses.len(), 1, "{found:#}");
        assert_eq!(uses[0]["handed"][0]["to"], "ines");

        walk.ground = vec![ground(true)];
        assert!(finding(&walk).get("uses").is_none());
    }

    /// What a use started from travels with it, and a use that started from
    /// nothing carries no `given` key — the same as the report's JSON.
    #[test]
    fn a_use_says_what_it_started_from_only_when_it_started_from_something() {
        let mut walk = walk_of("J", vec![(Verdict::Specified, "then x = 1")]);
        let mut started = ground(false);
        started.given = vec![inspect_journey::Started {
            said: "user.name = \"someone\"".to_owned(),
            through: None,
            from_the_file: false,
        }];
        walk.ground = vec![started, ground(false)];
        let found = finding(&walk);
        assert_eq!(found["uses"][0]["given"][0]["said"], "user.name = \"someone\"", "{found:#}");
        assert!(found["uses"][1].get("given").is_none(), "{found:#}");
    }

    #[test]
    fn the_envelope_is_the_one_allium_prints() {
        // A caller that already reads `allium analyse` reads this with the same
        // code, which is the whole reason for the shape.
        let document = document("walk", "j.journey", &[], None);
        // The set, not the order: a JSON object has no order a reader can rely
        // on, and `jq` sorts them anyway.
        let mut keys: Vec<&str> =
            document.as_object().expect("an object").keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["command", "diagnostics", "findings", "spec_file"]);
        assert_eq!(document["command"], "walk");
        assert_eq!(document["spec_file"], "j.journey");
    }

    #[test]
    fn a_step_the_spec_cannot_support_is_a_warning_rather_than_an_error() {
        // A journey is written before the thing it demands, so a gap is the
        // ordinary state of one. Calling it an error makes ordinary progress
        // look like a broken build.
        assert_eq!(severity_of(Verdict::Unspecified), "warning");
        assert_eq!(severity_of(Verdict::Refused), "warning");
        assert_eq!(severity_of(Verdict::Unexposed), "warning");
    }

    #[test]
    fn a_journey_written_wrong_is_an_error_under_its_own_name() {
        // A fault in the journey file, as an unreadable one is, and not the
        // spec's backlog: a reader filtering for `unspecified` to see what the
        // spec still owes must not find journey typos in it.
        assert_eq!(severity_of(Verdict::Miswritten), "error");
        assert_eq!(code_of(Verdict::Miswritten), "allium.journey.miswritten");
        assert_eq!(verdict_name(Verdict::Miswritten), "miswritten");
    }

    #[test]
    fn a_step_nobody_could_decide_is_quieter_still() {
        // A limit of this tool rather than anything about the spec.
        assert_eq!(severity_of(Verdict::Undecided), "info");
    }

    #[test]
    fn only_an_unreadable_journey_is_an_error() {
        let document =
            document("walk", "j.journey", &[], Some("line 12: expected `<name>: <Type>`"));
        assert_eq!(document["diagnostics"][0]["severity"], "error");
        assert_eq!(document["diagnostics"][0]["location"]["line"], 12);
        assert_eq!(document["diagnostics"][0]["location"]["file"], "j.journey");
    }

    #[test]
    fn a_parse_error_with_no_line_still_points_somewhere() {
        let document = document("walk", "j.journey", &[], Some("something went wrong"));
        assert_eq!(document["diagnostics"][0]["location"]["line"], 1);
    }

    #[test]
    fn a_line_that_holds_produces_no_diagnostic() {
        // The report is read by somebody looking for what to do next. Every
        // passing line as a diagnostic buries the four that are not.
        let walks = [walk_of("J", vec![(Verdict::Specified, "then x = 1")])];
        assert_eq!(document("walk", "j.journey", &walks, None)["diagnostics"], json!([]));
    }

    #[test]
    fn a_line_that_does_not_hold_names_its_journey_and_quotes_itself() {
        let walks =
            [walk_of("ACopyGoesOut", vec![(Verdict::Unspecified, "ada does Nope on Desk")])];
        let document = document("walk", "j.journey", &walks, None);
        let message = document["diagnostics"][0]["message"].as_str().expect("a message");
        assert!(message.contains("ACopyGoesOut"), "{message}");
        assert!(message.contains("ada does Nope on Desk"), "{message}");
        assert!(message.contains("because"), "and why: {message}");
        assert_eq!(document["diagnostics"][0]["code"], "allium.journey.unspecified");
        assert_eq!(document["diagnostics"][0]["location"]["line"], 9);
    }

    #[test]
    fn every_journey_is_a_finding_whether_it_held_or_not() {
        // The diagnostics are what went wrong; the findings are what happened.
        // A caller checking off what it has achieved needs the whole walk.
        let walks = [
            walk_of("Held", vec![(Verdict::Specified, "then x = 1")]),
            walk_of("Gapped", vec![(Verdict::Unspecified, "ada does Nope on Desk")]),
        ];
        let document = document("walk", "j.journey", &walks, None);
        let findings = document["findings"].as_array().expect("an array");
        assert_eq!(findings.len(), 2);
        assert_eq!(findings[0]["type"], "journey");
        assert_eq!(findings[0]["verdict"], "specified");
        assert_eq!(findings[1]["verdict"], "unspecified");
        assert!(
            findings[0]["summary"].as_str().is_some_and(|s| s.contains("1 of 1 steps hold")),
            "{}",
            findings[0]["summary"]
        );
    }

    #[test]
    fn a_finding_carries_what_the_journey_was_for() {
        // A list of verdicts with the intent stripped off cannot be read
        // against anything.
        let walks = [walk_of("J", vec![(Verdict::Specified, "then x = 1")])];
        let finding = &document("walk", "j.journey", &walks, None)["findings"][0];
        assert_eq!(finding["goal"], "they do the thing");
        assert_eq!(finding["ends"], "it is done");
        assert_eq!(finding["line"], 4);
    }

    /// What a step assumed is a diagnostic at the step's line, at `info`:
    /// a reader of the document is told, and the step still holds.
    #[test]
    fn an_assumption_is_an_info_diagnostic_at_its_step() {
        let mut walk = walk_of("J", vec![(Verdict::Specified, "after 1.day")]);
        walk.steps[0].assumed = vec![inspect_sim::Assumption {
            convention: "taken at 30 days".to_owned(),
            expression: Some("Plan.term < 365.days".to_owned()),
            span: None,
        }];
        let document = document("walk", "j.journey", &[walk], None);
        let diagnostic = &document["diagnostics"][0];
        assert_eq!(diagnostic["code"], "allium.journey.assumed");
        assert_eq!(diagnostic["severity"], "info");
        assert_eq!(diagnostic["location"]["line"], 8);
        let message = diagnostic["message"].as_str().expect("a message");
        assert!(message.contains("`Plan.term < 365.days`"), "{message}");
        assert!(message.contains("taken at 30 days"), "{message}");
        assert_eq!(document["findings"][0]["verdict"], "specified");
        assert_eq!(
            document["findings"][0]["steps"][0]["assumed"][0]["expression"],
            "Plan.term < 365.days"
        );
    }

    fn note(line: usize, about: &str, detail: &str) -> inspect_journey::Outcome {
        inspect_journey::Outcome {
            line,
            verdict: Verdict::Unspecified,
            about: about.to_owned(),
            detail: Some(detail.to_owned()),
        }
    }

    /// A fault outside every step — a refused `uses:` line, a cast member the
    /// spec cannot supply — is a diagnostic at its own line, saying why.
    /// Without it a CI job reading the document saw an unspecified journey and
    /// no reason for it.
    #[test]
    fn a_note_outside_the_steps_is_a_diagnostic_at_its_line() {
        let mut walk = walk_of("J", vec![(Verdict::Specified, "then x = 1")]);
        walk.notes = vec![
            note(2, "uses SignsUp", "`SignsUp` binds no `member` to hand over"),
            note(3, "cast ada: Ghost", "the spec has no entity `Ghost`"),
        ];
        let document = document("walk", "j.journey", &[walk], None);
        let diagnostics = document["diagnostics"].as_array().expect("an array");
        assert_eq!(diagnostics.len(), 2, "{document:#}");
        assert_eq!(diagnostics[0]["code"], "allium.journey.unspecified");
        assert_eq!(diagnostics[0]["severity"], "warning");
        assert_eq!(diagnostics[0]["location"]["line"], 2);
        assert_eq!(diagnostics[0]["location"]["file"], "j.journey");
        assert_eq!(
            diagnostics[0]["message"],
            "J: `uses SignsUp` — `SignsUp` binds no `member` to hand over"
        );
        assert_eq!(diagnostics[1]["location"]["line"], 3);
        assert_eq!(
            diagnostics[1]["message"],
            "J: `cast ada: Ghost` — the spec has no entity `Ghost`"
        );
    }

    /// A note on no line still has to point somewhere, and the journey's own
    /// header is the line it belongs to.
    #[test]
    fn a_note_on_no_line_points_at_its_journey() {
        let mut walk = walk_of("J", Vec::new());
        walk.notes = vec![note(0, "after Nope", "no journey called `Nope` was read")];
        let document = document("walk", "j.journey", &[walk], None);
        assert_eq!(document["diagnostics"][0]["location"]["line"], 4, "{document:#}");
    }

    /// The diagnostics are already sorted by where in the file they are, so a
    /// note above the steps comes before them, as it does in the file.
    #[test]
    fn notes_come_before_the_steps_they_sit_above() {
        let mut walk = walk_of("J", vec![(Verdict::Unspecified, "ada does Nope on Desk")]);
        walk.notes = vec![note(2, "uses SignsUp", "refused")];
        let document = document("walk", "j.journey", &[walk], None);
        let lines: Vec<&Value> = document["diagnostics"]
            .as_array()
            .expect("an array")
            .iter()
            .map(|d| &d["location"]["line"])
            .collect();
        assert_eq!(lines, [&json!(2), &json!(9)]);
    }

    /// The CLI's `uses` rows carry what the line asked for and why it was
    /// refused, as the library's report does.
    #[test]
    fn a_use_says_what_it_asked_for_and_why_it_was_refused() {
        let mut walk = walk_of("J", vec![(Verdict::Specified, "then x = 1")]);
        let mut refused = ground(false);
        refused.handed = Vec::new();
        refused.asked =
            vec![inspect_journey::Handed { from: "member".to_owned(), to: "ines".to_owned() }];
        refused.refused = vec!["`SignsUp` binds no `member` to hand over".to_owned()];
        walk.ground = vec![refused];
        let found = finding(&walk);
        let used = &found["uses"][0];
        assert_eq!(used["handed"], json!([]), "{found:#}");
        assert_eq!(used["asked"], json!([{ "from": "member", "to": "ines" }]));
        assert_eq!(used["refused"], json!(["`SignsUp` binds no `member` to hand over"]));
    }

    /// What a journey this one stands on said is on that journey's lines, and
    /// maybe in another file: none of it is a diagnostic in this one. Line 18
    /// here is past the end of the file it would have been pinned to.
    #[test]
    fn a_used_journeys_notes_are_not_pinned_to_this_file() {
        let mut walk = walk_of("Consumer", vec![(Verdict::Specified, "then x = 1")]);
        let carried = note(18, "uses Missing", "no journey called `Missing` was read");
        walk.notes =
            vec![note(3, "cast ada: Ghost", "the spec has no entity `Ghost`"), carried.clone()];
        walk.carried = vec![carried];
        let document = document("walk", "a.journey", &[walk], None);
        let lines: Vec<&Value> = document["diagnostics"]
            .as_array()
            .expect("an array")
            .iter()
            .map(|d| &d["location"]["line"])
            .collect();
        assert_eq!(lines, [&json!(3)], "{document:#}");
    }

    /// A note said here and the same note carried up from below are two notes:
    /// taking the carried one out leaves this journey's.
    #[test]
    fn a_note_said_here_and_below_is_still_said_here() {
        let mut walk = walk_of("J", vec![(Verdict::Specified, "then x = 1")]);
        let said = note(2, "uses Gone", "no journey called `Gone` was read");
        walk.notes = vec![said.clone(), said.clone()];
        walk.carried = vec![said];
        let document = document("walk", "j.journey", &[walk], None);
        assert_eq!(document["diagnostics"].as_array().map(Vec::len), Some(1), "{document:#}");
    }

    /// A use that did not hold is said on the line that named it, in this
    /// file, with how it came out — the one place this file met it.
    #[test]
    fn a_use_that_did_not_hold_is_a_diagnostic_on_its_line() {
        let mut walk = walk_of("J", vec![(Verdict::Specified, "then x = 1")]);
        let mut fell = ground(false);
        fell.verdict = Verdict::Unspecified;
        fell.held = 1;
        fell.of = 2;
        fell.asked =
            vec![inspect_journey::Handed { from: "user".to_owned(), to: "ines".to_owned() }];
        let mut after = ground(true);
        after.line = 1;
        after.verdict = Verdict::Undecided;
        walk.ground = vec![after, fell, ground(false)];
        let document = document("walk", "j.journey", &[walk], None);
        let diagnostics = document["diagnostics"].as_array().expect("an array");
        assert_eq!(diagnostics.len(), 2, "only the two that did not hold: {document:#}");
        assert_eq!(diagnostics[0]["location"]["line"], 1);
        assert_eq!(diagnostics[0]["severity"], "info");
        assert_eq!(diagnostics[0]["code"], "allium.journey.undecided");
        assert_eq!(
            diagnostics[0]["message"],
            "J: `after SignsUp` — `SignsUp` came out undecided, 1 of 1 step held"
        );
        assert_eq!(diagnostics[1]["location"]["line"], 2);
        assert_eq!(diagnostics[1]["severity"], "warning");
        assert_eq!(
            diagnostics[1]["message"],
            "J: `uses SignsUp with user as ines` — `SignsUp` came out unspecified, 1 of 2 steps held"
        );
    }

    /// The `after:` a journey continues from is in its finding, with where it
    /// started — not only the `uses:` lines — and absent when there is none.
    #[test]
    fn an_after_is_in_the_finding_with_what_it_started_from() {
        let mut walk = walk_of("J", vec![(Verdict::Specified, "then x = 1")]);
        assert!(finding(&walk).get("after").is_none());
        let mut after = ground(true);
        after.given = vec![inspect_journey::Started {
            said: "user.name = \"someone\"".to_owned(),
            through: None,
            from_the_file: false,
        }];
        walk.ground = vec![after];
        let found = finding(&walk);
        assert_eq!(found["after"]["journey"], "SignsUp", "{found:#}");
        assert_eq!(found["after"]["verdict"], "specified");
        assert_eq!(found["after"]["held"], 1);
        assert_eq!(found["after"]["given"][0]["said"], "user.name = \"someone\"");
        assert!(found.get("uses").is_none(), "an after is not a use: {found:#}");
        walk.ground[0].given = Vec::new();
        assert!(finding(&walk)["after"].get("given").is_none());
    }

    /// Undecided only because a journey under it is written wrong: said as the
    /// journey file's to fix, not as the spec coming out undecided.
    #[test]
    fn a_ground_undecided_by_a_journey_written_wrong_under_it_says_so() {
        let mut walk = walk_of("J", vec![(Verdict::Specified, "then x = 1")]);
        let mut wrong = ground(true);
        wrong.verdict = Verdict::Miswritten;
        let mut middle = ground(true);
        middle.verdict = Verdict::Undecided;
        middle.under = vec![wrong];
        walk.ground = vec![middle];
        let document = document("walk", "j.journey", &[walk], None);
        let said = &document["diagnostics"][0];
        assert_eq!(said["severity"], "info", "{document:#}");
        assert_eq!(
            said["message"],
            "J: `after SignsUp` — `SignsUp` stands on a journey written wrong, so this could not \
             be decided — fix that one first, 1 of 1 step held"
        );
    }

    /// A use that handed nothing over is named as written: `uses X`.
    #[test]
    fn a_bare_use_that_did_not_hold_is_named_as_written() {
        let mut walk = walk_of("J", vec![(Verdict::Specified, "then x = 1")]);
        let mut fell = ground(false);
        fell.verdict = Verdict::Unspecified;
        walk.ground = vec![fell];
        let document = document("walk", "j.journey", &[walk], None);
        assert_eq!(
            document["diagnostics"][0]["message"],
            "J: `uses SignsUp` — `SignsUp` came out unspecified, 1 of 1 step held"
        );
    }
}
