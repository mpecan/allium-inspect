//! Ingestion of allium's four JSON documents into a single linked graph.
//!
//! Allium answers four different questions about a specification and
//! none of them alone is enough to draw it:
//!
//! | command   | carries                                                    |
//! |-----------|------------------------------------------------------------|
//! | `model`   | entities, fields, relationships, transition graphs, enums  |
//! | `parse`   | the full byte-spanned AST — the only source of rule clauses |
//! | `plan`    | test obligations, including each rule's trigger/entity deps |
//! | `analyse` | reachability, deadlock and conflict findings               |
//!
//! This crate runs all four per spec file, merges them into a `Module`, links
//! modules to each other through their `use` declarations, and projects the
//! result into the view graphs the UI draws.
//!
//! Nothing here touches a clock, a socket or a random number generator, and the
//! CLI itself is reached only through the `AlliumRunner` trait — so the whole
//! crate is testable against recorded fixtures with no `allium` binary present.
//! The filesystem is read in two places, both named for it: [`FileReader`]
//! reads a spec's text, and [`discover()`] finds the specs under a directory.

#![forbid(unsafe_code)]

pub mod binding;
pub mod cardinality;
pub mod diagnostic;
pub mod discover;
pub mod graph;
pub mod ingest;
pub mod library;
pub mod listening;
pub mod program;
pub mod runner;
pub mod span;
pub mod units;

pub use diagnostic::{Diagnostic, Finding, Location, Severity};
pub use discover::discover;
pub use graph::{
    ConstructDetail, Edge, EdgeKind, Module, ModuleDetail, Node, NodeDetail, NodeId, NodeKind,
    NodeSummary, Obligation, Outline, OutlineNode, SpecGraph, SymbolIndex, Symbols, digest,
};
pub use ingest::{
    FileReader, IngestError, Ingestion, MemoryReader, SourceReader, ingest, module_name,
};
pub use library::{ALLIUM_PARSER_VERSION, ChosenRunner, LibraryRunner};
pub use program::{
    Boundary, Context, Derivations, Function, Party, PerMember, Program, RuleAst, derived_key,
};
pub use runner::{AlliumRunner, Command, MapRunner, ProcessRunner, RunError};
pub use span::{LineIndex, Position, Span};
