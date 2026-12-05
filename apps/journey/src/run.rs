//! Answering for each journey file, behind the same seam as everything else.
//!
//! The runner is a parameter and the output is a writer, so what this does can
//! be driven from a test with recorded CLI output and no `allium` installed —
//! which is the arrangement the rest of this repository already uses, and the
//! reason its ingestion tests take milliseconds.
//!
//! Nothing here reaches the process or the terminal by itself. `main` supplies
//! both.

use std::{collections::BTreeMap, io::Write, path::Path};

use inspect_journey::{Strictness, Verdict, Walk, journey::Journey};
use inspect_model::{
    AlliumRunner, FileReader, Ingestion, Program, SourceReader, SpecGraph, ingest, module_name,
};
use inspect_sim::step::Sources;

use crate::{
    args::{Command, Run},
    emit,
    resolve::Found,
};

/// Nothing to say.
pub const CLEAN: u8 = 0;
/// Something was reported.
pub const REPORTED: u8 = 1;
/// Nothing to read: no paths, or none that resolved.
pub const UNUSABLE: u8 = 2;

/// Ingest the specs, then answer for each journey file in turn.
///
/// # Errors
///
/// Returns a message when the spec set cannot be ingested or the report cannot
/// be serialised.
pub fn all<R: AlliumRunner, W: Write>(
    runner: &R,
    command: &Command,
    run: &Run,
    found: &Found,
    out: &mut W,
) -> Result<u8, String> {
    let Ingestion { graph, program } =
        ingest(runner, &FileReader, &found.specs).map_err(|error| error.to_string())?;
    let sources = read_sources(&found.specs);

    // Exactly one subcommand walks. Anything else answers from the graph alone.
    let walking = matches!(command, Command::Walk(_));

    // Every journey file is read before any of them is walked, because a
    // journey may continue from one in another file — `arriving` into
    // `ordinary` into `losing` is a life, and a life does not stop at a file
    // boundary. The documents are still emitted one file at a time, which is
    // what `allium analyse specs/` does and what a Makefile expects.
    let read: Vec<(Vec<Journey>, Option<String>)> =
        found.journeys.iter().map(|file| contents(file)).collect();
    let everything: Vec<Journey> =
        read.iter().flat_map(|(journeys, _)| journeys.iter().cloned()).collect();

    let mut worst = CLEAN;
    for (file, (journeys, error)) in found.journeys.iter().zip(&read) {
        let name = file.to_string_lossy().into_owned();
        let against = Against {
            everything: &everything,
            graph: &graph,
            program: &program,
            sources: &sources,
        };
        let (walks, error) = (walked(walking, journeys, &against), error.clone());

        let written = if run.text {
            text_report(&name, &walks, error.as_deref())
        } else {
            let document = emit::document(command.as_str(), &name, &walks, error.as_deref());
            format!(
                "{}\n",
                serde_json::to_string_pretty(&document)
                    .map_err(|error| format!("could not serialise the report: {error}"))?
            )
        };
        out.write_all(written.as_bytes()).map_err(|error| format!("could not write: {error}"))?;
        worst = worst.max(code_for(&walks, error.is_some(), run.report));
    }
    Ok(worst)
}

/// One journey file: its walks, or why it could not be read.
///
/// Takes whether to walk rather than the whole subcommand. `evidence` never
/// reaches here — it asks what a run *showed*, not what the spec permits — and
/// a match over every subcommand would need an arm for it that could only be a
/// guess about a case that cannot arrive.
fn contents(file: &Path) -> (Vec<Journey>, Option<String>) {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) => return (Vec::new(), Some(format!("could not be read: {error}"))),
    };
    match inspect_journey::parse(&text) {
        Ok(journeys) => (journeys, None),
        Err(error) => (Vec::new(), Some(error.to_string())),
    }
}

/// One file's journeys, walked or checked.
///
/// Takes whether to walk rather than the whole subcommand. `evidence` never
/// reaches here — it asks what a run *showed*, not what the spec permits — and
/// a match over every subcommand would need an arm for it that could only be a
/// guess about a case that cannot arrive.
fn walked(walking: bool, journeys: &[Journey], against: &Against<'_>) -> Vec<Walk> {
    let Against { everything, graph, program, sources } = *against;
    journeys
        .iter()
        .map(|journey| {
            if walking {
                inspect_journey::walk(journey, everything, graph, program, sources)
            } else {
                // Static only: what can be answered from the graph, without a
                // world. The checker's notes become the outcomes, so the
                // document has the same shape either way and a caller reads one
                // parser.
                statically(journey, everything, graph, program)
            }
        })
        .collect()
}

