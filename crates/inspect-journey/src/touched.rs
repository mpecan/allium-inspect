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
            let Effect::Created { id, entity } = effect else { continue };
            // Where the simulator put it, which already answered any alias the
            // rule wrote (`cat/Copy`): the effect carries only the bare name.
            // Made and gone in one turn, it is placed the way the walk places
            // it everywhere else.
            let home = turn.world.instance(id).map_or_else(
                || crate::world::home_of(spec, &rule.module, entity),
                |instance| instance.module.clone(),
            );
            if let Some(id) = made(spec, &home, entity) {
                add(into, id.as_str(), Touched::Created);
            }
        }
    }
}

/// The construct an instance of `entity` is one of: in `module`, where it was
/// made, and otherwise — a module that declares no such name, which the
/// simulator does only when it guessed — the first by id that has the name.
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

#[cfg(test)]
mod tests {
    use inspect_model::Node;
    use inspect_sim::{RuleOutcome, World};

    use super::*;

    /// Two modules that both declare `Copy`, and a rule in a third that made
    /// one — the instance the simulator created lives in `catalogue`.
    fn made_in_catalogue() -> (SpecGraph, Event, StepOutcome) {
        let mut spec = SpecGraph::new("test");
        for (module, kind, name) in [
            ("archive", NodeKind::Entity, "Copy"),
            ("catalogue", NodeKind::Entity, "Copy"),
            ("lending", NodeKind::Rule, "Shelve"),
        ] {
            spec.nodes.push(Node::new(module, kind, name));
        }
        let mut world = World::new();
        let id = world.create("Copy", "catalogue");
        let event = Event::new("Shelved", "lending");
        let rule = RuleOutcome {
            rule: "lending::rule::Shelve".to_owned(),
            name: "Shelve".to_owned(),
            module: "lending".to_owned(),
            disposition: Disposition::Fired,
            requires: Vec::new(),
            effects: vec![Effect::Created { id, entity: "Copy".to_owned() }],
            unresolved: Vec::new(),
            unapplied: Vec::new(),
            assumed: Vec::new(),
        };
        let turn = StepOutcome {
            world,
            event: event.clone(),
            rules: vec![rule],
            invariants: Vec::new(),
            newly_enabled: Vec::new(),
            emitted: Vec::new(),
        };
        (spec, event, turn)
    }

    #[test]
    fn what_was_made_is_the_construct_the_simulator_made_it_in() {
        // `cat/Copy.created(…)`: the effect carries the bare name, and the
        // alias was resolved when the instance was made. Re-resolving the name
        // picked `archive` — the smallest id — and drew a construct the walk
        // never touched.
        let (spec, event, turn) = made_in_catalogue();
        let mut touched = Vec::new();
        record(&mut touched, &spec, &event, &turn);
        assert_eq!(
            touched,
            [
                Touch { node: "lending::rule::Shelve".to_owned(), how: Touched::Fired },
                Touch { node: "catalogue::entity::Copy".to_owned(), how: Touched::Created },
            ]
        );
    }

    #[test]
    fn something_made_and_gone_in_one_turn_is_placed_the_way_the_walk_places_it() {
        // Not in the world the turn left, so its module is the walk's own
        // answer (`home_of`): the rule's module when it declares the name.
        let (mut spec, event, mut turn) = made_in_catalogue();
        spec.nodes.push(Node::new("lending", NodeKind::Entity, "Copy"));
        turn.world = World::new();
        let mut touched = Vec::new();
        record(&mut touched, &spec, &event, &turn);
        assert_eq!(touched.last().map(|t| t.node.as_str()), Some("lending::entity::Copy"));
    }
}
