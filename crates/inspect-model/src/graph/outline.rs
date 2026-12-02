//! What the browser is sent up front, and what it asks for on selection.
//!
//! The [`SpecGraph`] is everything, and the browser does not need everything
//! before it can draw. A canvas row needs a rule's `requires` *count*, not the
//! clause text; a lifecycle view needs an entity's transitions, not its field
//! notes. So the graph is split in two for the wire:
//!
//! - an [`Outline`]: identity, a [`NodeSummary`] per node, every edge,
//!   diagnostic and finding — what the canvas, the search, the rail and the
//!   reports read before anything is selected;
//! - a [`ModuleDetail`] per module: every node's full [`NodeDetail`], its
//!   [`Prose`] and the [`Obligation`]s it owes, asked for when something in that
//!   module is selected.
//!
//! **Nothing is dropped by the split.** The two halves together rebuild the
//! graph's nodes exactly — identity from the outline, detail and prose from
//! the module answer — and `tests` asserts it over the fixture set and a
//! hand-built graph with an unresolved reference in it. The rebuild never
//! reads a summary, so what a summary *carries* is pinned separately: by the
//! hand-written `summary_from_detail` here, and over the fixture set by a test
//! reading each summary against its detail's JSON. Every obligation is in its
//! module's answer exactly once, attached to the one construct that owns it
//! ([`Obligation::owner`]) or listed as `unattached` when none does. A reader shown
//! "loading" is being told the rest is coming; a reader shown a summary where
//! the detail should be would be shown less than the spec says, silently.
//!
//! Both halves carry the [`digest`](super::digest()) of the inspection they were
//! cut from, so an answer from one version of the spec can never be shown
//! beside an outline from another.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    ConfigDetail, Edge, EnumDetail, Module, Node, NodeDetail, NodeId, NodeKind, Obligation, Prose,
    SpecGraph, TransitionGraph, TriggerSource,
};
use crate::{
    diagnostic::{Diagnostic, Finding},
    span::Span,
};

/// What the browser needs before anything is selected.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct Outline {
    /// The fingerprint of the inspection this was cut from.
    pub digest: String,
    /// The CLI version the documents were produced by.
    pub allium_version: String,
    pub modules: Vec<Module>,
    pub nodes: Vec<OutlineNode>,
    pub edges: Vec<Edge>,
    pub diagnostics: Vec<Diagnostic>,
    pub findings: Vec<Finding>,
}

impl Outline {
    /// The outline of `graph`, stamped with `digest`.
    #[must_use]
    pub fn of(graph: &SpecGraph, digest: &str) -> Self {
        Self {
            digest: digest.to_owned(),
            allium_version: graph.allium_version.clone(),
            modules: graph.modules.clone(),
            nodes: graph.nodes.iter().map(OutlineNode::from).collect(),
            edges: graph.edges.clone(),
            diagnostics: graph.diagnostics.clone(),
            findings: graph.findings.clone(),
        }
    }
}

/// One construct, as the canvas draws it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct OutlineNode {
    pub id: NodeId,
    pub kind: NodeKind,
    pub name: String,
    pub module: String,
    pub qualified: String,
    /// Where it is declared: the source strip needs it before detail arrives.
    pub span: Option<Span>,
    /// What the canvas shows inside the box.
    pub summary: NodeSummary,
}

impl From<&Node> for OutlineNode {
    fn from(node: &Node) -> Self {
        Self {
            id: node.id.clone(),
            kind: node.kind,
            name: node.name.clone(),
            module: node.module.clone(),
            qualified: node.qualified.clone(),
            span: node.span,
            summary: NodeSummary::from(&node.detail),
        }
    }
}

