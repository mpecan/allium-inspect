//! The whole ingestion pipeline, over real recorded `allium` output.
//!
//! The unit tests each drive one pass with a hand-built document, which is how
//! their edge cases stay legible. This suite does the opposite: it replays the
//! four documents the real CLI printed for `tests/fixtures/specs/*.allium` and
//! asserts on the graph that comes out.
//!
//! Both tiers are needed. A hand-built document proves the code does what the
//! test author believed the CLI emits; only recorded output proves that belief
//! was right. The recordings are refreshed with `just refresh-fixtures` and the
//! CLI version that produced them is stamped alongside, so an upgrade that
//! changes a shape surfaces here rather than as an empty panel in the browser.

// `allow-panic-in-tests` and friends in clippy.toml only reach `#[cfg(test)]`
// modules; an integration test is its own target, so the allowance has to be
// stated here. It is the same judgement either way: a fixture that cannot be
// read or parsed is a broken test setup, and failing loudly at the line that
// found it says more than threading a Result through every helper.
#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use std::path::{Path, PathBuf};

use inspect_model::{
    Command, Ingestion, MemoryReader, NodeId, NodeKind, SpecGraph,
    graph::{EdgeKind, EntityKind, TriggerSource},
    ingest,
    runner::MapRunner,
};

/// `crates/inspect-model/tests/fixtures`.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("fixture {} is readable: {error}", path.display()))
}

/// The version stamped when the recordings were made.
fn recorded_version() -> String {
    read(&fixtures().join("cli/VERSION")).trim().to_owned()
}

/// A runner and reader replaying the lending fixture's recorded modules.
fn replay() -> (MapRunner, MemoryReader, Vec<PathBuf>) {
    replay_of(&["catalogue", "lending"])
}

/// A runner and reader replaying the recorded `modules`.
fn replay_of(modules: &[&str]) -> (MapRunner, MemoryReader, Vec<PathBuf>) {
    let root = fixtures();
    let mut runner = MapRunner::new(recorded_version());
    let mut reader = MemoryReader::default();
    let mut paths = Vec::new();

    for &module in modules {
        // Ingestion is driven with the same path the CLI was run with, so the
        // module name it derives matches the recordings.
        let path = root.join(format!("specs/{module}.allium"));
        for command in Command::ALL {
            let document = read(&root.join(format!("cli/{module}.{command}.json")));
            let value = serde_json::from_str(&document)
                .unwrap_or_else(|error| panic!("{module}.{command}.json is JSON: {error}"));
            runner = runner.with(command, &path, value);
        }
        reader = reader.with(&path, read(&path));
        paths.push(path);
    }
    (runner, reader, paths)
}

fn ingested() -> Ingestion {
    let (runner, reader, paths) = replay();
    ingest(&runner, &reader, &paths).expect("the recorded fixtures ingest")
}

fn graph() -> SpecGraph {
    ingested().graph
}

fn id(module: &str, kind: NodeKind, name: &str) -> NodeId {
    NodeId::new(module, kind, name)
}

#[test]
fn the_installed_cli_still_matches_the_recordings() {
    // The gate that turns a CLI upgrade into one loud, specific failure rather
    // than a misparse three layers down. If this fails and nothing else does,
    // run `just refresh-fixtures` and read the diff.
    let Ok(output) = std::process::Command::new("allium").arg("--version").output() else {
        // Not installed here. The rest of this suite is fixture-driven and must
        // still run, which is the whole point of recording them.
        return;
    };
    let installed = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    assert_eq!(
        installed,
        recorded_version(),
        "the installed allium differs from the one the fixtures were recorded from.\n\
         Run `just refresh-fixtures` and review the diff."
    );
}

// journey: SomebodyMeetsASpecTheyDidNotWrite.2 — it finishes reading, and says
// how much there is. The other half of the pair a browser cannot reach.
#[test]
fn both_modules_are_ingested_with_their_language_version() {
    let graph = graph();
    let names: Vec<&str> = graph.modules.iter().map(|module| module.name.as_str()).collect();
    assert_eq!(names, ["catalogue", "lending"]);
    assert!(graph.modules.iter().all(|module| module.language_version == Some(3)));
}

#[test]
fn every_construct_the_fixtures_declare_becomes_a_node() {
    // The fixtures exist to cover the whole vocabulary, so a projection that
    // silently drops a construct fails here rather than rendering nothing.
    let graph = graph();
    for (module, kind, name) in [
        ("catalogue", NodeKind::Entity, "Book"),
        ("catalogue", NodeKind::Entity, "Copy"),
        ("catalogue", NodeKind::Entity, "Staff"),
        ("catalogue", NodeKind::Enum, "Medium"),
        ("catalogue", NodeKind::Config, "config"),
        ("catalogue", NodeKind::Rule, "AddBook"),
        ("catalogue", NodeKind::Rule, "ReportLostCopy"),
        ("catalogue", NodeKind::Trigger, "LibrarianAddsBook"),
        ("catalogue", NodeKind::Surface, "CatalogueDesk"),
        ("catalogue", NodeKind::Actor, "Librarian"),
        ("catalogue", NodeKind::Invariant, "CopyCountIsBounded"),
        ("lending", NodeKind::Entity, "Loan"),
        ("lending", NodeKind::Entity, "Member"),
        ("lending", NodeKind::Entity, "Reservation"),
        ("lending", NodeKind::Value, "LoanWindow"),
        ("lending", NodeKind::Rule, "BorrowCopy"),
        ("lending", NodeKind::Rule, "LoanFallsOverdue"),
        ("lending", NodeKind::Surface, "MemberShelf"),
        ("lending", NodeKind::Actor, "Reader"),
        ("lending", NodeKind::Invariant, "OpenLoansAreWithinTheLimit"),
    ] {
        assert!(
            graph.node(&id(module, kind, name)).is_some(),
            "{module}/{name} ({kind:?}) is missing from the graph"
        );
    }
}