/// What every journey is answered against, gathered so the call reads.
struct Against<'a> {
    /// Every journey that was read, because one may continue from another.
    everything: &'a [Journey],
    graph: &'a SpecGraph,
    program: &'a Program,
    sources: &'a Sources,
}

/// A journey checked against the graph and not run.
fn statically(
    journey: &inspect_journey::Journey,
    everything: &[Journey],
    graph: &SpecGraph,
    program: &Program,
) -> Walk {
    let notes = inspect_journey::check(journey, everything, graph, program);
    let steps = journey
        .steps
        .iter()
        .map(|step| {
            let lines: Vec<usize> =
                step.clauses.iter().map(inspect_journey::Clause::line).collect();
            let as_outcome = |note: &inspect_journey::Note| inspect_journey::Outcome {
                line: note.line,
                verdict: note.verdict,
                about: note.message.clone(),
                detail: None,
            };
            let (asides, outcomes): (Vec<_>, Vec<_>) = notes
                .iter()
                .filter(|note| lines.contains(&note.line))
                .partition(|note| note.verdict == Verdict::Remark);
            // A remark is an aside, as it is in the walk: worth reading, and
            // no part of whether the step holds.
            inspect_journey::Walked {
                number: step.number,
                title: step.title.clone(),
                line: step.line,
                touched: Vec::new(),
                world: inspect_sim::World::new(),
                outcomes: outcomes.into_iter().map(as_outcome).collect(),
                asides: asides.into_iter().map(as_outcome).collect(),
                // Nothing is evaluated without a walk, so nothing is assumed.
                assumed: Vec::new(),
            }
        })
        .collect();
    Walk {
        name: journey.name.clone(),
        title: inspect_journey::title::readable(&journey.name),
        cast: Vec::new(),
        goal: journey.goal.clone(),
        ends: journey.ends.clone(),
        line: journey.line,
        steps,
        stipulated: Vec::new(),
        // `check` never lays a world out and never stands on another journey,
        // so there is nothing here to report either.
        ground: Vec::new(),
        // `check` answers from the graph and never lays a world out, so there
        // is nothing inherited to report — the question it asks is about names
        // the spec declares, not about the world they would be in.
        inherited: Vec::new(),
        // The same notes the walk carries. Without them `check` reported a
        // cast the spec cannot supply as specified, with no diagnostics and
        // exit 0 — the one answer this tool must never give.
        notes: inspect_journey::notes_outside_steps(journey, &notes),
        carried: Vec::new(),
    }
}

/// The exit code one file earns.
#[must_use]
pub fn code_for(walks: &[Walk], unreadable: bool, report: bool) -> u8 {
    if unreadable {
        // A fault in the journey rather than a gap in the spec, so `--report`
        // does not excuse it: there is nothing to report *from*.
        return REPORTED;
    }
    // The library owns what counts as a failure, and it is the same question
    // `allium-inspect --check --strict` asks. This used to fail on anything
    // that was not `Specified`, which made *undecided* a build failure in one
    // binary and not the other — and undecided is the ordinary state of a
    // journey touching a derived value, so the strict gate here failed on
    // journeys the other tool passed.
    let strictness = if report { Strictness::Report } else { Strictness::Strict };
    if inspect_journey::passes(walks, strictness) { CLEAN } else { REPORTED }
}

/// The text report, for a person rather than for a pipe.
fn text_report(file: &str, walks: &[Walk], error: Option<&str>) -> String {
    match error {
        Some(message) => format!("{file}\n  could not be read — {message}\n"),
        None => format!("{file}\n{}", inspect_journey::render(walks)),
    }
}