/// The part of a [`NodeDetail`] something reads before a selection.
///
/// Lists are whole, not cut to the canvas's five rows: truncating saved
/// nothing measurable, and the canvas's limit is the UI's business.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "lowercase")]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub enum NodeSummary {
    Entity(EntitySummary),
    Enum(EnumDetail),
    Config(ConfigDetail),
    Trigger(TriggerSummary),
    Rule(RuleSummary),
    Invariant(InvariantSummary),
    Surface(SurfaceSummary),
    Actor(ActorSummary),
    /// Nothing beyond the node's identity.
    None,
}

/// An entity's fields as rows, and its lifecycle for the lifecycle view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct EntitySummary {
    pub fields: Vec<FieldSummary>,
    pub transitions: Vec<TransitionGraph>,
}

/// One field, as a canvas row shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct FieldSummary {
    pub name: String,
    pub type_expr: String,
    pub enum_values: Vec<String>,
    pub derived: bool,
}

/// How a trigger happens, and over what.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct TriggerSummary {
    pub source: TriggerSource,
    pub entity: Option<String>,
    pub parameters: Vec<String>,
}

/// What makes a rule fire, how guarded it is, and what it produces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct RuleSummary {
    pub trigger: String,
    pub source: TriggerSource,
    /// How many `requires` clauses it has. The text is in the detail.
    pub requires: u32,
    pub creates: Vec<String>,
    pub emits: Vec<String>,
}

/// What an invariant constrains.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct InvariantSummary {
    pub entities: Vec<String>,
}

/// Who a surface faces, and how many operations it offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct SurfaceSummary {
    pub actor: Option<String>,
    pub provides: u32,
}

/// The entity an actor is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct ActorSummary {
    pub entity: Option<String>,
}

/// A count as the wire carries it. No list in a spec reaches four billion.
fn count(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX)
}

impl From<&NodeDetail> for NodeSummary {
    fn from(detail: &NodeDetail) -> Self {
        match detail {
            NodeDetail::Entity(entity) => NodeSummary::Entity(EntitySummary {
                fields: entity
                    .fields
                    .iter()
                    .map(|field| FieldSummary {
                        name: field.name.clone(),
                        type_expr: field.type_expr.clone(),
                        enum_values: field.enum_values.clone(),
                        derived: field.derived,
                    })
                    .collect(),
                transitions: entity.transitions.clone(),
            }),
            NodeDetail::Enum(values) => NodeSummary::Enum(values.clone()),
            NodeDetail::Config(config) => NodeSummary::Config(config.clone()),
            NodeDetail::Trigger(trigger) => NodeSummary::Trigger(TriggerSummary {
                source: trigger.source,
                entity: trigger.entity.clone(),
                parameters: trigger.parameters.clone(),
            }),
            NodeDetail::Rule(rule) => NodeSummary::Rule(RuleSummary {
                trigger: rule.trigger.clone(),
                source: rule.source,
                requires: count(rule.clauses_of("requires").count()),
                creates: rule.creates.clone(),
                emits: rule.emits.clone(),
            }),
            NodeDetail::Invariant(invariant) => {
                NodeSummary::Invariant(InvariantSummary { entities: invariant.entities.clone() })
            }
            NodeDetail::Surface(surface) => NodeSummary::Surface(SurfaceSummary {
                actor: surface.actor.clone(),
                provides: count(surface.provides.len()),
            }),
            NodeDetail::Actor(actor) => {
                NodeSummary::Actor(ActorSummary { entity: actor.entity.clone() })
            }
            NodeDetail::None => NodeSummary::None,
        }
    }
}

/// Everything about one module's constructs that only a selection shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct ModuleDetail {
    /// The fingerprint of the inspection this was cut from.
    pub digest: String,
    pub module: String,
    /// One entry per node of the module, in node order — every node, including
    /// ones with nothing to add, so an absent entry can only mean a bug.
    pub constructs: Vec<ConstructDetail>,
    /// The module's obligations that are about none of its constructs, in
    /// `(id, span)` order. Carried rather than dropped, so a join that finds no
    /// home for an obligation says so instead of losing it.
    pub unattached: Vec<Obligation>,
}