#[test]
fn every_node_that_the_spec_declares_knows_where_it_is() {
    // Spans come only from `parse`, and only because the model pass runs first
    // and the parse pass locates what it made. A regression in that order
    // leaves the source panel blank for everything.
    let graph = graph();
    let unlocated: Vec<&str> = graph
        .nodes
        .iter()
        .filter(|node| node.span.is_none() && node.kind != NodeKind::External)
        // A trigger is not declared anywhere: it is named by the rule that
        // waits for it and by the surface that offers it.
        .filter(|node| node.kind != NodeKind::Trigger)
        .map(|node| node.id.as_str())
        .collect();
    assert!(unlocated.is_empty(), "these nodes carry no span: {unlocated:?}");
}

#[test]
fn a_cross_module_field_links_the_two_modules() {
    // The headline claim: `Loan.copy: catalogue/Copy` becomes a real edge into
    // the other module, not a dangling name.
    let graph = graph();
    let loan = id("lending", NodeKind::Entity, "Loan");
    let edge =
        graph.edges_from(&loan).find(|edge| edge.label == "copy").expect("Loan.copy is an edge");
    assert_eq!(edge.to, id("catalogue", NodeKind::Entity, "Copy"));
}

#[test]
fn the_import_that_makes_that_link_possible_is_resolved() {
    let graph = graph();
    let lending = graph.modules.iter().find(|m| m.name == "lending").expect("lending");
    let import = lending.imports.iter().find(|i| i.alias == "catalogue").expect("the import");
    assert_eq!(import.target.as_deref(), Some("catalogue"));
    assert_eq!(import.path, "./catalogue.allium");
}

#[test]
fn no_reference_in_the_fixtures_is_left_unresolved() {
    // The fixtures are self-contained by construction, so any external node
    // here is a resolver bug rather than a fact about the spec.
    let graph = graph();
    let unresolved: Vec<&str> =
        graph.nodes_of(NodeKind::External).map(|node| node.id.as_str()).collect();
    assert!(unresolved.is_empty(), "unresolved references: {unresolved:?}");
}

#[test]
fn an_entity_carries_its_fields_relationships_and_lifecycle() {
    let graph = graph();
    let book = graph
        .node(&id("catalogue", NodeKind::Entity, "Book"))
        .and_then(|node| node.detail.as_entity())
        .expect("Book");

    assert_eq!(book.kind, EntityKind::Internal);
    assert_eq!(book.field("title").map(|f| f.type_expr.as_str()), Some("String"));
    assert!(book.field("copies").expect("the relationship").relationship);
    assert!(book.field("copy_count").expect("the derived value").derived);
    assert!(book.field("status").expect("the status").is_status());

    let lifecycle = book.transitions_for("status").expect("Book has a lifecycle");
    assert!(lifecycle.allows("listed", "withdrawn"));
    assert!(lifecycle.is_terminal("withdrawn"));
}

#[test]
fn an_external_entity_is_marked_as_governed_elsewhere() {
    let graph = graph();
    let staff = graph
        .node(&id("catalogue", NodeKind::Entity, "Staff"))
        .and_then(|node| node.detail.as_entity())
        .expect("Staff");
    assert_eq!(staff.kind, EntityKind::External);
}

#[test]
fn a_value_type_is_ingested_even_though_model_never_reports_one() {
    // `LoanWindow` appears in the `model` document only as a type expression on
    // `Loan.window`. Without the parse pass it would exist solely as an
    // unresolved name.
    let graph = graph();
    let window = graph
        .node(&id("lending", NodeKind::Value, "LoanWindow"))
        .and_then(|node| node.detail.as_entity())
        .expect("LoanWindow");
    assert_eq!(window.kind, EntityKind::Value);
    assert_eq!(window.field("due_at").map(|f| f.type_expr.as_str()), Some("Timestamp"));
}

#[test]
fn an_external_stimulus_and_a_state_condition_are_told_apart() {
    // The distinction the simulator is built on.
    let graph = graph();
    let source_of = |module: &str, rule: &str| {
        graph
            .node(&id(module, NodeKind::Rule, rule))
            .and_then(|node| node.detail.as_rule())
            .unwrap_or_else(|| panic!("rule {rule}"))
            .source
    };
    assert_eq!(source_of("lending", "BorrowCopy"), TriggerSource::External);
    assert_eq!(source_of("catalogue", "ReportLostCopy"), TriggerSource::State);
    assert_eq!(
        source_of("lending", "LoanFallsOverdue"),
        TriggerSource::Temporal,
        "`Loan.window.due_at <= now` reads the clock"
    );
}

#[test]
fn a_rules_clauses_are_the_text_the_author_wrote() {
    let graph = graph();
    let borrow = graph
        .node(&id("lending", NodeKind::Rule, "BorrowCopy"))
        .and_then(|node| node.detail.as_rule())
        .expect("BorrowCopy");

    let requires: Vec<&str> =
        borrow.clauses_of("requires").map(|clause| clause.text.as_str()).collect();
    assert_eq!(requires, ["copy.status = available", "not member.is_at_limit"]);
    assert_eq!(borrow.clauses_of("ensures").count(), 3);
}

