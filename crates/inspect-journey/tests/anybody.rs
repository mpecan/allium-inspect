//! Words that fit anybody, held across the whole repository.
//!
//! `docs/journeys/reference.md` asks for a role or a plain noun in a journey's
//! name (`SomeoneJoins`, not the pronoun spelling of it) and singular *they*
//! in its sentences. A sentence asking for that is the shape this repository
//! keeps meeting: nobody re-reads it, and the next fixture copied from an old
//! one carries the old words forward. So the asking is checked here, over
//! every file a person writes in this repository: specs, journeys, fixtures,
//! code and its comments, tests, scripts, docs, the justfile, workflows and
//! configuration.
//!
//! A **gendered pronoun** is looked for as a word of its own, in any case, and
//! as a **piece of an identifier**: a journey named after what a pronoun does,
//! a binding called after whose phone it is, a test named for whom a condition
//! faces. A plain word boundary finds none of those, because to `grep -w` a
//! name is one word.
//!
//! What is not looked at: what this repository did not write — what
//! `.gitignore` keeps out (`node_modules`, the built UI bundle, `target`),
//! named in [`NOT_WRITTEN_HERE`], and the generated or quoted files named in
//! [`NOT_OURS`] — and binary files. A
//! line that must mention the old spelling to say what not to write is named
//! in [`ALLOWED`], with the file it is in, so an exception is a decision
//! someone can read.

#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use std::path::{Path, PathBuf};

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The words looked for. This file is the one place allowed to list them.
fn pronouns() -> Vec<String> {
    ["she", "he", "her", "him", "his", "hers", "herself", "himself"]
        .iter()
        .map(|word| (*word).to_owned())
        .collect()
}

/// Files the repository holds but did not write, each with why.
const NOT_OURS: &[(&str, &str)] = &[
    ("CHANGELOG.md", "release-please writes it from commit messages"),
    ("Cargo.lock", "cargo writes it"),
    ("ui/package-lock.json", "npm writes it"),
    ("LICENSE", "the licence's own text"),
    ("NOTICE", "third-party notices, quoted"),
    ("ui/public/THIRD-PARTY.txt", "third-party licences, quoted"),
];

/// `(file, identifier)` pairs that name the old spelling in order to rule it
/// out — the guidance itself, saying what not to write.
const ALLOWED: &[(&str, &str)] =
    &[("CLAUDE.md", "SheJoins"), ("docs/journeys/reference.md", "SheJoins")];

/// Directories, by name, that hold what this repository did not write: what
/// `.gitignore` keeps out, plus git's own. The walk does not ask git, because
/// `cargo mutants` runs this test in a copy of the tree with no `.git` in it.
const NOT_WRITTEN_HERE: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    "mutants.out",
    "mutants.out.old",
    "dist",
    "coverage",
    "test-results",
    // The built UI bundle, `crates/inspect-server/assets`.
    "assets",
    ".idea",
    ".vscode",
    ".playwright-mcp",
];

fn files(root: &Path, at: &Path, found: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(at) else { return };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        // A link is somebody else's file seen twice: `apps/journey/docs` is
        // `docs/journeys`, so that each crate can ship its docs.
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            if !NOT_WRITTEN_HERE.contains(&name.as_str()) {
                files(root, &path, found);
            }
            continue;
        }
        // The Finder's, coverage's and the TypeScript compiler's leavings.
        if name == ".DS_Store" || name == "lcov.info" || name.ends_with(".tsbuildinfo") {
            continue;
        }
        let relative =
            path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        if !NOT_OURS.iter().any(|(theirs, _)| *theirs == relative) {
            found.push(relative);
        }
    }
}

/// The files read, relative to the repository and spelled with `/`: every
/// file under it, the justfile, workflows and configuration included, apart
/// from [`NOT_WRITTEN_HERE`] and [`NOT_OURS`].
fn scanned(root: &Path) -> Vec<String> {
    let mut all = Vec::new();
    files(root, root, &mut all);
    all.sort();
    all
}

/// The words of `line`: runs of letters and digits, so an underscore parts a
/// `snake_case` name.
fn words(line: &str) -> impl Iterator<Item = &str> {
    line.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty())
}

