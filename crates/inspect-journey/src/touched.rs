//! What a step touched in the specification, as the graph's own ids.
//!
//! The walk always knew which trigger an act set off, which rules woke and
//! what each did, and what they made — and kept only its sentences about them.
//! A sentence can be read; it cannot be drawn. Kept as ids, a step becomes a
//! route through the spec graph the browser already draws.
//!
//! Only ids the graph has are kept. A trigger nobody declares (an act at a
//! name the spec does not have is refused before it runs), or a state rule's
//! "trigger", which is its entity, has no box to point at, and an id the canvas
//! cannot find would be a step pointing at nothing.

use inspect_model::{NodeId, NodeKind, SpecGraph};
use inspect_sim::{Disposition, Effect, Event, StepOutcome};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How a step touched a construct.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub enum Touched {
    /// A trigger somebody fired, or a rule emitted.
    SetOff,
    /// A rule that ran.
    Fired,
    /// A rule the spec would not run: a precondition was false.
    Refused,
    /// A rule this simulator could not decide about.
    Undecided,
    /// A rule this simulator does not run at all.
    NotSimulated,
    /// An entity, value or variant an instance of was made.
    Created,
}

/// One construct a step touched, and how.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct Touch {
    /// The construct's id in the graph: `lending::rule::BorrowCopy`.
    pub node: String,
    pub how: Touched,
}

/// Add what one turn of the engine touched to `into`, in the order it was
/// touched, each construct once per way.
pub(crate) fn record(into: &mut Vec<Touch>, spec: &SpecGraph, event: &Event, turn: &StepOutcome) {
    let modules = std::iter::once(event.module.as_str())
        .chain(turn.rules.iter().map(|rule| rule.module.as_str()));
    let trigger = modules
        .map(|module| NodeId::new(module, NodeKind::Trigger, &event.trigger))
        .find(|id| has(spec, id));
    if let Some(id) = trigger {
        add(into, id.as_str(), Touched::SetOff);
    }
    for rule in &turn.rules {
        let how = match rule.disposition {
            Disposition::Fired => Touched::Fired,
            Disposition::Refused => Touched::Refused,
            Disposition::Undecided => Touched::Undecided,
            Disposition::Unsimulatable => Touched::NotSimulated,
        };
        if spec.nodes.iter().any(|node| node.id.as_str() == rule.rule) {
            add(into, &rule.rule, how);
        }
        for effect in &rule.effects {
            if let Effect::Created { entity, .. } = effect
                && let Some(id) = made(spec, &rule.module, entity)
            {
                add(into, id.as_str(), Touched::Created);
            }
        }
    }
}

/// The construct an instance of `entity` is one of: in the rule's own module
/// first, as it is written there, and otherwise the first by id that has the
/// name — `Loan.created(…)` in a module that uses `lending` makes a
/// `lending::entity::Loan`.
fn made(spec: &SpecGraph, module: &str, entity: &str) -> Option<NodeId> {
    const KINDS: [NodeKind; 3] = [NodeKind::Entity, NodeKind::Value, NodeKind::Variant];
    let name = entity.rsplit('/').next().unwrap_or(entity);
    KINDS.iter().map(|kind| NodeId::new(module, *kind, name)).find(|id| has(spec, id)).or_else(
        || {
            spec.nodes
                .iter()
                .filter(|node| KINDS.contains(&node.kind) && node.name == name)
                .map(|node| node.id.clone())
                .min()
        },
    )
}

fn has(spec: &SpecGraph, id: &NodeId) -> bool {
    spec.nodes.iter().any(|node| &node.id == id)
}

fn add(into: &mut Vec<Touch>, node: &str, how: Touched) {
    if !into.iter().any(|touch| touch.node == node && touch.how == how) {
        into.push(Touch { node: node.to_owned(), how });
    }
}