#[test]
fn a_rule_knows_what_it_creates_and_emits() {
    let graph = graph();
    let borrow = graph
        .node(&id("lending", NodeKind::Rule, "BorrowCopy"))
        .and_then(|node| node.detail.as_rule())
        .expect("BorrowCopy");
    assert_eq!(borrow.creates, ["Loan"]);
    assert_eq!(borrow.emits, ["CopyBorrowed"]);
}

#[test]
fn a_surface_lists_the_operations_its_actor_can_perform() {
    // The journey view's entry points and the simulator's opening moves.
    let graph = graph();
    let shelf = graph
        .node(&id("lending", NodeKind::Surface, "MemberShelf"))
        .and_then(|node| node.detail.as_surface())
        .expect("MemberShelf");

    assert_eq!(shelf.actor.as_deref(), Some("Reader"));
    let offered: Vec<&str> =
        shelf.provides.iter().map(|operation| operation.trigger.as_str()).collect();
    assert_eq!(
        offered,
        [
            "MemberBorrows",
            "MemberReturns",
            "MemberReportsLoss",
            "MemberReserves",
            "MemberReservesQuietly",
            "MemberWithdrawsReservation"
        ]
    );
    assert_eq!(shelf.guarantees, ["ALoanIsVisibleToItsHolderOnly"]);
}

#[test]
fn a_guarded_operation_keeps_the_condition_that_offers_it() {
    let graph = graph();
    let desk = graph
        .node(&id("catalogue", NodeKind::Surface, "CatalogueDesk"))
        .and_then(|node| node.detail.as_surface())
        .expect("CatalogueDesk");
    let withdraw = desk
        .provides
        .iter()
        .find(|operation| operation.trigger == "LibrarianWithdrawsBook")
        .expect("the guarded operation");
    assert_eq!(withdraw.when.as_deref(), Some("book.status = listed"));
}

#[test]
fn an_actor_resolves_to_the_entity_that_identifies_them() {
    let graph = graph();
    let librarian = graph.node(&id("catalogue", NodeKind::Actor, "Librarian")).expect("Librarian");
    let edge = graph
        .edges_from(&librarian.id)
        .find(|edge| edge.kind == EdgeKind::IdentifiedBy)
        .expect("an identified_by edge");
    assert_eq!(edge.to, id("catalogue", NodeKind::Entity, "Staff"));
}

#[test]
fn an_invariant_is_linked_to_what_it_constrains() {
    let graph = graph();
    let invariant = id("lending", NodeKind::Invariant, "OpenLoansAreWithinTheLimit");
    let constrained: Vec<&str> = graph
        .edges_from(&invariant)
        .filter(|edge| edge.kind == EdgeKind::Constrains)
        .map(|edge| edge.to.name())
        .collect();
    assert_eq!(constrained, ["Member"], "`for m in Members` names the Member entity");
}

#[test]
fn the_analysis_findings_survive_into_the_graph() {
    // The fixtures deliberately contain both a deadlock and a conflict, so the
    // overlay has something real to render.
    let graph = graph();
    let kinds: std::collections::BTreeSet<&str> =
        graph.findings.iter().map(|finding| finding.kind.as_str()).collect();
    assert!(kinds.contains("deadlock"), "findings were {kinds:?}");
    assert!(kinds.contains("conflict"), "findings were {kinds:?}");

    let conflict = graph
        .findings
        .iter()
        .find(|finding| finding.kind == "conflict")
        .expect("a conflict finding");
    assert!(!conflict.rules.is_empty(), "a conflict names the rules that disagree");
}

#[test]
fn diagnostics_are_recorded_once_despite_four_documents_reporting_them() {
    // A report is the same one when everything ingestion compares matches,
    // location included: allium 3.10 words two `Loans` warnings in `lending`
    // identically, on lines 220 and 225, and those are two reports.
    type Report<'a> = (&'a str, &'a str, Option<(&'a str, usize, usize)>);
    let graph = graph();
    let mut seen: Vec<Report> = graph
        .diagnostics
        .iter()
        .map(|diagnostic| {
            let at = diagnostic.location.as_ref();
            (
                diagnostic.module.as_str(),
                diagnostic.message.as_str(),
                at.map(|location| (location.file.as_str(), location.line, location.column)),
            )
        })
        .collect();
    let total = seen.len();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), total, "a diagnostic was recorded more than once");
    assert!(total > 0, "the fixtures do produce diagnostics worth showing");
}

#[test]
fn obligations_are_attributed_to_the_construct_that_owes_them() {
    let graph = graph();
    let owed: Vec<&str> = graph
        .obligations_for("lending", "BorrowCopy")
        .map(|obligation| obligation.category.as_str())
        .collect();
    assert!(owed.contains(&"rule_success"), "owed: {owed:?}");
    assert!(owed.contains(&"rule_failure"), "owed: {owed:?}");
}