/// The pieces of a `CamelCase` word. A piece starts at a capital that follows
/// a small letter or a digit (`step2Her`), and at the last capital of a run
/// that a small letter follows (`URLHe` is `URL` and `He`). A run of capitals
/// on its own stays one piece, so `HE` is a piece and `THEY` is not two.
fn pieces(word: &str) -> Vec<&str> {
    let letters: Vec<(usize, char)> = word.char_indices().collect();
    let mut found = Vec::new();
    let mut start = 0;
    for (index, &(at, letter)) in letters.iter().enumerate() {
        let Some(&(_, before)) = index.checked_sub(1).and_then(|i| letters.get(i)) else {
            continue;
        };
        let after = letters.get(index + 1).map(|&(_, after)| after);
        let starts = letter.is_uppercase()
            && (before.is_lowercase()
                || before.is_numeric()
                || (before.is_uppercase() && after.is_some_and(char::is_lowercase)));
        if starts {
            found.push(&word[start..at]);
            start = at;
        }
    }
    found.push(&word[start..]);
    found
}

/// Every place in `text` that picks a gender, as `file:line: word`.
fn findings(relative: &str, text: &str, pronouns: &[String]) -> Vec<String> {
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        for word in words(line) {
            let picks = pieces(word)
                .iter()
                .any(|piece| pronouns.iter().any(|pronoun| piece.eq_ignore_ascii_case(pronoun)));
            if picks && !ALLOWED.contains(&(relative, word)) {
                found.push(format!("{relative}:{}: {word}", index + 1));
            }
        }
    }
    found
}

#[test]
fn the_repository_picks_no_gender() {
    let root = repository();
    let pronouns = pronouns();
    let this = Path::new(file!()).file_name().unwrap().to_owned();

    let all = scanned(&root);
    assert!(all.len() > 100, "the scan found the repository: {} files", all.len());

    let mut found = Vec::new();
    for relative in all {
        let path = root.join(&relative);
        if path.file_name() == Some(this.as_os_str()) {
            continue;
        }
        // Binary files — pictures, mostly — have no words to read.
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        found.extend(findings(&relative, &text, &pronouns));
    }

    assert!(
        found.is_empty(),
        "{} places pick a gender; see docs/journeys/reference.md, *Words that fit anybody*:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// The scan itself, so that an empty result is a finding about the repository
/// and not a scanner that could not see.
#[test]
fn the_scan_finds_what_it_is_for() {
    let pronouns = pronouns();
    let journey = "journey SheJoins {\n    1. she borrows it\n}\n";
    let found = findings("a.journey", journey, &pronouns);
    assert_eq!(found, ["a.journey:1: SheJoins", "a.journey:2: she"]);

    // Inside a name, whichever way it is spelled.
    for name in [
        "AMemberIsWithinHerLimit",
        "his_phone",
        "faces_her",
        "HIS_PHONE",
        "HeLeaves",
        // After a run of capitals, or after a digit.
        "TheURLHeSent",
        "APIHeReads",
        "step2HerLimit",
        "Step2HisTurn",
    ] {
        assert_eq!(findings("a", name, &pronouns).len(), 1, "{name}");
    }

    // Case does not hide a bare one, and a word around one is not one.
    assert_eq!(findings("a", "THEY SAID HIS", &pronouns).len(), 1);
    for clean in [
        "there",
        "the",
        "hero",
        "Header",
        "Hello",
        "this",
        "share",
        "THEY",
        "OTHER",
        "TheirLimit",
        "URLHeader",
        "HTTPHeaders",
        "step2Hero",
        "UTF8Here",
    ] {
        assert!(findings("a", clean, &pronouns).is_empty(), "{clean}");
    }

    // An exception is held to its file.
    let rule = "SheJoins";
    assert!(findings("CLAUDE.md", rule, &pronouns).is_empty());
    assert_eq!(findings("elsewhere.md", rule, &pronouns).len(), 1);
}

/// The files read are the files the repository wrote, wherever they sit: a
/// pronoun in the justfile or a workflow is as much this repository's as one
/// in a doc.
#[test]
fn the_scan_reads_every_file_the_repository_wrote() {
    let read = scanned(&repository());
    for ours in [
        "README.md",
        "justfile",
        ".allium-inspect.toml",
        ".github/workflows/check.yml",
        "ui/index.html",
        "ui/vite.config.ts",
        "ui/playwright.config.ts",
        "ui/svelte.config.js",
        "docs/journeys/reference.md",
        "crates/inspect-journey/src/title.rs",
    ] {
        assert!(read.iter().any(|path| path == ours), "{ours} is read");
    }
    for theirs in ["CHANGELOG.md", "Cargo.lock", "LICENSE", "ui/package-lock.json"] {
        assert!(!read.iter().any(|path| path == theirs), "{theirs} is not read");
    }
    assert!(
        !read.iter().any(|path| {
            path.contains("node_modules/")
                || path.starts_with("target/")
                || path.starts_with(".git/")
        }),
        "what was installed or built is not read"
    );
}