/// Each spec's text, which the simulator quotes from when it cannot decide.
fn read_sources(paths: &[std::path::PathBuf]) -> Sources {
    let mut sources: Sources = BTreeMap::new();
    for path in paths {
        if let Ok(text) = FileReader.read(path) {
            sources.insert(module_name(path), text);
        }
    }
    sources
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use inspect_model::{Command as CliCommand, runner::MapRunner};

    use super::*;
    use crate::args::Run as Options;

    fn fixtures() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/inspect-model/tests/fixtures")
    }

    fn journeys() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/inspect-journey/tests/fixtures")
    }

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path)
            .unwrap_or_else(|error| panic!("fixture {} is readable: {error}", path.display()))
    }

    /// The two commands allium still has to be run for, replayed.
    ///
    /// The whole point of the seam: this drives the command end to end with no
    /// `allium` on PATH, in milliseconds, against the same recordings every
    /// other test in the repository uses.
    fn recorded() -> (MapRunner, Vec<PathBuf>) {
        recorded_of(&["catalogue", "lending"])
    }

    /// The same, for `modules`.
    fn recorded_of(modules: &[&str]) -> (MapRunner, Vec<PathBuf>) {
        let root = fixtures();
        let mut runner = MapRunner::new(read(&root.join("cli/VERSION")).trim());
        let mut specs = Vec::new();
        for module in modules {
            let path = root.join(format!("specs/{module}.allium"));
            for command in CliCommand::ALL {
                let document = read(&root.join(format!("cli/{module}.{command}.json")));
                runner =
                    runner.with(command, &path, serde_json::from_str(&document).expect("JSON"));
            }
            specs.push(path);
        }
        (runner, specs)
    }

    fn options(report: bool, text: bool) -> Options {
        Options { paths: Vec::new(), report, text, allium: PathBuf::from("not-on-path") }
    }

    /// Run `command` over one journey file, returning what it printed and the
    /// code it earned.
    fn run_over(command: &Command, journey: &str, report: bool, text: bool) -> (String, u8) {
        let (runner, specs) = recorded();
        let found = Found { specs, journeys: vec![journeys().join(journey)] };
        let mut out = Vec::new();
        let code = all(&runner, command, &options(report, text), &found, &mut out)
            .unwrap_or_else(|error| panic!("{error}"));
        (String::from_utf8(out).expect("UTF-8"), code)
    }

    fn walk_command() -> Command {
        Command::Walk(options(false, false))
    }

    fn check_command() -> Command {
        Command::Check(options(false, false))
    }

    #[test]
    fn a_journey_the_spec_supports_end_to_end_says_nothing_and_exits_clean() {
        // The whole contract in one case: exit 0 means there is nothing to do.
        let (printed, code) = run_over(&walk_command(), "reservations.journey", false, false);
        assert_eq!(code, CLEAN, "{printed}");
        let document: serde_json::Value = serde_json::from_str(&printed).expect("JSON");
        assert_eq!(document["diagnostics"].as_array().expect("an array").len(), 0);
        assert_eq!(document["findings"][0]["verdict"], "specified");
    }

    #[test]
    fn a_journey_with_a_gap_is_reported_and_exits_one() {
        let (printed, code) = run_over(&walk_command(), "forms.journey", false, false);
        assert_eq!(code, REPORTED);
        let document: serde_json::Value = serde_json::from_str(&printed).expect("JSON");
        assert!(!document["diagnostics"].as_array().expect("an array").is_empty());
    }

    #[test]
    fn report_mode_prints_the_same_thing_and_exits_clean() {
        // The mode a journey is *written* in. What it changes is the exit
        // code and nothing else — a gate that hid the gaps as well would be
        // useless for the loop it exists to serve.
        let (loud, _) = run_over(&walk_command(), "forms.journey", false, false);
        let (quiet, code) = run_over(&walk_command(), "forms.journey", true, false);
        assert_eq!(code, CLEAN);
        assert_eq!(loud, quiet);
    }

    #[test]
    fn one_document_is_printed_for_each_journey_file() {
        // Streamed rather than wrapped in an array, which is what
        // `allium analyse specs/` prints.
        let (runner, specs) = recorded();
        let found = Found {
            specs,
            journeys: vec![
                journeys().join("loss.journey"),
                journeys().join("reservations.journey"),
            ],
        };
        let mut out = Vec::new();
        all(&runner, &walk_command(), &options(false, false), &found, &mut out).expect("runs");
        let printed = String::from_utf8(out).expect("UTF-8");
        let documents: Vec<serde_json::Value> = serde_json::Deserializer::from_str(&printed)
            .into_iter::<serde_json::Value>()
            .map(|document| document.expect("JSON"))
            .collect();
        assert_eq!(documents.len(), 2);
        assert!(documents[0]["spec_file"].as_str().is_some_and(|f| f.ends_with("loss.journey")));
        assert_eq!(documents[0]["command"], "walk");
    }

    #[test]
    fn check_answers_without_running_anything() {
        // The static half. It reports something different from a walk on the
        // same file — the walk finds what the world could not settle, and this
        // finds only what the graph does not have.
        let (printed, code) = run_over(&check_command(), "undecided.journey", false, false);
        let document: serde_json::Value = serde_json::from_str(&printed).expect("JSON");
        assert_eq!(document["command"], "check");
        assert_eq!(code, CLEAN, "the graph has everything this journey names");

        let (walked, walk_code) = run_over(&walk_command(), "undecided.journey", false, false);
        assert_ne!(printed, walked, "the two commands say different things");

        // And both exit clean, because *undecided* is not a failure. This
        // binary used to fail on it while `allium-inspect --check --strict`
        // passed, which made a build gate depend on which of the two you ran.
        // A real spec has fields nobody has stated, so a gate that failed
        // there would fail on every journey that leaves one unsaid.
        assert_eq!(walk_code, CLEAN, "a world that could not settle it is not a refusal");
    }

    /// Issue #12, option 2, end to end: `check` says up front what the walk
    /// would find, on the act's line, as a remark — `info`, and no failure,
    /// because whether the emission is reached is the walk's to say.
    #[test]
    fn check_remarks_on_an_act_that_sets_off_an_emission_no_listener_can_bind() {
        let (runner, specs) = recorded_of(&["chains", "relay"]);
        let found = Found { specs, journeys: vec![journeys().join("chains.journey")] };
        let mut out = Vec::new();
        let code = all(&runner, &check_command(), &options(false, false), &found, &mut out)
            .unwrap_or_else(|error| panic!("{error}"));
        let document: serde_json::Value =
            serde_json::from_slice(&out).unwrap_or_else(|error| panic!("JSON: {error}"));
        let diagnostics = document["diagnostics"].as_array().cloned().unwrap_or_default();
        let codes: Vec<&str> =
            diagnostics.iter().filter_map(|diagnostic| diagnostic["code"].as_str()).collect();
        assert_eq!(codes, ["allium.journey.remark", "allium.journey.remark"], "{document:#}");
        assert!(diagnostics.iter().all(|diagnostic| diagnostic["severity"] == "info"));
        let message = diagnostics[0]["message"].as_str().unwrap_or_default();
        assert!(
            message.contains(
                "`Publish` emits `Published(item: doc)` without binding `doc` for `MarkSeen`"
            ),
            "{message}"
        );
        assert!(message.contains("chains.allium:37)"), "where the emission is: {message}");
        assert_eq!(code, CLEAN, "a remark is worth reading and is not a failure");
        // And the step it sits on still holds: every line of it is supported,
        // and the remark is conditional on a world `check` does not have.
        assert_eq!(
            document["findings"][0]["summary"], "ChainedByName: 1 of 1 steps hold",
            "{document:#}"
        );
    }

    #[test]
    fn a_journey_the_spec_refuses_still_fails_the_strict_gate() {
        // The other side of the line above, so "undecided passes" cannot
        // quietly become "everything passes". `forms.journey` exercises every
        // assertion form against a world that does not satisfy all of them, so
        // it walks to `refused` — the spec doing something other than what
        // somebody said it would, which is what strict mode is for.
        let (_, code) = run_over(&walk_command(), "forms.journey", false, false);
        assert_eq!(code, REPORTED, "refused is still a failure");
    }

    #[test]
    fn a_journey_that_cannot_be_read_is_an_error_that_report_mode_does_not_excuse() {
        // A fault in the journey rather than a gap in the spec: there is
        // nothing to report *from*.
        let (runner, specs) = recorded();
        let missing = journeys().join("no-such-file.journey");
        let found = Found { specs, journeys: vec![missing] };
        for report in [false, true] {
            let mut out = Vec::new();
            let code = all(&runner, &walk_command(), &options(report, false), &found, &mut out)
                .expect("runs");
            assert_eq!(code, REPORTED, "report={report}");
            let document: serde_json::Value =
                serde_json::from_str(&String::from_utf8(out).expect("UTF-8")).expect("JSON");
            assert_eq!(document["diagnostics"][0]["severity"], "error");
        }
    }

    #[test]
    fn the_text_report_is_for_a_person_and_names_the_file() {
        let (printed, _) = run_over(&walk_command(), "forms.journey", false, true);
        assert!(printed.contains("forms.journey"), "{printed}");
        assert!(printed.contains("steps hold"), "{printed}");
        // Not JSON — checked by parsing rather than by looking for a brace,
        // because a report can legitimately contain one: `Reservations is {}`.
        assert!(
            serde_json::from_str::<serde_json::Value>(&printed).is_err(),
            "and is not JSON: {printed}"
        );
    }

    #[test]
    fn the_worst_file_decides_the_exit_code() {
        // One holding journey beside one with a gap is not a clean run: a gate
        // that reported the last file rather than the worst would pass
        // whenever the gaps happened to come first.
        let (runner, specs) = recorded();
        let found = Found {
            specs,
            journeys: vec![
                journeys().join("forms.journey"),
                journeys().join("reservations.journey"),
            ],
        };
        let mut out = Vec::new();
        let code =
            all(&runner, &walk_command(), &options(false, false), &found, &mut out).expect("runs");
        assert_eq!(code, REPORTED);
    }

    #[test]
    fn an_undecided_step_quotes_the_sub_expression_from_the_spec_text() {
        // The only thing the spec *text* is carried for. "`Copy#1` has no
        // `status` set" says what is missing; it does not say which clause
        // asked, and a rule with four preconditions has four candidates. The
        // quote comes from the source, so without it the reader is told half.
        let (printed, _) = run_over(&walk_command(), "undecided.journey", false, false);
        let document: serde_json::Value = serde_json::from_str(&printed).expect("JSON");
        let message = document["diagnostics"][0]["message"].as_str().expect("a message");
        assert!(message.contains("in `copy.status`"), "{message}");
    }

    #[test]
    fn a_refusal_is_reported_in_the_specs_own_words() {
        // Which is the only thing the spec *text* is carried for. `BorrowCopy`
        // requires the copy to be available, and a journey that borrows a lost
        // one is not a bug in the journey — it is the specification saying no,
        // and it should say so in the words the author wrote. Without the
        // sources the clause has nothing to quote and the reader is told only
        // that something was refused.
        let dir = std::env::temp_dir().join(format!("allium-journey-quote-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a temp directory");
        let file = dir.join("refused.journey");
        std::fs::write(
            &file,
            "journey SomeoneBorrowsOneNobodyCanFind {
    cast:
        ada:  Member
        copy: catalogue/Copy
    given:
        ada.is_at_limit = false
        copy.status = lost
    1. they try to borrow it
        ada does MemberBorrows(ada, copy) on MemberShelf
}
",
        )
        .expect("the journey is writable");

        let (runner, specs) = recorded();
        let found = Found { specs, journeys: vec![file] };
        let mut out = Vec::new();
        let code =
            all(&runner, &walk_command(), &options(false, false), &found, &mut out).expect("runs");
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(code, REPORTED);
        let printed = String::from_utf8(out).expect("UTF-8");
        let document: serde_json::Value = serde_json::from_str(&printed).expect("JSON");
        let message = document["diagnostics"][0]["message"].as_str().expect("a message");
        assert!(message.contains("copy.status = available"), "{message}");
    }

    /// A journey written wrong is a fault in the journey, as one that will not
    /// parse is: an error, under its own code, and not excused by `--report`
    /// — which excuses the spec's backlog, and this is not part of it.
    #[test]
    fn a_journey_written_wrong_is_an_error_that_report_mode_does_not_excuse() {
        let dir =
            std::env::temp_dir().join(format!("allium-journey-miswritten-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a temp directory");
        let file = dir.join("ghost.journey");
        std::fs::write(
            &file,
            "journey Ghost {
    cast:
        ada:  Member
        copy: catalogue/Copy
    1. somebody borrows
        bob does MemberBorrows(ada, copy) on MemberShelf
}
",
        )
        .expect("the journey is writable");

        let (runner, specs) = recorded();
        let found = Found { specs, journeys: vec![file] };
        for command in [walk_command(), check_command()] {
            for report in [false, true] {
                let mut out = Vec::new();
                let code = all(&runner, &command, &options(report, false), &found, &mut out)
                    .expect("runs");
                let document: serde_json::Value =
                    serde_json::from_slice(&out).unwrap_or_else(|error| panic!("JSON: {error}"));
                let at = format!("{} report={report}", command.as_str());
                assert_eq!(code, REPORTED, "{at}: {document:#}");
                let diagnostic = &document["diagnostics"][0];
                assert_eq!(diagnostic["code"], "allium.journey.miswritten", "{at}: {document:#}");
                assert_eq!(diagnostic["severity"], "error", "{at}");
                assert_eq!(document["findings"][0]["verdict"], "miswritten", "{at}");
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The journey files in `files`, in a directory of their own, run under
    /// `command`: each file's document and the exit code of the whole run.
    fn run_files(
        tag: &str,
        files: &[(&str, &str)],
        command: &Command,
        report: bool,
    ) -> (Vec<serde_json::Value>, u8) {
        let dir = std::env::temp_dir()
            .join(format!("allium-journey-{tag}-{}-{report}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a temp directory");
        let journeys: Vec<PathBuf> = files
            .iter()
            .map(|(name, text)| {
                let file = dir.join(name);
                std::fs::write(&file, text).expect("the journey is writable");
                file
            })
            .collect();
        let (runner, specs) = recorded();
        let found = Found { specs, journeys };
        let mut out = Vec::new();
        let code = all(&runner, command, &options(report, false), &found, &mut out).expect("runs");
        let _ = std::fs::remove_dir_all(&dir);
        let documents = serde_json::Deserializer::from_slice(&out)
            .into_iter::<serde_json::Value>()
            .map(|document| document.unwrap_or_else(|error| panic!("JSON: {error}")))
            .collect();
        (documents, code)
    }

    /// `check` asks the checker only, and the checker used to leave a `uses:`
    /// naming no journey to the walk: `check --report` printed nothing and
    /// exited 0 on a line `walk --report` called an error.
    #[test]
    fn a_use_of_no_journey_fails_check_as_it_fails_walk() {
        for command in [walk_command(), check_command()] {
            for report in [false, true] {
                let (documents, code) = run_files(
                    "nowhere",
                    &[("lost.journey", "journey Lost {\n    uses: Nowhere\n}\n")],
                    &command,
                    report,
                );
                let at = format!("{} report={report}", command.as_str());
                let document = &documents[0];
                assert_eq!(code, REPORTED, "{at}: {document:#}");
                assert_eq!(
                    document["diagnostics"][0]["code"], "allium.journey.miswritten",
                    "{at}: {document:#}"
                );
                assert_eq!(document["findings"][0]["verdict"], "miswritten", "{at}");
            }
        }
    }

    /// A correct journey on a broken one, in another file: the broken file is
    /// the error, and the correct one is told where its ground went wrong —
    /// as info, not as an error of its own, and not as a reason `--report`
    /// fails on *its* file.
    #[test]
    fn a_journey_on_one_written_wrong_is_not_an_error_of_its_own() {
        let broken = "journey Broken {
    cast:
        ada:  Member
        copy: catalogue/Copy
    1. somebody borrows
        bob does MemberBorrows(ada, copy) on MemberShelf
}
";
        let on_top = "journey OnTop {\n    after: Broken\n}\n";
        let (documents, code) = run_files(
            "ontop",
            &[("broken.journey", broken), ("ontop.journey", on_top)],
            &walk_command(),
            true,
        );
        assert_eq!(code, REPORTED, "the broken file still fails the run");
        let document = &documents[1];
        assert_eq!(document["findings"][0]["verdict"], "undecided", "{document:#}");
        let diagnostics = document["diagnostics"].as_array().expect("a list");
        assert!(!diagnostics.is_empty(), "the ground is still said: {document:#}");
        for diagnostic in diagnostics {
            assert_ne!(diagnostic["severity"], "error", "{document:#}");
            assert_ne!(diagnostic["code"], "allium.journey.miswritten", "{document:#}");
        }
        let said = diagnostics[0]["message"].as_str().unwrap_or_default();
        assert!(said.contains("written wrong"), "{said}");
    }

    #[test]
    fn the_code_for_one_file_is_decided_by_what_it_reported() {
        let held = run_over(&walk_command(), "loss.journey", false, false).1;
        assert_eq!(held, CLEAN);
        assert_eq!(code_for(&[], false, false), CLEAN, "nothing walked is nothing reported");
        assert_eq!(code_for(&[], true, true), REPORTED, "except a file that would not read");
    }
}
