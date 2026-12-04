//! Journeys written against an Allium spec: parsed, checked, and walked.
//!
//! Allium says what each rule does when its trigger happens, and has no
//! construct for saying what a person does next. This crate is the missing
//! script: a journey is one or more actors' paths through acts the spec
//! permits, and running one asks the specification whether it supports what
//! somebody says a person should be able to do.
//!
//! The direction matters. A journey is not a test written after a spec — it is
//! the demand written first, and a step naming a surface the spec does not have
//! is not an error but a requirement nobody has met. So a report is a ledger of
//! what the specification still owes, and `Verdict::Unspecified` is a first
//! class answer rather than a failure to parse.
//!
//! Pure, like the two crates it sits on. No clock, no filesystem, no process.

mod answers;
mod assert;
pub mod check;
mod clauses;
mod compare;
mod config;
mod drive;
pub mod evidence;
mod facing;
mod grounds;
mod guard;
pub mod journey;
pub mod outcome;
pub mod parse;
mod reach;
pub mod report;
pub mod run;
mod said;
mod shapes;
mod standing;
mod states;
mod terms;
mod tie;
pub mod title;
pub mod touched;
mod uses;
mod words;
mod world;

pub use check::{Note, Verdict, check};
pub use evidence::{
    Claim, Declared, Frame, Manifest, Resolution, Shot, Standing, StepEvidence, StepId, Undeclared,
    claims, resolve, seal, step_texts,
};
pub use journey::{
    Assertion, Axis, Cast, Caught, Clause, Comparison, Given, Journey, Path, Rename, Step, Subject,
    Term, Use, Where,
};
pub use parse::{ParseError, parse};
pub use report::{Strictness, as_json, passes, render};
pub use run::{
    CastMember, Ground, Handed, Origin, Outcome, Started, Walk, Walked, beneath,
    notes_outside_steps, walk,
};
pub use touched::{Touch, Touched};
