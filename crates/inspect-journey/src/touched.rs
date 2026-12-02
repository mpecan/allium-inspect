//! What a step touched in the specification, as the graph's own ids.
//!
//! The walk always knew which trigger an act set off, which rules woke and
//! what each did, and what they made — and kept only its sentences about them.
//! A sentence can be read; it cannot be drawn. Kept as ids, a step becomes a
//! route through the spec graph the browser already draws.
//!
//! Only ids the graph has are kept: an id the canvas cannot find would be a
//! step pointing at nothing.
//!
//! What is kept agrees with what the step *says*, which is not the same as
//! everything the engine was asked. An act the walk tries and then puts back
//! (a surface that does not face the actor) fired nothing and made nothing,
//! whatever the trial ran; a state rule that was not due when the clock moved
//! was not refused, only not due; and a rule the walk reports undecided is
//! named undecided even where it was decided on a copy of the world.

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
    /// A rule that ran, and part of what it ensures could not be applied.
    FiredInPart,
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
///
/// `due` is the rules a settling round fired this event for. The event wakes
/// every state rule on its entity, and one whose `when` is false comes back
/// refused; it was not due, and saying the spec refused it would be a claim
/// the walk never makes. With `due`, only those rules, or one that fired, are
/// kept.
pub(crate) fn record(
    into: &mut Vec<Touch>,
    spec: &SpecGraph,
    (event, due): (&Event, Option<&[String]>),
    turn: &StepOutcome,
) {
    let modules = std::iter::once(event.module.as_str())
        .chain(turn.rules.iter().map(|rule| rule.module.as_str()));
    let trigger = modules
        .map(|module| NodeId::new(module, NodeKind::Trigger, &event.trigger))
        .find(|id| has(spec, id));
    if let Some(id) = trigger {
        add(into, id.as_str(), Touched::SetOff);
    }
    for rule in &turn.rules {
        let fired = rule.disposition == Disposition::Fired;
        if !fired && due.is_some_and(|due| !due.contains(&rule.rule)) {
            continue;
        }
        let how = match rule.disposition {
            Disposition::Fired if crate::outcome::unapplied(rule).is_some() => Touched::FiredInPart,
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

/// Name `node` as touched `how`, if the graph has it: a rule the walk decided
/// about on a copy of the world, which no turn of its own recorded.
pub(crate) fn note(into: &mut Vec<Touch>, spec: &SpecGraph, node: &str, how: Touched) {
    if spec.nodes.iter().any(|it| it.id.as_str() == node) {
        add(into, node, how);
    }
}

/// An act tried and put back: what it set off stays, every rule it woke is
/// `how` instead of what the trial made of it, and nothing it made was made.
pub(crate) fn undo(into: &mut Vec<Touch>, from: usize, how: Touched) {
    let tried = into.split_off(from.min(into.len()));
    for touch in tried {
        match touch.how {
            Touched::SetOff => add(into, &touch.node, Touched::SetOff),
            Touched::Created => {}
            _ => add(into, &touch.node, how),
        }
    }
}

fn has(spec: &SpecGraph, id: &NodeId) -> bool {
    spec.nodes.iter().any(|node| &node.id == id)
}

/// Name `node`, already known to be one of the graph's ids, as touched `how`.
pub(crate) fn add_id(into: &mut Vec<Touch>, node: &str, how: Touched) {
    add(into, node, how);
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
        record(&mut touched, &spec, (&event, None), &turn);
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
        record(&mut touched, &spec, (&event, None), &turn);
        assert_eq!(touched.last().map(|t| t.node.as_str()), Some("lending::entity::Copy"));
    }

    fn t(node: &str, how: Touched) -> Touch {
        Touch { node: node.to_owned(), how }
    }

    #[test]
    fn a_rule_the_graph_does_not_have_is_not_named() {
        // An id the canvas cannot find would be a step pointing at nothing.
        let (spec, event, mut turn) = made_in_catalogue();
        turn.rules[0].rule = "lending::rule::Nowhere".to_owned();
        let mut touched = Vec::new();
        record(&mut touched, &spec, (&event, None), &turn);
        assert!(touched.iter().all(|touch| touch.node != "lending::rule::Nowhere"), "{touched:?}");
    }

    #[test]
    fn made_somewhere_that_does_not_declare_it_is_the_declaring_construct_by_id() {
        // Only an entity, value or variant of that name, never another kind or
        // another name, however its id sorts.
        let mut spec = SpecGraph::new("test");
        for (module, kind, name) in [
            ("aaa", NodeKind::Entity, "Other"),
            ("aab", NodeKind::Rule, "Copy"),
            ("catalogue", NodeKind::Entity, "Copy"),
            ("zoo", NodeKind::Value, "Copy"),
        ] {
            spec.nodes.push(Node::new(module, kind, name));
        }
        assert_eq!(
            made(&spec, "nowhere", "Copy"),
            Some(NodeId::new("catalogue", NodeKind::Entity, "Copy"))
        );
        assert_eq!(made(&spec, "nowhere", "Missing"), None);
    }

    #[test]
    fn a_note_about_an_id_the_graph_does_not_have_says_nothing() {
        let (spec, ..) = made_in_catalogue();
        let mut touched = Vec::new();
        note(&mut touched, &spec, "lending::rule::Nowhere", Touched::Undecided);
        assert!(touched.is_empty());
        note(&mut touched, &spec, "lending::rule::Shelve", Touched::Undecided);
        assert_eq!(touched, [t("lending::rule::Shelve", Touched::Undecided)]);
    }

    #[test]
    fn undoing_a_trial_keeps_what_it_set_off_restates_its_rules_and_unmakes_what_it_made() {
        let mut touched = vec![t("m::rule::Before", Touched::Fired)];
        touched.extend([
            t("m::trigger::Act", Touched::SetOff),
            t("m::rule::Run", Touched::Fired),
            t("m::rule::Other", Touched::FiredInPart),
            t("m::entity::Thing", Touched::Created),
        ]);
        undo(&mut touched, 1, Touched::Refused);
        assert_eq!(
            touched,
            [
                t("m::rule::Before", Touched::Fired),
                t("m::trigger::Act", Touched::SetOff),
                t("m::rule::Run", Touched::Refused),
                t("m::rule::Other", Touched::Refused),
            ]
        );
    }

    #[test]
    fn one_construct_touched_two_ways_is_listed_under_each_and_once_per_way() {
        let mut touched = Vec::new();
        add(&mut touched, "m::rule::R", Touched::Fired);
        add(&mut touched, "m::rule::R", Touched::Fired);
        add(&mut touched, "m::rule::R", Touched::Refused);
        add(&mut touched, "m::rule::S", Touched::Fired);
        assert_eq!(
            touched,
            [
                t("m::rule::R", Touched::Fired),
                t("m::rule::R", Touched::Refused),
                t("m::rule::S", Touched::Fired),
            ]
        );
    }
}