impl ModuleDetail {
    /// The detail of `module`'s constructs, or `None` when the graph has no
    /// such module.
    #[must_use]
    pub fn of(graph: &SpecGraph, module: &str, digest: &str) -> Option<Self> {
        if !graph.modules.iter().any(|declared| declared.name == module)
            && !graph.nodes.iter().any(|node| node.module == module)
        {
            return None;
        }
        let nodes: Vec<&Node> = graph.nodes.iter().filter(|node| node.module == module).collect();
        let owed: Vec<&Obligation> =
            graph.obligations.iter().filter(|obligation| obligation.module == module).collect();
        // One owner each, so the constructs' lists and `unattached` together
        // hold every obligation of the module exactly once.
        let owners: Vec<(&Obligation, Option<&Node>)> = owed
            .iter()
            .map(|obligation| (*obligation, obligation.owner(nodes.iter().copied())))
            .collect();
        let about = |node: &Node| -> Vec<Obligation> {
            in_order(
                owners
                    .iter()
                    .filter(|(_, owner)| owner.is_some_and(|owner| owner.id == node.id))
                    .map(|(obligation, _)| *obligation),
            )
        };
        Some(Self {
            digest: digest.to_owned(),
            module: module.to_owned(),
            constructs: nodes
                .iter()
                .map(|node| ConstructDetail {
                    id: node.id.clone(),
                    detail: node.detail.clone(),
                    prose: node.prose.clone(),
                    obligations: about(node),
                })
                .collect(),
            unattached: in_order(
                owners
                    .iter()
                    .filter(|(_, owner)| owner.is_none())
                    .map(|(obligation, _)| *obligation),
            ),
        })
    }
}

/// Obligations in `(id, span)` order, the order a reader scans them in.
fn in_order<'a>(obligations: impl Iterator<Item = &'a Obligation>) -> Vec<Obligation> {
    let mut list: Vec<Obligation> = obligations.cloned().collect();
    list.sort_by(|a, b| (&a.id, a.span).cmp(&(&b.id, b.span)));
    list
}

