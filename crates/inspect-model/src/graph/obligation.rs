//! What the spec owes tests, as `allium plan` derives it.
//!
//! An obligation belongs to a module and names the construct it is owed by.
//! Which node that is, is decided here and nowhere else: the browser is sent a
//! construct's obligations already attached, and whatever attaches to no
//! construct is sent beside them as such, so the join can never drop one.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Node, NodeKind};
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
    /// What else `allium plan` says the test is about — the fields an entity
    /// must have, the two states of a transition — in the CLI's own key order.
    /// Kept as the CLI reports it rather than read into types: the shape
    /// differs by category and grows with releases. Empty when it says none.
    pub detail: Vec<PlanFact>,
}

/// One entry of an obligation's [`detail`](Obligation::detail): `entity` with
/// `Book`, `fields` with `flag` and `is_admin`.
///
/// Text values are kept as they are; a number, a boolean, `null` or anything
/// nested is kept as the JSON allium plan wrote, so nothing in it is lost.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct PlanFact {
    pub key: String,
    pub values: Vec<String>,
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

    /// The one node of `nodes` that owns this obligation, if any does.
    ///
    /// Every node it [is about](Self::is_about) is a candidate, and more than
    /// one is common: a rule and the trigger named after it share a name. The
    /// obligation goes to exactly one of them — by kind (see `owning_rank`),
    /// then by id — so a construct never lists a test another construct owes,
    /// and the module's obligations add up to the module's obligations.
    #[must_use]
    pub fn owner<'n>(&self, nodes: impl IntoIterator<Item = &'n Node>) -> Option<&'n Node> {
        nodes
            .into_iter()
            .filter(|node| self.is_about(node))
            .min_by(|a, b| (owning_rank(a.kind), &a.id).cmp(&(owning_rank(b.kind), &b.id)))
    }
}

/// Which kind owns an obligation when several nodes in a module share the
/// name it gives, lowest first. A construct that declares behaviour or state
/// comes before one that merely carries its name: a trigger is named after the
/// rule it starts, and an actor may be named after the entity it identifies.
fn owning_rank(kind: NodeKind) -> u8 {
    match kind {
        NodeKind::Rule => 0,
        NodeKind::Entity => 1,
        NodeKind::Value => 2,
        NodeKind::Variant => 3,
        NodeKind::Surface => 4,
        NodeKind::Invariant => 5,
        NodeKind::Config => 6,
        NodeKind::Enum => 7,
        NodeKind::External => 8,
        NodeKind::Actor => 9,
        NodeKind::Trigger => 10,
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
        &obligation.detail,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owed_by(module: &str, construct: &str) -> Obligation {
        Obligation {
            id: "x".to_owned(),
            category: "rule_success".to_owned(),
            description: String::new(),
            construct: construct.to_owned(),
            module: module.to_owned(),
            span: None,
            expression: None,
            detail: Vec::new(),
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

    #[test]
    fn of_two_nodes_sharing_a_name_the_declaring_one_owns_the_obligation() {
        // A rule and the trigger it is named after (`rule Poll` / `when:
        // Poll(u)`) are two nodes called `Poll`; an actor and an entity may
        // share a name too. One obligation, one owner.
        let rule = Node::new("m", NodeKind::Rule, "Poll");
        let trigger = Node::new("m", NodeKind::Trigger, "Poll");
        let actor = Node::new("m", NodeKind::Actor, "Reader");
        let entity = Node::new("m", NodeKind::Entity, "Reader");
        let elsewhere = Node::new("n", NodeKind::Rule, "Poll");
        let nodes = [&trigger, &rule, &actor, &entity, &elsewhere];
        let id = |node: Option<&Node>| node.map(|node| node.id.to_string());
        assert_eq!(id(owed_by("m", "Poll").owner(nodes)), Some(rule.id.to_string()));
        assert_eq!(id(owed_by("m", "Reader.status").owner(nodes)), Some(entity.id.to_string()));
        assert_eq!(id(owed_by("m", "Nobody").owner(nodes)), None);
        // A trigger alone with an obligation still owns it.
        assert_eq!(id(owed_by("m", "Poll").owner([&trigger])), Some(trigger.id.to_string()));
    }
}