#[test]
fn diagnostics_are_attributed_to_the_constructs_they_are_about() {
    // The badge on a node comes from this. The fixtures warn about `Copy`'s
    // unreachable states and about `Staff`'s unreferenced fields, so both
    // should land on their own entity rather than on the module at large.
    let graph = graph();
    let attributed: Vec<(&str, &str)> = graph
        .diagnostics
        .iter()
        .filter_map(|diagnostic| Some((diagnostic.node.as_deref()?, diagnostic.message.as_str())))
        .collect();

    assert!(!attributed.is_empty(), "no diagnostic found a construct");
    assert!(
        attributed.iter().any(|(node, _)| *node == "catalogue::entity::Copy"),
        "the Copy status warnings should land on Copy: {attributed:?}"
    );
    assert!(
        attributed.iter().any(|(node, _)| *node == "catalogue::entity::Staff"),
        "the Staff field notes should land on Staff: {attributed:?}"
    );
    for (node, message) in &attributed {
        assert!(graph.node(&NodeId(node.to_string())).is_some(), "{node} ({message})");
    }
}

#[test]
fn ingestion_is_deterministic() {
    // Everything downstream assumes it: snapshot tests, diffs between two
    // versions of a spec, and a URL that names a node.
    assert_eq!(graph(), graph());
}

#[test]
fn the_graph_is_sorted_so_its_json_is_stable() {
    let graph = graph();
    let mut sorted = graph.clone();
    sorted.normalise();
    assert_eq!(graph, sorted, "ingestion must leave the graph normalised");
}

#[test]
fn the_program_carries_the_clauses_the_graph_only_describes() {
    // The two halves of an ingestion, and the reason they are separate: the
    // graph holds the text a reader reads, and the program holds the same
    // clauses parsed, which is an order of magnitude more data and only the
    // simulator's business.
    let Ingestion { graph, program } = ingested();

    let borrow = program.rule("lending::rule::BorrowCopy").expect("the program carries BorrowCopy");
    assert!(borrow.when.is_some(), "the trigger it waits for");
    assert_eq!(borrow.requires.len(), 2, "one tree per precondition");
    assert_eq!(borrow.ensures.len(), 3, "one tree per postcondition");

    // The same rule in the graph carries the same clauses as text.
    let described = graph
        .node(&id("lending", NodeKind::Rule, "BorrowCopy"))
        .and_then(|node| node.detail.as_rule())
        .expect("the graph describes BorrowCopy");
    assert_eq!(described.clauses_of("requires").count(), borrow.requires.len());
    assert_eq!(described.clauses_of("ensures").count(), borrow.ensures.len());
}

#[test]
fn every_rule_the_graph_shows_has_clauses_the_simulator_can_read() {
    // A rule present in one half and missing from the other would show in the
    // canvas and then refuse to simulate, with nothing saying why.
    let Ingestion { graph, program } = ingested();
    let missing: Vec<&str> = graph
        .nodes_of(NodeKind::Rule)
        .map(|node| node.id.as_str())
        .filter(|id| program.rule(id).is_none())
        .collect();
    assert!(missing.is_empty(), "rules with no parsed clauses: {missing:?}");
}

#[test]
fn an_invariant_with_an_expression_carries_its_condition() {
    let Ingestion { graph, program } = ingested();
    for node in graph.nodes_of(NodeKind::Invariant) {
        let checkable = matches!(
            &node.detail,
            inspect_model::NodeDetail::Invariant(detail) if detail.is_checkable()
        );
        if checkable {
            assert!(
                program.invariant(node.id.as_str()).is_some(),
                "{} reads as checkable but carries no condition",
                node.id
            );
        }
    }
}

/// `when: note: memo/Note.created`, from what the CLI really printed: a
/// qualified name, named for the entity rather than left with no trigger at
/// all. The unit test beside the pass builds the same shape by hand; this is
/// the proof the shape was the right one.
#[test]
fn a_reaction_to_another_modules_entity_is_triggered_by_that_entity() {
    let (runner, reader, paths) = replay_of(&["notes", "pinboard"]);
    let graph = ingest(&runner, &reader, &paths).expect("the recorded fixtures ingest").graph;
    let notice =
        graph.node(&id("pinboard", NodeKind::Rule, "Notice")).expect("Notice is a rule node");
    let detail = notice.detail.as_rule().expect("a rule's detail");
    assert_eq!(detail.trigger, "Note");

    let woken_by: Vec<_> = graph
        .edges
        .iter()
        .filter(|edge| edge.kind == EdgeKind::Triggers && edge.to == notice.id)
        .filter_map(|edge| graph.node(&edge.from))
        .collect();
    assert_eq!(woken_by.len(), 1, "the trigger node the Flow view draws into it: {woken_by:?}");
    assert_eq!(woken_by[0].name, "Note");
    let trigger = woken_by[0].detail.as_trigger().expect("a trigger's detail");
    assert_eq!(trigger.entity.as_deref(), Some("Note"));
    assert_eq!(trigger.parameters, ["note"]);
}

