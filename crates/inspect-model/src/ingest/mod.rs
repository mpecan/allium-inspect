//! Turning four documents per spec file into one linked graph.
//!
//! Two of the four are function calls and two are process launches, and which
//! is which is not a choice: `parse` and `analyse` live in `allium-parser`,
//! allium's own library crate, so this crate calls them. `model` and `plan` are
//! built in `crates/allium`, which declares only a `[[bin]]` target, so those
//! are still run.
//!
//! The order of the passes is load-bearing and worth stating once:
//!
//! 1. **`model`** describes entities better than the AST does, so entity nodes
//!    are built from it — but it carries no spans.
//! 2. **`parse`** supplies those spans, and everything `model` does not report:
//!    rules, surfaces, actors, invariants, value types and imports.
//! 3. **`plan`** says what each rule creates, reads and emits. That is the flow
//!    graph, already computed by analysis this crate should not repeat.
//! 4. **`analyse`** contributes the findings, and every document contributes
//!    diagnostics.
//!
//! Steps 1 to 4 run per file and see one file each. Linking then runs once over
//! the whole set, which is where a collection of files becomes a graph.
//!
//! The AST still reaches the passes below as JSON. Not an oversight: the
//! simulator evaluates expressions straight off `serde_json::Value`, so a pass
//! rewritten against the typed tree would have to serialise every clause back
//! again on its way out — the round trip would move rather than go. Rewriting
//! the evaluator against `allium_parser::ast::Expr` is what makes that pay, and
//! it is a separate decision from this one.

mod analyse;
mod ast;
mod clauses;
mod json;
mod link;
mod model;
mod parse;
mod plan;
mod prose;
mod rules;
mod surfaces;
pub(crate) mod text;
mod writes;

use std::path::{Path, PathBuf};

pub use link::is_unresolved;
pub use writes::children as subexpressions;

use crate::{
    graph::SpecGraph,
    program::Program,
    runner::{AlliumRunner, Command, RunError},
};

/// Why a spec set could not be turned into a graph.
#[derive(Debug, thiserror::Error)]
pub enum IngestError {
    /// The CLI could not be run, or printed something unusable.
    #[error(transparent)]
    Run(#[from] RunError),

    /// A spec file could not be read from disk.
    #[error("could not read {}: {source}", path.display())]
    Source {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// Allium's own AST could not be serialised.
    #[error("could not read the parse tree of {}: {source}", path.display())]
    Ast {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },

    /// Two different files would be the same module.
    ///
    /// A module is named by its file stem, so `shop/model.allium` and
    /// `billing/model.allium` are both `model`. Ingested together they would
    /// fuse: same-named constructs merged, one file's spans sliced from the
    /// other's text, and a `use` unable to say which it meant. A directory
    /// search that recurses makes this an ordinary layout rather than a
    /// contrived one, so it is refused before anything is read.
    #[error(
        "{} and {} are both module `{name}`: allium-inspect names a module by \
         its file stem, so the two would be merged into one.\n\
         Rename one, or point at a narrower directory.",
        first.display(),
        second.display()
    )]
    SameModule { name: String, first: PathBuf, second: PathBuf },

    /// No spec files were given, or none were found.
    #[error(
        "no .allium files found.\n\
         Point allium-inspect at a spec file, or at a directory containing some."
    )]
    NoSpecs,
}

/// Reads a spec file's text. Separated so ingestion can be driven from memory.
pub trait SourceReader {
    /// The text of the spec at `path`.
    ///
    /// # Errors
    ///
    /// Returns [`IngestError::Source`] when the file cannot be read.
    fn read(&self, path: &Path) -> Result<String, IngestError>;
}

/// Reads spec text from disk.
#[derive(Debug, Clone, Copy, Default)]
pub struct FileReader;

impl SourceReader for FileReader {
    fn read(&self, path: &Path) -> Result<String, IngestError> {
        std::fs::read_to_string(path)
            .map_err(|source| IngestError::Source { path: path.to_path_buf(), source })
    }
}

/// Reads spec text from a list of `(path, text)` pairs.
///
/// The whole pipeline is then drivable from memory, which is how the ingestion
/// tests run real recorded CLI output with no filesystem involved.
#[derive(Debug, Clone, Default)]
pub struct MemoryReader(Vec<(PathBuf, String)>);

impl MemoryReader {
    /// A reader holding `text` for `path`.
    #[must_use]
    pub fn with(mut self, path: impl Into<PathBuf>, text: impl Into<String>) -> Self {
        self.0.push((path.into(), text.into()));
        self
    }
}

