//! `model` and `plan` as library calls rather than process launches.
//!
//! [`LibraryRunner`] answers the two commands [`crate::runner::ProcessRunner`]
//! launches `allium` for, with `allium_parser::extract_domain_model` and
//! `allium_parser::generate_test_plan`. The document is the one the CLI prints:
//! the CLI serialises the same value and adds the parse diagnostics with a
//! 1-based position in the file, so this does the same.
//!
//! One difference has to be undone. The CLI is built without serde_json's
//! `preserve_order`, so it prints every object's keys sorted; this workspace
//! turns `preserve_order` on, so the same value would keep the order its struct
//! declares. The plan pass reads an obligation's `detail` in key order, so the
//! keys are sorted here as the CLI sorts them.
//!
//! The text comes through a [`SourceReader`], so a set held in memory (an
//! uploaded folder, a page with no disk behind it) ingests with no filesystem
//! and no process at all.
//!
//! [`ChosenRunner`] is what the two binaries use: the library, unless a person
//! named an `allium` binary to run instead.

use std::path::Path;

use allium_parser::{diagnostic::Severity, lexer::SourceMap};
use serde_json::{Value, json};

use crate::{
    ingest::{FileReader, SourceReader},
    runner::{AlliumRunner, Command, ProcessRunner, RunError},
};

/// The `allium-parser` this is built against, the exact pin in the workspace
/// `Cargo.toml`. The crate does not export its own version, so
/// `scripts/allium-upgrade.sh` moves this with the pin, and a test compares it
/// with `Cargo.lock`.
pub const ALLIUM_PARSER_VERSION: &str = "3.10.0";

/// Answers `model` and `plan` in process, reading spec text through `R`.
#[derive(Debug, Clone, Default)]
pub struct LibraryRunner<R> {
    reader: R,
}

impl<R: SourceReader> LibraryRunner<R> {
    /// A runner reading each spec's text through `reader`.
    pub fn new(reader: R) -> Self {
        Self { reader }
    }
}

impl<R: SourceReader> AlliumRunner for LibraryRunner<R> {
    fn run(&self, command: Command, path: &Path) -> Result<Value, RunError> {
        let source = self.reader.read(path).map_err(|error| RunError::Failed {
            command,
            path: path.to_path_buf(),
            status: "unreadable".to_owned(),
            stderr: error.to_string(),
        })?;
        let parsed = allium_parser::parse(&source);
        let document = match command {
            Command::Model => {
                serde_json::to_value(allium_parser::extract_domain_model(&parsed.module, &source))
            }
            Command::Plan => {
                serde_json::to_value(allium_parser::generate_test_plan(&parsed.module, &source))
            }
        };
        let mut document = document.map_err(|error| RunError::NotJson {
            command,
            path: path.to_path_buf(),
            detail: error.to_string(),
        })?;
        if let Value::Object(map) = &mut document {
            map.insert("diagnostics".to_owned(), diagnostics(&parsed.diagnostics, path, &source));
        }
        Ok(sorted(document))
    }

    fn version(&self) -> Result<String, RunError> {
        Ok(format!("allium-parser {ALLIUM_PARSER_VERSION}"))
    }
}

/// The library, or the `allium` binary a person named.
///
/// `model` and `plan` come from the library, so nothing has to be installed.
/// Naming a binary (`--allium`, or `allium` in the config file) runs that
/// instead: a way to see what the CLI a reader actually has would say.
#[derive(Debug, Clone)]
pub enum ChosenRunner {
    /// In process, through `allium_parser`.
    Library(LibraryRunner<FileReader>),
    /// The named binary, launched once per spec and command.
    Process(ProcessRunner),
}

impl ChosenRunner {
    /// The binary when one is named, the library otherwise.
    pub fn new(binary: Option<&Path>) -> Self {
        match binary {
            Some(binary) => Self::Process(ProcessRunner::new(binary)),
            None => Self::Library(LibraryRunner::new(FileReader)),
        }
    }
}

impl AlliumRunner for ChosenRunner {
    fn run(&self, command: Command, path: &Path) -> Result<Value, RunError> {
        match self {
            Self::Library(runner) => runner.run(command, path),
            Self::Process(runner) => runner.run(command, path),
        }
    }

    fn version(&self) -> Result<String, RunError> {
        match self {
            Self::Library(runner) => runner.version(),
            Self::Process(runner) => runner.version(),
        }
    }
}

/// `value` with every object's keys in the order the CLI prints them: sorted.
fn sorted(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<(String, Value)> = map.into_iter().collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            Value::Object(entries.into_iter().map(|(key, value)| (key, sorted(value))).collect())
        }
        Value::Array(items) => Value::Array(items.into_iter().map(sorted).collect()),
        other => other,
    }
}

/// The parse diagnostics the way `allium model` and `allium plan` print them.
fn diagnostics(found: &[allium_parser::Diagnostic], path: &Path, source: &str) -> Value {
    let lines = SourceMap::new(source);
    Value::Array(
        found
            .iter()
            .map(|diagnostic| {
                let (line, col) = lines.line_col(diagnostic.span.start);
                let severity = match diagnostic.severity {
                    Severity::Error => "error",
                    Severity::Warning => "warning",
                    Severity::Info => "info",
                };
                json!({
                    "code": diagnostic.code,
                    "severity": severity,
                    "message": diagnostic.message,
                    "location": {
                        "file": path.display().to_string(),
                        "line": line + 1,
                        "col": col + 1,
                    },
                })
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    #[test]
    fn with_no_binary_named_the_library_answers() {
        let runner = ChosenRunner::new(None);
        assert!(matches!(runner, ChosenRunner::Library(_)));
        assert_eq!(runner.version().unwrap(), format!("allium-parser {ALLIUM_PARSER_VERSION}"));
    }

    #[test]
    fn a_named_binary_is_run_and_its_absence_is_reported_by_name() {
        let runner = ChosenRunner::new(Some(Path::new("/nowhere/at/all/allium")));
        assert!(matches!(runner, ChosenRunner::Process(_)));
        let error = runner.run(Command::Model, Path::new("a.allium")).unwrap_err();
        assert!(
            matches!(&error, RunError::NotFound { binary } if binary == Path::new("/nowhere/at/all/allium")),
            "{error}"
        );
    }
}
