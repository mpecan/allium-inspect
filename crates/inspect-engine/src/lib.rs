//! The answers a published page cannot fetch, computed in the browser.
//!
//! A page published with `allium-inspect --export` has no server behind it.
//! Most of what the browser asks for is fixed for a given spec, so the export
//! writes it out as files. Two answers are not: a simulator step depends on
//! the world the reader built, and a text search on the words they typed. This
//! crate gives both, from the same code the server runs, compiled to
//! WebAssembly.
//!
//! It reads the spec itself from the [`Bundle`] the export wrote — the text of
//! every file and the digest the rest of the page is stamped with — so nothing
//! the server computes is restated in JavaScript, and nothing can drift.
//!
//! The digest is carried rather than recomputed. It is a hash of the graph,
//! and `DefaultHasher` writes a `usize` at the platform's width: four bytes in
//! wasm32 and eight on the machine that ran the export. Recomputed here it
//! would never match the outline, and the browser drops a search answer that
//! names another version of the spec.
//!
//! Pure, like the crates it sits on. No clock, no filesystem, no process.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use inspect_model::{
    Ingestion, LibraryRunner, MemoryReader, Program, SpecGraph, SymbolIndex, Symbols,
    graph::{DEFAULT_LIMIT, Scope},
    ingest, module_name,
};
use inspect_sim::{
    StepOutcome, World,
    setup::{Setup, setup},
    step::{Sources, step},
    world::Event,
};
use serde::{Deserialize, Serialize};

pub mod text;
#[cfg(target_arch = "wasm32")]
mod wasm;

/// What a published page ships for the engine to read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bundle {
    /// The fingerprint the export stamped on every file it wrote.
    pub digest: String,
    /// Every spec file, by the path the export read it under.
    pub files: Vec<SpecFile>,
}

/// One spec file's text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecFile {
    /// Relative to the project, never the machine: this is published.
    pub path: String,
    pub text: String,
}

/// A spec read into memory, ready to step and search.
#[derive(Debug)]
pub struct Engine {
    digest: String,
    graph: SpecGraph,
    program: Program,
    texts: Sources,
    symbols: SymbolIndex,
}

impl Engine {
    /// Read `bundle` the way the server reads files.
    ///
    /// # Errors
    ///
    /// Says why, when the spec cannot be read: the same failure the server
    /// would have refused to start on.
    pub fn read(bundle: Bundle) -> Result<Self, String> {
        let mut reader = MemoryReader::default();
        let mut paths = Vec::new();
        let mut texts = Sources::new();
        for file in &bundle.files {
            let path = PathBuf::from(&file.path);
            reader = reader.with(&path, file.text.clone());
            texts.insert(module_name(&path), file.text.clone());
            paths.push(path);
        }
        let runner = LibraryRunner::new(reader.clone());
        let Ingestion { graph, program } =
            ingest(&runner, &reader, &paths).map_err(|error| error.to_string())?;
        let symbols = SymbolIndex::new(
            &graph,
            texts.iter().map(|(module, text)| (module.as_str(), text.as_str())),
        );
        Ok(Self { digest: bundle.digest, graph, program, texts, symbols })
    }

    /// The graph the engine read, for checking it against the one exported.
    #[must_use]
    pub fn graph(&self) -> &SpecGraph {
        &self.graph
    }

    /// What `/api/sim/setup` answers.
    #[must_use]
    pub fn setup(&self) -> Setup {
        setup(&self.graph)
    }

    /// What `/api/sim/step` answers.
    #[must_use]
    pub fn step(&self, world: &World, event: &Event) -> StepOutcome {
        step(&self.graph, &self.program, &self.texts, world, event)
    }

    /// What `/api/symbols` answers, read from the same parameters.
    ///
    /// # Errors
    ///
    /// The message the server's 400 carries, for a scope it does not know.
    pub fn symbols(
        &self,
        query: &str,
        scope: Option<&str>,
        limit: Option<usize>,
    ) -> Result<Symbols, String> {
        let scope = match scope {
            None => Scope::All,
            Some(text) => Scope::parse(text)
                .ok_or_else(|| format!("`scope` must be `all` or `text`, not `{text}`"))?,
        };
        Ok(self.symbols.find(&self.digest, query, scope, limit.unwrap_or(DEFAULT_LIMIT)))
    }
}