/// Issue #12, option 2: an emission a listener can never bind, said before
/// anything runs.
///
/// `chains` emits `Published(item: doc)`, which neither `MarkSeen` nor, across
/// the boundary, `relay`'s `Echo` can bind `doc` from; and `Noted(doc: doc,
/// reason: doc)`, which leaves `Mark`'s `cause?` unbound because `reason` may
/// be it misnamed. Every other emission in the pair binds — by position under
/// each listener's own names, or by a name the listener has — and is not
/// reported. The location is the emission's, computed from its *byte* offset,
/// in a file with an em-dash above it.
#[test]
fn an_emission_a_listener_can_never_bind_is_reported_where_it_is_written() {
    let (runner, reader, paths) = replay_of(&["chains", "relay"]);
    let graph = ingest(&runner, &reader, &paths).expect("the recorded fixtures ingest").graph;
    let source = read(&fixtures().join("specs/chains.allium"));

    let found: Vec<_> = graph
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code.as_deref() == Some("inspect.trigger.unbound"))
        .collect();
    let said: Vec<(&str, &str, Option<&str>)> = found
        .iter()
        .map(|it| (it.module.as_str(), it.message.as_str(), it.node.as_deref()))
        .collect();
    assert_eq!(
        said,
        [
            (
                "chains",
                "`Note` emits `Noted(doc: doc, reason: doc)` without binding `cause` for `Mark`, which listens for \
                 `Noted(doc, cause?)`: it was handed `reason` by name, and a named argument \
                 binds only the parameter it names",
                Some("chains::rule::Note"),
            ),
            (
                "chains",
                "`Publish` emits `Published(item: doc)` without binding `doc` for `MarkSeen`, which \
                 listens for `Published(doc)`: it was handed `item` by name, and a named \
                 argument binds only the parameter it names",
                Some("chains::rule::Publish"),
            ),
            (
                "chains",
                "`Publish` emits `Published(item: doc)` without binding `doc` for `relay/Echo`, which \
                 listens for `chains/Published(doc)`: it was handed `item` by name, and a named \
                 argument binds only the parameter it names",
                Some("chains::rule::Publish"),
            ),
        ],
        "{found:#?}"
    );

    // Where `Published(item: doc)` starts, counted in characters on its line —
    // from a byte offset, never from a char index into the whole file.
    let written = "ensures: Published(item: doc)";
    let at = source.find(written).expect("the emission is in the spec") + "ensures: ".len();
    let line = source[..at].matches('\n').count() + 1;
    let line_start = source[..at].rfind('\n').map_or(0, |newline| newline + 1);
    let column = source[line_start..at].chars().count() + 1;
    let published =
        found.iter().find(|it| it.message.contains("for `MarkSeen`")).expect("MarkSeen");
    let location = published.location.as_ref().expect("a location");
    assert_eq!((location.line, location.column), (line, column));
    assert!(location.file.ends_with("chains.allium"), "{location:?}");
    assert_eq!(published.severity, inspect_model::Severity::Warning);
}

/// Every fixture spec, ingested as one set: the two in `chains` and the one
/// across the boundary in `relay` above, `discards`' `Annotate` leaving the
/// `cause?` beside a `_` unbound, `grants`' `Prod` emitting `Ask(repo)` a
/// parameter short of `when: Ask(repo, kind)` — and nothing else: no `_` is
/// ever waited on. The check
/// reports a mismatch, not every chain.
#[test]
fn only_an_emission_a_listener_cannot_bind_is_reported() {
    let mut modules: Vec<String> = std::fs::read_dir(fixtures().join("specs"))
        .expect("the fixture specs are listed")
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            (path.extension()? == "allium")
                .then(|| path.file_stem()?.to_str().map(str::to_owned))?
        })
        .collect();
    modules.sort();
    let names: Vec<&str> = modules.iter().map(String::as_str).collect();
    let (runner, reader, paths) = replay_of(&names);
    let graph = ingest(&runner, &reader, &paths).expect("the recorded fixtures ingest").graph;
    let found: Vec<(&str, &str)> = graph
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code.as_deref() == Some("inspect.trigger.unbound"))
        .map(|it| (it.node.as_deref().unwrap_or_default(), it.message.as_str()))
        .collect();
    let nodes: Vec<&str> = found.iter().map(|(node, _)| *node).collect();
    assert_eq!(
        nodes,
        [
            "chains::rule::Note",
            "chains::rule::Publish",
            "chains::rule::Publish",
            "discards::rule::Annotate",
            "grants::rule::Prod"
        ],
        "{found:#?}"
    );
    assert_eq!(
        found[3].1,
        "`Annotate` emits `Noted(doc: doc, reason: doc)` without binding `cause` for `Mark`, \
         which listens for `Noted(doc, _, cause?)`: it was handed `reason` by name, and a named \
         argument binds only the parameter it names"
    );
    assert_eq!(
        found[4].1,
        "`Prod` emits `Ask(repo)` without binding `kind` for `Ask`, which listens for `Ask(repo, \
         kind)`: it carried 1 argument by position, and none in that place"
    );
}

/// The states a definition's bare words are read against, and the fields an
/// entity stores, reach the program from the recordings (issue #21). `runs`
/// returns `waiting` from a derived `if`; without the declared states the
/// evaluator has no way to tell that word from a name nothing binds.
#[test]
fn the_program_knows_the_declared_states_and_the_stored_fields() {
    let (runner, reader, paths) = replay_of(&["runs"]);
    let Ingestion { graph, program } =
        ingest(&runner, &reader, &paths).expect("the recorded fixtures ingest");
    let derived = program.derivations();
    let states: Vec<&str> = derived.states.iter().map(String::as_str).collect();
    assert_eq!(states, ["running", "waiting"]);
    assert_eq!(states, graph.declared_states().into_iter().collect::<Vec<_>>(), "the same set");
    let stored: Vec<&str> = derived.stored.iter().map(String::as_str).collect();
    assert_eq!(
        stored,
        [
            inspect_model::derived_key("runs", "Run", "other").as_str(),
            inspect_model::derived_key("runs", "Run", "pipeline").as_str(),
            inspect_model::derived_key("runs", "Run", "status").as_str()
        ],
        "a relationship (`Pipeline.runs`) is computed, not stored"
    );
    assert!(
        derived.fields.contains_key(&inspect_model::derived_key("runs", "Pipeline", "runs")),
        "and is a definition the pipeline computes"
    );
    assert!(derived.fields.contains_key(&inspect_model::derived_key("runs", "Run", "agg_d")));
}