/// One construct's full payload, the prose around it and the tests it owes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct ConstructDetail {
    pub id: NodeId,
    pub detail: NodeDetail,
    pub prose: Prose,
    /// Every obligation of the module that is about this construct, in
    /// `(id, span)` order.
    pub obligations: Vec<Obligation>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::{
        ActorDetail, EntityDetail, EntityField, EntityKind, InvariantDetail, RuleClause,
        RuleDetail, SurfaceDetail, SurfaceOperation, TransitionEdge, TriggerDetail,
    };

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    fn clause(keyword: &str, text: &str) -> RuleClause {
        RuleClause { keyword: keyword.to_owned(), text: text.to_owned(), span: None }
    }

    fn rule() -> RuleDetail {
        RuleDetail {
            trigger: "MemberBorrows".to_owned(),
            source: TriggerSource::External,
            clauses: vec![
                clause("when", "MemberBorrows(member, copy)"),
                clause("requires", "copy.status = available"),
                clause("ensures", "Loan.created(copy: copy)"),
                clause("requires", "member.loans.count < config.limit"),
            ],
            creates: strings(&["Loan"]),
            emits: strings(&["CopyBorrowed"]),
        }
    }

    /// A graph with one node of every kind across two modules, and an
    /// unresolved reference whose detail is `None` — which the fixtures never
    /// produce, and which a filter on "has detail" would silently drop.
    pub(crate) fn every_kind() -> SpecGraph {
        let mut graph = SpecGraph::new("v");
        let mut status = EntityField::new("status", "available | on_loan");
        status.enum_values = strings(&["available", "on_loan"]);
        status.note = strings(&["Where the copy is — never “lost”."]);
        status.when = Some("on_loan".to_owned());
        let mut count = EntityField::new("loans", "Set<Loan>");
        count.derived = true;
        count.relationship = true;
        let lifecycle = TransitionGraph {
            field: "status".to_owned(),
            states: strings(&["available", "on_loan"]),
            edges: vec![TransitionEdge { from: "available".to_owned(), to: "on_loan".to_owned() }],
            terminal: Vec::new(),
        };
        let nodes = [
            Node::new("lending", NodeKind::Entity, "Copy").with(NodeDetail::Entity(EntityDetail {
                kind: EntityKind::Internal,
                fields: vec![status, count],
                transitions: vec![lifecycle],
                parent: Some("Item".to_owned()),
            })),
            Node::new("lending", NodeKind::Rule, "BorrowCopy").with(NodeDetail::Rule(rule())),
            Node::new("lending", NodeKind::Trigger, "MemberBorrows").with(NodeDetail::Trigger(
                TriggerDetail {
                    source: TriggerSource::External,
                    parameters: strings(&["member", "copy", "note"]),
                    optional: strings(&["note"]),
                    condition: None,
                    entity: None,
                },
            )),
            Node::new("lending", NodeKind::Surface, "Shelf").with(NodeDetail::Surface(
                SurfaceDetail {
                    actor: Some("Reader".to_owned()),
                    actor_binding: Some("reader".to_owned()),
                    context: Some("Member".to_owned()),
                    exposes: strings(&["loans"]),
                    provides: vec![
                        SurfaceOperation {
                            trigger: "MemberBorrows".to_owned(),
                            parameters: strings(&["copy"]),
                            when: None,
                        },
                        SurfaceOperation {
                            trigger: "MemberReturns".to_owned(),
                            parameters: Vec::new(),
                            when: Some("reader.loans.count > 0".to_owned()),
                        },
                    ],
                    guarantees: strings(&["Nothing is lent twice"]),
                },
            )),
            Node::new("lending", NodeKind::Actor, "Reader").with(NodeDetail::Actor(ActorDetail {
                entity: Some("Member".to_owned()),
                condition: Some("member.active".to_owned()),
                within: None,
            })),
            Node::new("lending", NodeKind::Invariant, "Bounded").with(NodeDetail::Invariant(
                InvariantDetail {
                    expression: Some("loans.count <= 5".to_owned()),
                    entities: strings(&["Member"]),
                },
            )),
            Node::new("catalogue", NodeKind::Enum, "Medium")
                .with(NodeDetail::Enum(EnumDetail { values: strings(&["print", "audio"]) })),
            Node::new("catalogue", NodeKind::Config, "config").with(NodeDetail::Config(
                ConfigDetail {
                    parameters: vec![crate::graph::ConfigParameter {
                        name: "limit".to_owned(),
                        type_expr: "Integer".to_owned(),
                        default_expr: Some("5".to_owned()),
                    }],
                },
            )),
            Node::new("catalogue", NodeKind::External, "Ghost"),
        ];
        for (index, mut node) in nodes.into_iter().enumerate() {
            node.prose = Prose {
                note: vec![format!("note {index} — with an em-dash")],
                guidance: if index % 2 == 0 { vec![format!("guidance {index}")] } else { vec![] },
            };
            graph.nodes.push(node);
        }
        for name in ["catalogue", "lending"] {
            graph.modules.push(Module {
                name: name.to_owned(),
                path: format!("specs/{name}.allium"),
                imports: Vec::new(),
                language_version: Some(3),
            });
        }
        graph.normalise();
        graph
    }

    /// Rebuild the graph's nodes from an outline and its module details.
    fn rebuilt(graph: &SpecGraph) -> Vec<Node> {
        let outline = Outline::of(graph, "d");
        let details: Vec<ModuleDetail> = graph
            .modules
            .iter()
            .filter_map(|module| ModuleDetail::of(graph, &module.name, "d"))
            .collect();
        outline
            .nodes
            .iter()
            .map(|summary| {
                let construct = details
                    .iter()
                    .flat_map(|detail| detail.constructs.iter())
                    .find(|construct| construct.id == summary.id)
                    .unwrap_or_else(|| panic!("no detail for {}", summary.id));
                Node {
                    id: summary.id.clone(),
                    kind: summary.kind,
                    name: summary.name.clone(),
                    module: summary.module.clone(),
                    qualified: summary.qualified.clone(),
                    span: summary.span,
                    detail: construct.detail.clone(),
                    prose: construct.prose.clone(),
                }
            })
            .collect()
    }

    #[test]
    fn the_outline_and_module_details_together_hold_every_node() {
        let graph = every_kind();
        assert_eq!(rebuilt(&graph), graph.nodes);
    }

    #[test]
    fn every_node_of_a_module_has_exactly_one_detail_entry() {
        let graph = every_kind();
        for module in &graph.modules {
            let detail = ModuleDetail::of(&graph, &module.name, "d").expect("a known module");
            let ids: Vec<&NodeId> = detail.constructs.iter().map(|c| &c.id).collect();
            let expected: Vec<&NodeId> = graph
                .nodes
                .iter()
                .filter(|node| node.module == module.name)
                .map(|node| &node.id)
                .collect();
            assert_eq!(ids, expected, "{}", module.name);
        }
        let ghost = ModuleDetail::of(&graph, "catalogue", "d").expect("catalogue");
        assert!(
            ghost.constructs.iter().any(|c| c.detail == NodeDetail::None),
            "the unresolved reference is carried, not filtered out"
        );
    }

    #[test]
    fn the_outline_carries_everything_but_the_detail() {
        let mut graph = every_kind();
        graph.edges.push(Edge {
            from: NodeId::new("lending", NodeKind::Rule, "BorrowCopy"),
            to: NodeId::new("lending", NodeKind::Entity, "Copy"),
            kind: crate::graph::EdgeKind::Creates,
            label: String::new(),
            span: None,
        });
        graph.obligations.push(owed("lending", "rule-success.BorrowCopy", "BorrowCopy", None));
        let outline = Outline::of(&graph, "abc");
        assert_eq!(outline.digest, "abc");
        assert_eq!(outline.allium_version, graph.allium_version);
        assert_eq!(outline.modules, graph.modules);
        assert_eq!(outline.edges, graph.edges);
        assert_eq!(outline.diagnostics, graph.diagnostics);
        assert_eq!(outline.findings, graph.findings);
        assert_eq!(outline.nodes.len(), graph.nodes.len());
        let json = serde_json::to_string(&outline).expect("serialises");
        assert!(!json.contains("rule-success"), "obligations travel with the detail: {json}");
    }

    fn owed(module: &str, id: &str, construct: &str, span: Option<Span>) -> Obligation {
        Obligation {
            id: id.to_owned(),
            category: "rule_success".to_owned(),
            description: String::new(),
            construct: construct.to_owned(),
            module: module.to_owned(),
            span,
            expression: None,
            detail: Vec::new(),
        }
    }

    fn construct<'a>(detail: &'a ModuleDetail, name: &str) -> &'a ConstructDetail {
        detail
            .constructs
            .iter()
            .find(|construct| construct.id.to_string().ends_with(&format!("::{name}")))
            .unwrap_or_else(|| panic!("no construct {name}"))
    }

    fn ids(obligations: &[Obligation]) -> Vec<(&str, Option<Span>)> {
        obligations.iter().map(|obligation| (obligation.id.as_str(), obligation.span)).collect()
    }

    #[test]
    fn a_constructs_obligations_travel_with_its_detail_in_id_and_span_order() {
        let mut graph = every_kind();
        let later = Some(Span::new(20, 30));
        let earlier = Some(Span::new(5, 10));
        for obligation in [
            owed("lending", "rule-success.BorrowCopy", "BorrowCopy", None),
            owed("lending", "rule-failure.BorrowCopy.1", "BorrowCopy", later),
            owed("lending", "rule-failure.BorrowCopy.1", "BorrowCopy", earlier),
            owed("lending", "transition-edge.Copy.a.b", "Copy.status", None),
            owed("catalogue", "rule-success.BorrowCopy", "BorrowCopy", None),
        ] {
            graph.obligations.push(obligation);
        }
        graph.normalise();
        let lending = ModuleDetail::of(&graph, "lending", "d").expect("lending");
        assert_eq!(
            ids(&construct(&lending, "BorrowCopy").obligations),
            [
                ("rule-failure.BorrowCopy.1", earlier),
                ("rule-failure.BorrowCopy.1", later),
                ("rule-success.BorrowCopy", None),
            ],
            "its own module's only, both of a repeated id, in (id, span) order"
        );
        assert_eq!(
            ids(&construct(&lending, "Copy").obligations),
            [("transition-edge.Copy.a.b", None)],
            "a field lifecycle belongs to its entity"
        );
        assert!(construct(&lending, "Shelf").obligations.is_empty());
        assert!(lending.unattached.is_empty());
    }

    #[test]
    fn an_obligation_naming_no_construct_is_carried_as_unattached() {
        let mut graph = every_kind();
        graph.obligations.push(owed("lending", "rule-success.Gone", "Gone", None));
        graph.obligations.push(owed("lending", "rule-success.", "", None));
        graph.obligations.push(owed("lending", "rule-success.BorrowCopy", "BorrowCopy", None));
        graph.normalise();
        let lending = ModuleDetail::of(&graph, "lending", "d").expect("lending");
        assert_eq!(
            ids(&lending.unattached),
            [("rule-success.", None), ("rule-success.Gone", None)]
        );
        let catalogue = ModuleDetail::of(&graph, "catalogue", "d").expect("catalogue");
        assert!(catalogue.unattached.is_empty(), "another module's are not this one's");
    }

    #[test]
    fn a_module_with_no_constructs_carries_its_obligations_as_unattached() {
        let mut graph = every_kind();
        graph.modules.push(Module {
            name: "empty".to_owned(),
            path: "specs/empty.allium".to_owned(),
            imports: Vec::new(),
            language_version: None,
        });
        graph.obligations.push(owed("empty", "rule-success.X", "X", None));
        let detail = ModuleDetail::of(&graph, "empty", "d").expect("a declared module");
        assert_eq!(ids(&detail.unattached), [("rule-success.X", None)]);
    }

    #[test]
    fn a_module_detail_is_stamped_and_named() {
        let graph = every_kind();
        let detail = ModuleDetail::of(&graph, "lending", "abc").expect("lending");
        assert_eq!(detail.digest, "abc");
        assert_eq!(detail.module, "lending");
    }

    #[test]
    fn an_unknown_module_has_no_detail() {
        assert_eq!(ModuleDetail::of(&every_kind(), "nonesuch", "d"), None);
    }

    #[test]
    fn a_module_with_no_constructs_has_an_empty_detail() {
        let mut graph = every_kind();
        graph.modules.push(Module {
            name: "empty".to_owned(),
            path: "specs/empty.allium".to_owned(),
            imports: Vec::new(),
            language_version: None,
        });
        let detail = ModuleDetail::of(&graph, "empty", "d").expect("a declared module");
        assert!(detail.constructs.is_empty());
    }

    #[test]
    fn a_rule_summary_counts_requires_and_carries_no_clause_text() {
        let summary = NodeSummary::from(&NodeDetail::Rule(rule()));
        assert_eq!(
            summary,
            NodeSummary::Rule(RuleSummary {
                trigger: "MemberBorrows".to_owned(),
                source: TriggerSource::External,
                requires: 2,
                creates: strings(&["Loan"]),
                emits: strings(&["CopyBorrowed"]),
            })
        );
        let json = serde_json::to_string(&summary).expect("serialises");
        assert!(!json.contains("copy.status"), "no clause text in the outline: {json}");
    }

    #[test]
    fn summary_from_detail() {
        let graph = every_kind();
        let summary = |kind, name| {
            let node = graph
                .nodes
                .iter()
                .find(|node| node.kind == kind && node.name == name)
                .unwrap_or_else(|| panic!("{name}"));
            NodeSummary::from(&node.detail)
        };
        assert_eq!(
            summary(NodeKind::Entity, "Copy"),
            NodeSummary::Entity(EntitySummary {
                fields: vec![
                    FieldSummary {
                        name: "status".to_owned(),
                        type_expr: "available | on_loan".to_owned(),
                        enum_values: strings(&["available", "on_loan"]),
                        derived: false,
                    },
                    FieldSummary {
                        name: "loans".to_owned(),
                        type_expr: "Set<Loan>".to_owned(),
                        enum_values: Vec::new(),
                        derived: true,
                    },
                ],
                transitions: vec![TransitionGraph {
                    field: "status".to_owned(),
                    states: strings(&["available", "on_loan"]),
                    edges: vec![TransitionEdge {
                        from: "available".to_owned(),
                        to: "on_loan".to_owned(),
                    }],
                    terminal: Vec::new(),
                }],
            })
        );
        assert_eq!(
            summary(NodeKind::Trigger, "MemberBorrows"),
            NodeSummary::Trigger(TriggerSummary {
                source: TriggerSource::External,
                entity: None,
                parameters: strings(&["member", "copy", "note"]),
            })
        );
        assert_eq!(
            summary(NodeKind::Surface, "Shelf"),
            NodeSummary::Surface(SurfaceSummary { actor: Some("Reader".to_owned()), provides: 2 })
        );
        assert_eq!(
            summary(NodeKind::Actor, "Reader"),
            NodeSummary::Actor(ActorSummary { entity: Some("Member".to_owned()) })
        );
        assert_eq!(
            summary(NodeKind::Invariant, "Bounded"),
            NodeSummary::Invariant(InvariantSummary { entities: strings(&["Member"]) })
        );
        assert_eq!(
            summary(NodeKind::Enum, "Medium"),
            NodeSummary::Enum(EnumDetail { values: strings(&["print", "audio"]) })
        );
        assert_eq!(
            summary(NodeKind::Config, "config"),
            NodeSummary::Config(ConfigDetail {
                parameters: vec![crate::graph::ConfigParameter {
                    name: "limit".to_owned(),
                    type_expr: "Integer".to_owned(),
                    default_expr: Some("5".to_owned()),
                }],
            })
        );
        assert_eq!(summary(NodeKind::External, "Ghost"), NodeSummary::None);
    }

    #[test]
    fn every_outline_summary_is_the_summary_of_its_nodes_detail() {
        let graph = every_kind();
        let outline = Outline::of(&graph, "d");
        for (summary, node) in outline.nodes.iter().zip(&graph.nodes) {
            assert_eq!(summary, &OutlineNode::from(node));
            assert_eq!(summary.summary, NodeSummary::from(&node.detail), "{}", node.id);
        }
    }

    #[test]
    fn an_outline_node_keeps_the_identity_and_the_span() {
        let mut node = Node::new("lending", NodeKind::Entity, "Copy");
        node.span = Some(Span::new(3, 9));
        let outline = OutlineNode::from(&node);
        assert_eq!(outline.id, node.id);
        assert_eq!(outline.kind, node.kind);
        assert_eq!(outline.name, "Copy");
        assert_eq!(outline.module, "lending");
        assert_eq!(outline.qualified, node.qualified);
        assert_eq!(outline.span, Some(Span::new(3, 9)));
    }

    #[test]
    fn a_count_too_large_for_the_wire_saturates() {
        assert_eq!(count(3), 3);
        assert_eq!(count(usize::MAX), u32::MAX);
    }
}