impl SourceReader for MemoryReader {
    fn read(&self, path: &Path) -> Result<String, IngestError> {
        self.0.iter().find(|(held, _)| held == path).map(|(_, text)| text.clone()).ok_or_else(
            || IngestError::Source {
                path: path.to_path_buf(),
                source: std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "no text was provided for this path",
                ),
            },
        )
    }
}

/// What one run of the CLI over a spec set produces.
///
/// Two halves with different audiences. The graph is what the browser draws and
/// is kept small enough to send whole; the program is the expression trees, an
/// order of magnitude larger, which only the simulator reads and which
/// therefore never leaves the process.
#[derive(Debug)]
pub struct Ingestion {
    pub graph: SpecGraph,
    pub program: Program,
}

impl Ingestion {
    /// An empty ingestion attributed to `allium_version`.
    ///
    /// The passes write into one of these rather than taking a graph and a
    /// program separately: they all contribute to the same result, and threading
    /// two `&mut` arguments through five call sites is how they drift apart.
    #[must_use]
    pub fn empty(allium_version: impl Into<String>) -> Self {
        Self { graph: SpecGraph::new(allium_version), program: Program::new() }
    }
}

/// Build one graph from every spec file in `paths`.
///
/// # Errors
///
/// Returns [`IngestError`] when `paths` is empty, when the CLI cannot be run, or
/// when a spec file cannot be read.
pub fn ingest<R: AlliumRunner, S: SourceReader>(
    runner: &R,
    reader: &S,
    paths: &[PathBuf],
) -> Result<Ingestion, IngestError> {
    if paths.is_empty() {
        return Err(IngestError::NoSpecs);
    }
    let paths = distinct(paths)?;

    let mut into = Ingestion::empty(runner.version()?);
    let mut sources = std::collections::BTreeMap::new();

    for path in paths {
        let module = module_name(path);
        let source = reader.read(path)?;

        // Order matters; see the module documentation.
        let model = runner.run(Command::Model, path)?;
        model::ingest(&model, &module, &mut into.graph);
        analyse::ingest_diagnostics(&model, &module, &mut into.graph);

        let parsed = allium_parser::parse(&source);
        let file = path.to_string_lossy();
        // The trees first, straight off allium's typed module: the graph pass
        // below reads them back for the write-edges rather than parsing the
        // same clauses a second time out of JSON.
        clauses::ingest(&parsed.module, &module, &into.graph, &mut into.program);

        let ast = ast::document(&parsed, &source, &file)
            .map_err(|source| IngestError::Ast { path: path.clone(), source })?;
        parse::ingest(&ast, &module, &file, &source, &mut into);
        analyse::ingest_diagnostics(&ast, &module, &mut into.graph);

        let planned = runner.run(Command::Plan, path)?;
        plan::ingest(&planned, &module, &mut into.graph);
        analyse::ingest_diagnostics(&planned, &module, &mut into.graph);

        // Single-file, which is what a per-file pass can honestly ask for.
        // `analyse_with_cross_module` wants the resolved imports, triggers,
        // fields and statuses of the whole set; until it is given them, an
        // import that resolves to nothing is reported by the linking pass
        // below, which is the pass that can actually see the whole set.
        let analysed = allium_parser::analyse(&parsed.module, &source);
        let findings = ast::document(&analysed, &source, &file)
            .map_err(|source| IngestError::Ast { path: path.clone(), source })?;
        analyse::ingest_diagnostics(&findings, &module, &mut into.graph);
        analyse::ingest_findings(&findings, &module, &mut into.graph);

        // Last for this module, because it needs every node of it to have the
        // span the parse pass gave it.
        analyse::attribute(&mut into.graph, &module, &source);
        sources.insert(module, source);
    }

    link::link(&mut into.graph);
    // After every module, because a state is declared once and read anywhere:
    // a definition in one module may return a word another module's
    // enumeration declares.
    into.program.declare_states(into.graph.declared_states());
    for node in into.graph.nodes_of(crate::NodeKind::Config) {
        let crate::NodeDetail::Config(detail) = &node.detail else { continue };
        for parameter in &detail.parameters {
            if let Some(written) = &parameter.default_expr
                && crate::units::is_calendar_duration(written)
            {
                into.program.add_calendar_default(&node.module, &parameter.name, written);
            }
        }
    }

    // After linking, because an emission in one module wakes a listener in
    // another, and only the whole set has both.
    let unbound: Vec<_> = crate::listening::unbindable(&into.graph, &into.program)
        .iter()
        .map(|it| it.diagnostic(&into.graph, &sources))
        .collect();
    into.graph.diagnostics.extend(unbound);
    Ok(into)
}