/// A relationship is recorded singular by its name, and nothing else is:
/// not the same relationship under a plural name, not a stored field whose
/// name is singular, not a derived value (issue #39).
#[test]
fn only_a_relationship_with_a_singular_name_is_recorded_singular() {
    let (runner, reader, paths) = replay_of(&["allowances"]);
    let ingested = ingest(&runner, &reader, &paths).expect("ingests");
    let singular = &ingested.program.derivations().singular;
    let key = |field| inspect_model::derived_key("allowances", "Plan", field);
    assert!(singular.contains(&key("allowance")), "{singular:?}");
    for not in ["grants", "name", "fits", "bare", "granted"] {
        assert!(!singular.contains(&key(not)), "{not}: {singular:?}");
    }
    assert_eq!(singular.len(), 1, "{singular:?}");
}

/// Every module the fixtures recorded, in name order.
fn every_recorded_module() -> Vec<String> {
    let mut modules: Vec<String> = std::fs::read_dir(fixtures().join("cli"))
        .expect("the recordings are listable")
        .filter_map(|entry| {
            let name = entry.ok()?.file_name().into_string().ok()?;
            name.strip_suffix(".plan.json").map(str::to_owned)
        })
        .collect();
    modules.sort();
    modules
}

/// The whole recorded fixture set, ingested at once.
fn whole_set() -> SpecGraph {
    let modules = every_recorded_module();
    let names: Vec<&str> = modules.iter().map(String::as_str).collect();
    let (runner, reader, paths) = replay_of(&names);
    ingest(&runner, &reader, &paths).expect("the whole recorded set ingests").graph
}

#[test]
fn every_recorded_obligation_survives_into_the_graph() {
    // `allium plan` ids are unique neither across modules nor within one file
    // (`watches` names `surface-provides.S` twice), so a graph that keyed on
    // the id kept one in seven and said nothing about the rest.
    let recorded: usize = every_recorded_module()
        .iter()
        .map(|module| {
            let document = read(&fixtures().join(format!("cli/{module}.plan.json")));
            let value: serde_json::Value = serde_json::from_str(&document).expect("plan is JSON");
            value["obligations"].as_array().map_or(0, Vec::len)
        })
        .sum();
    assert_eq!(recorded, 808, "the recordings changed; re-read what this test counts");
    assert_eq!(whole_set().obligations.len(), recorded);
}

#[test]
fn every_recorded_obligation_detail_survives_into_the_graph() {
    // allium 3.7.2's plan names, for four categories, what the test is about
    // (an entity's fields, a transition's two states). Each one recorded must
    // reach the graph with a fact per key, so the panel never shows less of it
    // than the CLI said.
    let mut recorded = 0;
    let mut keys = 0;
    for module in every_recorded_module() {
        let document = read(&fixtures().join(format!("cli/{module}.plan.json")));
        let value: serde_json::Value = serde_json::from_str(&document).expect("plan is JSON");
        for obligation in value["obligations"].as_array().into_iter().flatten() {
            if let Some(detail) = obligation["detail"].as_object() {
                recorded += 1;
                keys += detail.len();
            }
        }
    }
    assert_eq!(recorded, 151, "the recordings changed; re-read what this test counts");
    let graph = whole_set();
    let with: Vec<_> = graph.obligations.iter().filter(|o| !o.detail.is_empty()).collect();
    assert_eq!(with.len(), recorded);
    assert_eq!(with.iter().map(|o| o.detail.len()).sum::<usize>(), keys);
}

#[test]
fn the_outline_and_module_details_together_hold_everything_the_graph_has() {
    // The split the browser reads is only honest if nothing falls between its
    // two halves. Rebuilt from them, the fixture set's nodes come back whole.
    use inspect_model::{ModuleDetail, Node, Outline};

    let graph = whole_set();
    let outline = Outline::of(&graph, "d");
    let mut constructs = std::collections::BTreeMap::new();
    for module in &graph.modules {
        let detail = ModuleDetail::of(&graph, &module.name, "d").expect("a loaded module");
        for construct in detail.constructs {
            assert!(
                constructs.insert(construct.id.clone(), construct).is_none(),
                "one entry per node"
            );
        }
    }
    assert_eq!(constructs.len(), graph.nodes.len(), "every node has a detail entry");

    for (summary, node) in outline.nodes.iter().zip(&graph.nodes) {
        // Not `== NodeSummary::from(&node.detail)`: that is what built it, so
        // the two sides would move together. Read against the detail's JSON
        // instead, which says independently what the summary may claim.
        let summary_json = serde_json::to_value(&summary.summary).expect("serialises");
        let detail_json = serde_json::to_value(&node.detail).expect("serialises");
        summary_agrees(&summary_json, &detail_json, &summary.id.to_string());
        let construct = &constructs[&summary.id];
        let rebuilt = Node {
            id: summary.id.clone(),
            kind: summary.kind,
            name: summary.name.clone(),
            module: summary.module.clone(),
            qualified: summary.qualified.clone(),
            span: summary.span,
            detail: construct.detail.clone(),
            prose: construct.prose.clone(),
        };
        assert_eq!(&rebuilt, node);
    }
    assert_eq!(outline.nodes.len(), graph.nodes.len());
}

