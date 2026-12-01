//! What the spec owes tests, as `allium plan` derives it.
//!
//! An obligation belongs to a module and names the construct it is owed by.
//! Which node that is, is decided here and nowhere else: the browser is sent a
//! construct's obligations already attached, and whatever attaches to no
//! construct is sent beside them as such, so the join can never drop one.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::Node;
use crate::span::Span;

/// One test a construct owes, as `allium plan` derives it.
///
/// Shown against the node it belongs to, so a rule's card can say what would
/// have to be asserted for it to count as covered. The category is kept as the
/// CLI's own string rather than an enum: there are seventeen of them today, they
/// grow with releases, and none of this crate's behaviour branches on which.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct Obligation {
    /// The CLI's stable id, such as `rule-success.BorrowCopy`.
    pub id: String,
    /// The CLI's category, such as `rule_success` or `transition_edge`.
    pub category: String,
    pub description: String,
    /// What it is owed by: `BorrowCopy`, `Loan.status`.
    pub construct: String,
    pub module: String,
    pub span: Option<Span>,
    /// The expression the obligation is about, when `allium plan` names one:
    /// the precondition that must fail, the creation that must happen.
    pub expression: Option<ObligationExpression>,
}

impl Obligation {
    /// Whether this obligation is owed by `node`.
    ///
    /// The CLI names a rule bare (`BorrowCopy`) and a field lifecycle as a
    /// dotted path (`Loan.status`), so a node owns what names it exactly and
    /// what names something inside it. `Book` does not own `BookCopy`: the dot
    /// is what makes it "inside".
    #[must_use]
    pub fn is_about(&self, node: &Node) -> bool {
        self.module == node.module
            && self
                .construct
                .strip_prefix(node.name.as_str())
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
    }
}

/// What `allium plan` says an obligation is about, located in the source.
///
/// The CLI's `expression` is usually a verbatim slice of the file, and not
/// always: a constructor call written across lines comes back collapsed onto
/// one, and several statements come back re-joined with their indentation
/// dropped. Showing that as if the author wrote it would be the small lie
/// stipulation 3 forbids, so the text is found in the file and sliced from
/// there, and when it cannot be found the CLI's words are kept and said to be
/// the CLI's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct ObligationExpression {
    /// The CLI's own text, kept for when it cannot be found in the source.
    pub reported: String,
    /// Where `reported` is in the source, sliced verbatim, in order. Empty
    /// when it could not be located.
    pub parts: Vec<SourcePart>,
    /// The parts collapsed to one line the way a clause is (comments dropped,
    /// whitespace squeezed), for the panel; `None` when `parts` is empty.
    pub one_line: Option<String>,
}

/// A piece of the author's text and where it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct SourcePart {
    pub span: Span,
    pub text: String,
}

/// A total order over every field of an obligation: module, id and span
/// first, because those are what tell two obligations apart in practice.
pub(super) fn order(obligation: &Obligation) -> impl Ord + '_ {
    (
        (&obligation.module, &obligation.id, obligation.span),
        (&obligation.category, &obligation.construct, &obligation.description),
        obligation.expression.as_ref().map(|expression| &expression.reported),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::NodeKind;

    fn owed_by(module: &str, construct: &str) -> Obligation {
        Obligation {
            id: "x".to_owned(),
            category: "rule_success".to_owned(),
            description: String::new(),
            construct: construct.to_owned(),
            module: module.to_owned(),
            span: None,
            expression: None,
        }
    }

    #[test]
    fn an_obligation_is_about_the_node_it_names_or_something_inside_it() {
        let book = Node::new("catalogue", NodeKind::Entity, "Book");
        let cases = [
            ("catalogue", "Book", true),
            ("catalogue", "Book.status", true),
            ("catalogue", "BookCopy", false),
            ("catalogue", "Boo", false),
            ("catalogue", "", false),
            ("catalogue", "Copy.Book", false),
            ("lending", "Book", false),
        ];
        for (module, construct, expected) in cases {
            assert_eq!(
                owed_by(module, construct).is_about(&book),
                expected,
                "{module}/{construct} about catalogue/Book"
            );
        }
    }
}