/// `paths` with repeats dropped, or the first two that are one module.
///
/// The same file twice is one file named twice, not a clash with itself, and is
/// read once — whether or not it is spelled the same: `./specs/a.allium` and
/// `specs/a.allium` are one file, and so is a path through a link. Files are
/// compared canonicalised, falling back to the spelling for a path that does
/// not resolve (one held in memory, or one that is not there and will be
/// reported when read). Two different files with one stem are refused: see
/// [`IngestError::SameModule`]. Checked before the CLI is asked anything.
fn distinct(paths: &[PathBuf]) -> Result<Vec<&PathBuf>, IngestError> {
    let real = |path: &PathBuf| path.canonicalize().unwrap_or_else(|_| path.clone());
    let mut named: std::collections::BTreeMap<String, &PathBuf> = std::collections::BTreeMap::new();
    let mut kept = Vec::with_capacity(paths.len());
    for path in paths {
        let name = module_name(path);
        match named.get(&name) {
            Some(first) if *first == path || real(first) == real(path) => {}
            Some(first) => {
                return Err(IngestError::SameModule {
                    name,
                    first: (*first).clone(),
                    second: path.clone(),
                });
            }
            None => {
                named.insert(name, path);
                kept.push(path);
            }
        }
    }
    Ok(kept)
}