/// Every module's detail, as the browser would ask for it.
fn every_module_detail(graph: &SpecGraph) -> Vec<inspect_model::ModuleDetail> {
    graph
        .modules
        .iter()
        .map(|module| {
            inspect_model::ModuleDetail::of(graph, &module.name, "d").expect("a loaded module")
        })
        .collect()
}

/// Whether every value `summary` carries is the value `detail` has under the
/// same name — recursively, list for list — or one of the two counts a summary
/// keeps instead of a list: a rule's `requires` clauses and a surface's
/// `provides`. A summary that dropped, emptied or mangled what it carries fails
/// here, on every shape the recordings hold.
///
/// What it cannot see is something the detail has and the summary was never
/// given: the summary is a subset by design, and which subset is pinned by the
/// hand-written `summary_from_detail` in `graph/outline.rs`.
fn summary_agrees(summary: &serde_json::Value, detail: &serde_json::Value, at: &str) {
    use serde_json::Value;
    match summary {
        Value::Object(map) => {
            for (key, value) in map {
                let here = format!("{at}.{key}");
                match (key.as_str(), detail.get(key)) {
                    ("requires", None) => {
                        let clauses = detail["clauses"].as_array().expect("a rule's clauses");
                        let requires =
                            clauses.iter().filter(|clause| clause["keyword"] == "requires").count();
                        assert_eq!(value.as_u64(), Some(requires as u64), "{here}");
                    }
                    ("provides", Some(Value::Array(operations))) => {
                        assert_eq!(value.as_u64(), Some(operations.len() as u64), "{here}");
                    }
                    (_, Some(theirs)) => summary_agrees(value, theirs, &here),
                    (_, None) => panic!("{here}: the summary carries what the detail does not"),
                }
            }
        }
        Value::Array(items) => {
            let theirs = detail.as_array().unwrap_or_else(|| panic!("{at}: a list in the detail"));
            assert_eq!(items.len(), theirs.len(), "{at}: as many in the summary as the detail");
            for (index, (item, their)) in items.iter().zip(theirs).enumerate() {
                summary_agrees(item, their, &format!("{at}[{index}]"));
            }
        }
        other => assert_eq!(other, detail, "{at}"),
    }
}

#[test]
fn the_module_details_together_hold_every_obligation() {
    // Obligations reach the browser only attached to a construct or listed as
    // attached to none. Either way each one must arrive, and arrive once: a
    // join that loses one shows a construct owing fewer tests than the spec
    // says, and one that attaches it twice shows a construct owing a test that
    // is another's — a rule's obligations listed again on the trigger named
    // after it. Counted, not collected into a set, so a duplicate shows.
    let graph = whole_set();
    let key = |obligation: &inspect_model::Obligation| {
        serde_json::to_string(obligation).expect("serialises")
    };
    let mut carried: Vec<String> = Vec::new();
    for detail in every_module_detail(&graph) {
        for construct in &detail.constructs {
            carried.extend(construct.obligations.iter().map(key));
        }
        carried.extend(detail.unattached.iter().map(key));
    }
    let mut expected: Vec<String> = graph.obligations.iter().map(key).collect();
    assert_eq!(expected.len(), 808, "every recorded obligation is in the graph");
    carried.sort();
    expected.sort();
    assert_eq!(carried.len(), expected.len(), "each obligation is carried exactly once");
    assert_eq!(carried, expected);
}

#[test]
fn only_the_contracts_obligation_attaches_to_no_construct() {
    // A contract is a construct allium plan owes tests for and this tool does
    // not draw. `payments` declares one so the module panel's list of what is
    // owed by nothing drawn has a real instance; every other recorded
    // obligation must find its construct.
    let graph = whole_set();
    let unattached: Vec<String> = every_module_detail(&graph)
        .iter()
        .flat_map(|detail| detail.unattached.iter())
        .map(|obligation| {
            format!("{}: {} ({})", obligation.module, obligation.id, obligation.construct)
        })
        .collect();
    assert_eq!(
        unattached,
        ["payments: contract-signature.Ledger.post (Ledger.post)"],
        "attached to no construct"
    );
}

#[test]
fn every_recorded_expression_is_located() {
    // The CLI's `expression` is the author's text 143 times in 156; ten more
    // are collapsed or re-joined, and each must still be found in the file
    // rather than shown in the CLI's spelling. The last three are surface
    // guarantees (allium 3.10): their expression is the `--` prose under
    // `@guarantee Name`, re-wrapped, and their span is the `@guarantee` line
    // alone, so it is found nowhere and the panel shows the CLI's words as
    // the CLI's. Exactly those three, so a fourth is noticed.
    let graph = whole_set();
    let sources: std::collections::BTreeMap<String, String> = graph
        .modules
        .iter()
        .map(|module| {
            let path = fixtures().join(format!("specs/{}.allium", module.name));
            (module.name.clone(), read(&path))
        })
        .collect();
    let with: Vec<&inspect_model::Obligation> =
        graph.obligations.iter().filter(|obligation| obligation.expression.is_some()).collect();
    assert_eq!(with.len(), 156, "the recordings changed; re-read what this test counts");
    let mut unlocated = Vec::new();
    for obligation in with {
        let Some(expression) = &obligation.expression else { continue };
        if expression.parts.is_empty() {
            unlocated.push(format!("{}: {}", obligation.module, obligation.id));
        }
        let source = &sources[&obligation.module];
        let within = obligation.span.expect("an obligation with an expression has a span");
        for part in &expression.parts {
            assert_eq!(source.get(part.span.start..part.span.end), Some(part.text.as_str()));
            assert!(within.start <= part.span.start && part.span.end <= within.end);
        }
    }
    unlocated.sort();
    assert_eq!(
        unlocated,
        [
            "catalogue: surface-guarantee.CatalogueDesk.AWithdrawnBookTakesNoNewCopies",
            "lending: surface-guarantee.MemberShelf.ALoanIsVisibleToItsHolderOnly",
            "lending: surface-guarantee.MyLoans.AShelfShowsItsOwnerTheirOwnLoans",
        ],
        "not found in the source"
    );
}

