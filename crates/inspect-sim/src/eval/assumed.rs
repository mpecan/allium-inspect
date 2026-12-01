//! What a decided answer assumed: the channel beside [`super::Unresolved`].
//!
//! An unknown says *this could not be settled*. An assumption says *this was
//! settled, on a stated convention*: `1.month < 31.days` holds, taken at 30
//! days to a month, because no date said which month. The verdict stays
//! decided — but a reader who is not told the convention was used cannot tell
//! a computed answer from an assumed one, and an assumption nobody reports is
//! a guess. So every use is recorded, and it reaches the rule panel, the
//! journey report and `allium-journey walk`.
//!
//! **Recorded where it happens, not returned.** An [`super::Evaluation`] is
//! built in some eighty places and merged in over a hundred more; a second
//! list on it would be dropped by whichever merge forgot it, silently — the
//! exact failure this exists to prevent. Instead every [`Env`] carries a
//! [`Notes`] sink, shared by every scope made from it, and whoever builds the
//! environment for a clause drains it after.

use std::{cell::Cell, rc::Rc};

use inspect_model::Span;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::Env;

/// A decided answer that relied on a convention, and where.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct Assumption {
    /// The convention, in the reader's terms: see [`crate::calendar::CONVENTION`].
    pub convention: String,
    /// The sub-expression whose answer relied on it, as the spec wrote it.
    pub expression: Option<String>,
    pub span: Option<Span>,
}

/// Where assumptions are recorded while something is evaluated.
///
/// Cloned, it is the same sink: every environment made from one records into
/// it. Each assumption is kept once, in the order first made, so the same
/// comparison read for three instances says so once.
#[derive(Clone, Default)]
pub struct Notes(Rc<Cell<Vec<Assumption>>>);

impl std::fmt::Debug for Notes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let held = self.0.take();
        let shown = f.debug_tuple("Notes").field(&held).finish();
        self.0.set(held);
        shown
    }
}

impl Notes {
    /// Record `assumption`, unless it is already recorded.
    pub fn note(&self, assumption: Assumption) {
        let mut held = self.0.take();
        if !held.contains(&assumption) {
            held.push(assumption);
        }
        self.0.set(held);
    }

    /// Record each of `assumptions`.
    pub fn extend(&self, assumptions: impl IntoIterator<Item = Assumption>) {
        for assumption in assumptions {
            self.note(assumption);
        }
    }

    /// Everything recorded since the last take, leaving the sink empty.
    #[must_use]
    pub fn take(&self) -> Vec<Assumption> {
        self.0.take()
    }
}

impl<'a> Env<'a> {
    /// The same environment, recording what it assumes into `notes`.
    #[must_use]
    pub fn noting(mut self, notes: &Notes) -> Self {
        self.notes = notes.clone();
        self
    }

    /// Where this environment records what it assumes.
    #[must_use]
    pub fn notes(&self) -> &Notes {
        &self.notes
    }

    /// Record that `convention` decided `span`'s answer.
    pub(crate) fn assume(&self, convention: &str, span: Option<Span>) {
        self.notes.note(Assumption {
            convention: convention.to_owned(),
            expression: span.and_then(|span| span.slice(self.source)).map(str::to_owned),
            span,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(expression: &str) -> Assumption {
        Assumption {
            convention: "c".to_owned(),
            expression: Some(expression.to_owned()),
            span: None,
        }
    }

    #[test]
    fn a_sink_keeps_each_assumption_once_in_the_order_made_and_empties_on_take() {
        let notes = Notes::default();
        let shared = notes.clone();
        notes.note(said("b"));
        shared.extend([said("a"), said("b")]);
        assert_eq!(notes.take(), [said("b"), said("a")]);
        assert!(shared.take().is_empty());
    }

    #[test]
    fn showing_a_sink_shows_what_it_holds_and_keeps_it() {
        // Debug has to take the list out of the Cell to look at it. Showing it
        // must put it back: a sink that empties when somebody logs it loses the
        // notes a reader was owed.
        let notes = Notes::default();
        notes.note(said("a"));
        let shown = format!("{notes:?}");
        assert!(shown.starts_with("Notes("), "{shown}");
        assert!(shown.contains("\"a\""), "{shown}");
        assert_eq!(notes.take(), [said("a")], "showing it kept it");
    }
}