/// A spec file's module name: its file stem.
///
/// The same rule the `use` resolver applies to an import path, so a file and the
/// declaration importing it agree on what the module is called.
#[must_use]
pub fn module_name(path: &Path) -> String {
    path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::{
        graph::{NodeId, NodeKind},
        runner::MapRunner,
    };

    #[test]
    fn a_module_is_named_after_its_file() {
        assert_eq!(module_name(Path::new("specs/catalogue.allium")), "catalogue");
        assert_eq!(module_name(Path::new("catalogue.allium")), "catalogue");
        assert_eq!(module_name(Path::new("")), "");
    }

    #[test]
    fn ingesting_no_paths_says_so_rather_than_returning_an_empty_graph() {
        // An empty graph would render as a blank canvas and look like a spec
        // with nothing in it.
        let runner = MapRunner::new("allium 3.5.3");
        let error = ingest(&runner, &MemoryReader::default(), &[]).unwrap_err();
        assert!(matches!(error, IngestError::NoSpecs));
        assert!(error.to_string().contains("no .allium files found"));
    }

    /// Two files with one stem are one module name, so the second would merge
    /// into the first: same-named constructs fused, the first file's source
    /// replaced, and `use` unable to say which it meant. Refused, naming both.
    #[test]
    fn two_files_with_the_same_stem_are_refused() {
        let runner = MapRunner::new("v");
        let reader = MemoryReader::default().with("a/model.allium", "").with("b/model.allium", "");
        let paths = [PathBuf::from("a/model.allium"), PathBuf::from("b/model.allium")];
        let error = ingest(&runner, &reader, &paths).unwrap_err();
        match &error {
            IngestError::SameModule { name, first, second } => {
                assert_eq!(name, "model");
                assert_eq!(first, &PathBuf::from("a/model.allium"));
                assert_eq!(second, &PathBuf::from("b/model.allium"));
            }
            other => panic!("expected a SameModule error, got {other}"),
        }
        let message = error.to_string();
        assert!(message.contains("a/model.allium"), "{message}");
        assert!(message.contains("b/model.allium"), "{message}");
        assert!(message.contains("`model`"), "{message}");
    }

    /// One file named twice is not a clash with itself, and is read once.
    #[test]
    fn the_same_path_given_twice_is_not_a_collision() {
        let path = "catalogue.allium";
        let reader = MemoryReader::default().with(path, "entity Book {}\n");
        let paths = [PathBuf::from(path), PathBuf::from(path)];
        let graph = ingest(&minimal_runner(path), &reader, &paths).expect("ingests").graph;
        assert_eq!(graph.modules.len(), 1, "{:?}", graph.modules);
        assert_eq!(graph.nodes.len(), 1, "{:?}", graph.nodes);
    }

    /// One file under two spellings is one file, not two modules named alike.
    /// `Path` equality keeps a leading `.` and does not resolve `..`, so
    /// comparing spellings would tell somebody to rename a file with no twin.
    #[test]
    fn one_file_under_two_spellings_is_not_a_collision() {
        let dir = std::env::temp_dir()
            .join(format!("inspect-model-distinct-{}", std::process::id()))
            .join("specs");
        std::fs::create_dir_all(&dir).expect("a scratch directory");
        let file = dir.join("shop.allium");
        std::fs::write(&file, "").expect("a spec");
        let other = dir.join("..").join("specs").join("shop.allium");
        assert_ne!(file, other, "the two spellings must differ as paths");
        let result = distinct(&[file.clone(), other]).map(|kept| kept.len());
        let _ = std::fs::remove_dir_all(dir.parent().unwrap_or(&dir));
        assert_eq!(result.ok(), Some(1));
    }

    #[test]
    fn a_missing_document_is_reported_rather_than_skipped() {
        let runner = MapRunner::new("v");
        let reader = MemoryReader::default().with("a.allium", "");
        let error = ingest(&runner, &reader, &[PathBuf::from("a.allium")]).unwrap_err();
        assert!(matches!(error, IngestError::Run(RunError::NoFixture { .. })));
    }

    #[test]
    fn unreadable_source_names_the_file_it_could_not_read() {
        let runner = MapRunner::new("v").with(Command::Model, "a.allium", json!({}));
        let error =
            ingest(&runner, &MemoryReader::default(), &[PathBuf::from("a.allium")]).unwrap_err();
        match error {
            IngestError::Source { path, .. } => assert_eq!(path, PathBuf::from("a.allium")),
            other => panic!("expected a Source error, got {other}"),
        }
    }

    /// A runner holding the two documents the CLI is still asked for.
    ///
    /// The other two are not recorded any more: `parse` and `analyse` are
    /// library calls, so the fixture for them is the spec text the reader
    /// supplies — which is a better fixture, because it is the thing a person
    /// would actually have on disk.
    fn minimal_runner(path: &str) -> MapRunner {
        MapRunner::new("allium 3.5.3")
            .with(Command::Model, path, json!({"entities": [{"name": "Book", "kind": "internal"}]}))
            .with(Command::Plan, path, json!({"obligations": []}))
    }

    #[test]
    fn the_graph_is_attributed_to_the_cli_that_produced_it() {
        let path = "catalogue.allium";
        let reader = MemoryReader::default().with(path, "entity Book {}\n");
        let graph =
            ingest(&minimal_runner(path), &reader, &[PathBuf::from(path)]).expect("ingests").graph;
        assert_eq!(graph.allium_version, "allium 3.5.3");
    }

    #[test]
    fn the_parse_pass_gives_the_model_pass_node_its_span() {
        // The single most important thing the two-pass order buys: `model`
        // describes the entity and `parse` is the only source of where it is.
        let path = "catalogue.allium";
        let reader = MemoryReader::default().with(path, "entity Book {}\n");
        let graph =
            ingest(&minimal_runner(path), &reader, &[PathBuf::from(path)]).expect("ingests").graph;
        let node =
            graph.node(&NodeId::new("catalogue", NodeKind::Entity, "Book")).expect("the entity");
        // The real span of `entity Book {}` in the text above, because the
        // parse pass now parses that text rather than replaying a number
        // somebody typed into a fixture.
        assert_eq!(node.span, Some(crate::span::Span::new(0, 14)));
        assert_eq!(graph.nodes.len(), 1, "and does not duplicate it");
    }

    #[test]
    fn a_module_row_is_recorded_for_every_file() {
        let path = "catalogue.allium";
        let reader = MemoryReader::default().with(path, "");
        let graph =
            ingest(&minimal_runner(path), &reader, &[PathBuf::from(path)]).expect("ingests").graph;
        assert_eq!(graph.modules.len(), 1);
        assert_eq!(graph.modules[0].name, "catalogue");
        assert_eq!(graph.modules[0].path, "catalogue.allium");
    }

    #[test]
    fn the_file_reader_returns_the_file_it_was_pointed_at() {
        // The one place this crate touches the filesystem, and the source it
        // returns is what every clause in the inspector is sliced from. A
        // reader that returned the empty string would silently blank every
        // clause and every source preview.
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/specs/catalogue.allium");
        let text = FileReader.read(&path).expect("the fixture spec is readable");
        assert!(text.contains("entity Book {"), "the real contents came back");
        assert!(text.len() > 500, "and not a truncated or invented string");
    }

    #[test]
    fn the_file_reader_names_the_file_it_could_not_read() {
        let error = FileReader.read(Path::new("/nonexistent/nope.allium")).unwrap_err();
        match error {
            IngestError::Source { path, .. } => {
                assert_eq!(path, PathBuf::from("/nonexistent/nope.allium"));
            }
            other => panic!("expected a Source error, got {other}"),
        }
    }

    #[test]
    fn a_memory_reader_returns_what_it_was_given() {
        let reader = MemoryReader::default().with("a.allium", "entity A {}");
        assert_eq!(reader.read(Path::new("a.allium")).expect("held"), "entity A {}");
        assert!(reader.read(Path::new("b.allium")).is_err());
    }
}