/// The browser's name search (`ui/src/lib/search.ts`), restated: every term in
/// the name, kind or module; ranked 0 exact, 1 prefix, 2 inside, 3 neither, by
/// the best term; ties on the id.
fn names_search(graph: &SpecGraph, query: &str) -> Vec<String> {
    let terms: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if terms.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(u8, &str)> = Vec::new();
    for node in &graph.nodes {
        let name = node.name.to_lowercase();
        let fields =
            [name.as_str(), node.kind.as_str(), &node.module.to_lowercase()].map(str::to_owned);
        if !terms.iter().all(|term| fields.iter().any(|field| field.contains(term.as_str()))) {
            continue;
        }
        let rank = |term: &String| -> u8 {
            if name == *term {
                0
            } else if name.starts_with(term.as_str()) {
                1
            } else if name.contains(term.as_str()) {
                2
            } else {
                3
            }
        };
        found.push((terms.iter().map(rank).min().unwrap_or(3), node.id.as_str()));
    }
    found.sort();
    found.into_iter().map(|(_, id)| id.to_owned()).collect()
}

/// Queries over the whole fixture set: a fixed list, and a seeded draw of one
/// to three words from its names, kinds, modules and prose.
fn symbol_queries(graph: &SpecGraph) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    for node in &graph.nodes {
        words.push(node.name.clone());
        words.push(node.kind.as_str().to_owned());
        words.push(node.module.clone());
        for line in node.prose.note.iter().chain(&node.prose.guidance) {
            words.extend(line.split_whitespace().map(str::to_owned));
        }
    }
    words.sort();
    words.dedup();
    let mut queries: Vec<String> =
        ["overdue", "rule delivery queue", "copy", "rule queue", "—", "status", "BOOK loan", "é"]
            .map(str::to_owned)
            .to_vec();
    // A fixed linear congruential generator: the same draw on every run.
    let mut seed: u64 = 0x5eed;
    let mut next = |below: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(seed >> 33).expect("fits") % below
    };
    for _ in 0..300 {
        let count = 1 + next(3);
        let query: Vec<String> = (0..count)
            .map(|_| {
                let word = &words[next(words.len())];
                // Sometimes a fragment, the way a person types.
                let chars: Vec<char> = word.chars().collect();
                let take = if chars.len() > 3 && next(2) == 0 { 3 } else { chars.len() };
                chars[..take].iter().collect()
            })
            .collect();
        queries.push(query.join(" "));
    }
    queries
}

#[test]
fn symbol_search_agrees_with_the_browsers_name_search_over_the_fixture_set() {
    use inspect_model::graph::{MAX_LIMIT, Matched, Scope};

    let graph = whole_set();
    let sources: Vec<(String, String)> = graph
        .modules
        .iter()
        .map(|module| {
            (module.name.clone(), read(&fixtures().join(format!("specs/{}.allium", module.name))))
        })
        .collect();
    let index = inspect_model::SymbolIndex::new(
        &graph,
        sources.iter().map(|(module, text)| (module.as_str(), text.as_str())),
    );
    let mut text_hits = 0;
    for query in symbol_queries(&graph) {
        let all = index.find("d", &query, Scope::All, MAX_LIMIT);
        let names: Vec<String> = all
            .symbols
            .iter()
            .take_while(|symbol| symbol.rank <= 3)
            .map(|symbol| symbol.id.as_str().to_owned())
            .collect();
        let expected = names_search(&graph, &query);
        if expected.len() < MAX_LIMIT {
            assert_eq!(names, expected, "{query:?}");
        }
        // Name matches first, then text, never interleaved.
        let ranks: Vec<u8> = all.symbols.iter().map(|symbol| symbol.rank).collect();
        assert!(ranks.windows(2).all(|pair| pair[0] <= pair[1]), "{query:?}");

        let text = index.find("d", &query, Scope::Text, MAX_LIMIT);
        assert_eq!(text.total, all.total - expected.len(), "{query:?}");
        if all.total <= MAX_LIMIT {
            assert_eq!(text.symbols, all.symbols[expected.len()..], "{query:?}");
        }
        for symbol in &text.symbols {
            text_hits += 1;
            let Matched::Text { excerpt: Some(excerpt), .. } = &symbol.matched else {
                panic!("{query:?}: {} matched on text without an excerpt", symbol.id.as_str());
            };
            let folded: String = excerpt.hit.chars().flat_map(char::to_lowercase).collect();
            assert!(
                query.split_whitespace().any(|term| {
                    folded == term.chars().flat_map(char::to_lowercase).collect::<String>()
                }),
                "{query:?}: the hit {:?} is not a term",
                excerpt.hit
            );
        }
    }
    assert!(text_hits > 100, "the draw should exercise text matches, found {text_hits}");
}
