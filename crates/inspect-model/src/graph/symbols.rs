//! Finding a construct by what is written in it, not only by what it is called.
//!
//! The shape is the language server's `workspace/symbol`: a query in, a list of
//! named things with a container and a location out. It is implemented over
//! this crate's own [`SpecGraph`], not by running `allium-lsp`, which would be a
//! second reading of the spec that could disagree with the parser the rest of
//! the tool trusts (stipulation 5).
//!
//! # Ranking
//!
//! Every whitespace-separated term has to match something. A node whose every
//! term matches its name, kind or module ranks as the browser's own search
//! does — 0 exact name, 1 name prefix, 2 name inside, 3 kind or module only,
//! the best over the terms. A node that needs the author's text for **any**
//! term ranks 4, after every one of those. Ties break on the node id's bytes,
//! never a locale, so the same query over the same spec lists the same order
//! on every machine.
//!
//! The browser keeps searching names itself, because it holds them and that
//! still works with the server gone; it asks this for rank 4 only. Ranks 0–3
//! are implemented twice, here and in `ui/src/lib/search.ts`, and the two are
//! held together by one case table both test suites read:
//! `tests/fixtures/search-cases.json`.
//!
//! # What is searched
//!
//! The words the author wrote: prose notes and guidance, clauses, conditions,
//! fields, what a surface exposes and guarantees, invariant bodies, enum
//! values, config parameters, and the obligation expressions that were
//! *located* in the file. Not yet: trigger and operation parameters, what a
//! rule creates and emits, or comments inside a clause — which is why the
//! browser's empty answer names the sites it looked in rather than saying the
//! spec does not contain the words. Not an obligation's
//! description, which `allium plan` writes ("Verify provided operations on S"),
//! so every surface would match "verify"; and not an expression that could not
//! be located, whose only text is the CLI's.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    NodeDetail, NodeId, NodeKind, Obligation, SpecGraph,
    fold::{Excerpt, excerpt, fold},
};
use crate::span::{LineIndex, Position, Span};

/// How many symbols an answer lists when the caller does not say.
pub const DEFAULT_LIMIT: usize = 12;
/// The most an answer lists, whatever the caller asks for.
pub const MAX_LIMIT: usize = 200;

/// `limit` brought into `1..=MAX_LIMIT`.
#[must_use]
pub fn clamp_limit(limit: usize) -> usize {
    limit.clamp(1, MAX_LIMIT)
}

/// Which matches an answer lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Every rank, names first.
    All,
    /// Only what needed the author's text: rank 4.
    Text,
}

impl Scope {
    /// `all` or `text`, as a query parameter spells it.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "all" => Some(Self::All),
            "text" => Some(Self::Text),
            _ => None,
        }
    }
}

/// The answer to one symbol query.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct Symbols {
    /// The fingerprint of the inspection searched.
    pub digest: String,
    /// The query as it was asked, so a caller can drop an answer to an old one.
    pub query: String,
    /// Every match in the scope, however many `symbols` lists.
    pub total: usize,
    /// The limit applied, after clamping.
    pub limit: usize,
    pub symbols: Vec<Symbol>,
}

/// One construct that matched, after the language server's
/// `SymbolInformation`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct Symbol {
    pub id: NodeId,
    pub name: String,
    /// This tool's own vocabulary, not the server protocol's numbered kinds.
    pub kind: NodeKind,
    /// The module that declares it: the protocol's `containerName`.
    pub container: String,
    pub qualified: String,
    pub location: SymbolLocation,
    /// Why it is listed.
    pub matched: Matched,
    /// 0 exact name, 1 name prefix, 2 name inside, 3 kind or module, 4 text.
    pub rank: u8,
}

/// Where a symbol is declared.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct SymbolLocation {
    /// The file, when the module is one the set loaded.
    pub path: Option<String>,
    /// Byte offsets into that file.
    pub span: Option<Span>,
    /// The line and column of the span's start, counted in characters, as a
    /// person reads it — not the protocol's UTF-16 units (stipulation 4).
    pub start: Option<Position>,
}

/// What a symbol matched on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "on", rename_all = "lowercase")]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub enum Matched {
    Name,
    Kind,
    Module,
    /// The first term that needed text, where it was found first.
    Text {
        site: TextSite,
        /// Absent only if the text could not be cut, which would be a bug.
        excerpt: Option<Excerpt>,
    },
}

/// Which of a construct's texts a match was found in, in the order they are
/// tried.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub enum TextSite {
    /// The comment written above it.
    Note,
    /// An `@guidance` block.
    Guidance,
    /// A rule's `when`, `requires` or `ensures`.
    Clause,
    /// What identifies an actor, or when a trigger fires.
    Condition,
    /// An entity field: its name, type, `when` or the comment above it.
    Field,
    /// What a surface exposes, guarantees, or offers an operation under.
    Surface,
    /// An invariant's body.
    Invariant,
    /// One of an enum's values.
    Value,
    /// A config parameter: its name, type or default.
    Parameter,
    /// An obligation's expression, as located in the file.
    Obligation,
}

/// One piece of a construct's text, kept with its folded copy.
#[derive(Debug, Clone)]
struct Text {
    site: TextSite,
    original: String,
    folded: String,
}

/// One construct, ready to be matched.
#[derive(Debug, Clone)]
struct Entry {
    id: NodeId,
    name: String,
    kind: NodeKind,
    module: String,
    qualified: String,
    location: SymbolLocation,
    name_lower: String,
    module_lower: String,
    /// In [`TextSite`] order.
    texts: Vec<Text>,
}

/// A term of a query, folded both ways it is compared.
struct Term {
    /// Lowercased as the browser's search lowercases it, for names.
    name: String,
    /// Folded per character, as the texts are, for text.
    text: String,
}

/// Why an entry matched, before the answer is cut.
enum Why<'a> {
    Name,
    Kind,
    Module,
    /// The term and the text it was first found in.
    Text {
        term: &'a Term,
        text: &'a Text,
    },
}

/// Every construct of an inspection, indexed once for symbol queries.
#[derive(Debug, Clone, Default)]
pub struct SymbolIndex {
    entries: Vec<Entry>,
}

/// What separates two terms: Unicode whitespace, as Rust has it, and the
/// byte-order mark, which JavaScript's `\s` counts and Rust does not. The
/// browser splits on the same set (`ui/src/lib/search.ts`, `BETWEEN`): a term
/// the two split differently is a construct the text scope leaves to the
/// browser and the browser never lists.
fn between(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

impl SymbolIndex {
    /// Index `graph`, whose modules' texts are `sources` — `(module, text)`,
    /// used for the line and column a symbol starts at.
    #[must_use]
    pub fn new<'a>(
        graph: &SpecGraph,
        sources: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Self {
        let lines: BTreeMap<&str, (&str, LineIndex)> = sources
            .into_iter()
            .map(|(module, text)| (module, (text, LineIndex::new(text))))
            .collect();
        let paths: BTreeMap<&str, &str> = graph
            .modules
            .iter()
            .map(|module| (module.name.as_str(), module.path.as_str()))
            .collect();
        // Each obligation under the one node that owns it, as the module
        // details carry it: a rule's expressions are not also the trigger's.
        let mut owed: BTreeMap<&NodeId, Vec<&Obligation>> = BTreeMap::new();
        for obligation in &graph.obligations {
            if let Some(owner) = obligation.owner(&graph.nodes) {
                owed.entry(&owner.id).or_default().push(obligation);
            }
        }

        let entries = graph
            .nodes
            .iter()
            .map(|node| {
                let start = node
                    .span
                    .zip(lines.get(node.module.as_str()))
                    .map(|(span, (text, index))| index.position(text, span.start));
                let obligations = owed.get(&node.id).into_iter().flatten();
                Entry {
                    id: node.id.clone(),
                    name: node.name.clone(),
                    kind: node.kind,
                    module: node.module.clone(),
                    qualified: node.qualified.clone(),
                    location: SymbolLocation {
                        path: paths.get(node.module.as_str()).map(|path| (*path).to_owned()),
                        span: node.span,
                        start,
                    },
                    name_lower: node.name.to_lowercase(),
                    module_lower: node.module.to_lowercase(),
                    texts: texts(&node.prose.note, &node.prose.guidance, &node.detail, obligations),
                }
            })
            .collect();
        Self { entries }
    }

    /// The constructs matching `query` in `scope`, best first, at most
    /// `limit` of them (clamped), stamped with `digest`.
    #[must_use]
    pub fn find(&self, digest: &str, query: &str, scope: Scope, limit: usize) -> Symbols {
        let limit = clamp_limit(limit);
        let terms: Vec<Term> = query
            .split(between)
            .filter(|term| !term.is_empty())
            .map(|term| Term { name: term.to_lowercase(), text: fold(term) })
            .collect();
        let mut hits: Vec<(u8, &Entry, Why<'_>)> = if terms.is_empty() {
            Vec::new()
        } else {
            self.entries
                .iter()
                .filter_map(|entry| entry.judge(&terms).map(|(rank, why)| (rank, entry, why)))
                .filter(|(rank, _, _)| scope == Scope::All || *rank == TEXT)
                .collect()
        };
        hits.sort_by(|(a, left, _), (b, right, _)| a.cmp(b).then_with(|| left.id.cmp(&right.id)));
        Symbols {
            digest: digest.to_owned(),
            query: query.to_owned(),
            total: hits.len(),
            limit,
            symbols: hits
                .iter()
                .take(limit)
                .map(|(rank, entry, why)| entry.symbol(*rank, why))
                .collect(),
        }
    }
}

/// The rank of a match that needed the author's text.
const TEXT: u8 = 4;

impl Entry {
    /// How well every term matched, or `None` when one matched nothing.
    fn judge<'a>(&'a self, terms: &'a [Term]) -> Option<(u8, Why<'a>)> {
        let kind = self.kind.as_str();
        let mut best = 3;
        let mut on_kind = false;
        let mut needed_text = None;
        for term in terms {
            let in_kind = kind.contains(term.name.as_str());
            if self.name_lower.contains(term.name.as_str())
                || in_kind
                || self.module_lower.contains(term.name.as_str())
            {
                best = best.min(self.name_rank(&term.name));
                on_kind |= in_kind;
                continue;
            }
            let text = self.texts.iter().find(|text| text.folded.contains(term.text.as_str()))?;
            needed_text.get_or_insert(Why::Text { term, text });
        }
        Some(match needed_text {
            Some(why) => (TEXT, why),
            None if best < 3 => (best, Why::Name),
            None if on_kind => (best, Why::Kind),
            None => (best, Why::Module),
        })
    }

    /// 0 exact, 1 prefix, 2 inside, 3 not in the name at all.
    fn name_rank(&self, term: &str) -> u8 {
        if self.name_lower == term {
            0
        } else if self.name_lower.starts_with(term) {
            1
        } else if self.name_lower.contains(term) {
            2
        } else {
            3
        }
    }

    fn symbol(&self, rank: u8, why: &Why<'_>) -> Symbol {
        let matched = match why {
            Why::Name => Matched::Name,
            Why::Kind => Matched::Kind,
            Why::Module => Matched::Module,
            Why::Text { term, text } => {
                Matched::Text { site: text.site, excerpt: excerpt(&text.original, &term.text) }
            }
        };
        Symbol {
            id: self.id.clone(),
            name: self.name.clone(),
            kind: self.kind,
            container: self.module.clone(),
            qualified: self.qualified.clone(),
            location: self.location.clone(),
            matched,
            rank,
        }
    }
}

/// Every piece of author text a construct carries, in [`TextSite`] order.
fn texts<'a>(
    note: &[String],
    guidance: &[String],
    detail: &NodeDetail,
    obligations: impl Iterator<Item = &'a &'a Obligation>,
) -> Vec<Text> {
    let mut found: Vec<(TextSite, &str)> = Vec::new();
    found.extend(note.iter().map(|line| (TextSite::Note, line.as_str())));
    found.extend(guidance.iter().map(|line| (TextSite::Guidance, line.as_str())));
    match detail {
        NodeDetail::Rule(rule) => {
            found
                .extend(rule.clauses.iter().map(|clause| (TextSite::Clause, clause.text.as_str())));
        }
        NodeDetail::Trigger(trigger) => {
            found.extend(trigger.condition.iter().map(|text| (TextSite::Condition, text.as_str())));
        }
        NodeDetail::Actor(actor) => {
            found.extend(actor.condition.iter().map(|text| (TextSite::Condition, text.as_str())));
        }
        NodeDetail::Entity(entity) => {
            for field in &entity.fields {
                found.push((TextSite::Field, &field.name));
                found.push((TextSite::Field, &field.type_expr));
                found.extend(field.when.iter().map(|text| (TextSite::Field, text.as_str())));
                found.extend(field.note.iter().map(|line| (TextSite::Field, line.as_str())));
            }
        }
        NodeDetail::Surface(surface) => {
            found.extend(surface.exposes.iter().map(|text| (TextSite::Surface, text.as_str())));
            found.extend(surface.guarantees.iter().map(|text| (TextSite::Surface, text.as_str())));
            found.extend(
                surface
                    .provides
                    .iter()
                    .filter_map(|operation| operation.when.as_deref())
                    .map(|text| (TextSite::Surface, text)),
            );
        }
        NodeDetail::Invariant(invariant) => {
            found.extend(
                invariant.expression.iter().map(|text| (TextSite::Invariant, text.as_str())),
            );
        }
        NodeDetail::Enum(values) => {
            found.extend(values.values.iter().map(|value| (TextSite::Value, value.as_str())));
        }
        NodeDetail::Config(config) => {
            for parameter in &config.parameters {
                found.push((TextSite::Parameter, &parameter.name));
                found.push((TextSite::Parameter, &parameter.type_expr));
                found.extend(
                    parameter.default_expr.iter().map(|text| (TextSite::Parameter, text.as_str())),
                );
            }
        }
        NodeDetail::None => {}
    }
    found.extend(
        obligations
            .filter_map(|obligation| obligation.expression.as_ref())
            .flat_map(|expression| &expression.parts)
            .map(|part| (TextSite::Obligation, part.text.as_str())),
    );
    // Stable, so within a site the texts keep the order the construct has them.
    found.sort_by_key(|(site, _)| *site);
    found
        .into_iter()
        .filter(|(_, text)| !text.trim().is_empty())
        .map(|(site, text)| Text { site, original: text.to_owned(), folded: fold(text) })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::{
        ActorDetail, ConfigDetail, ConfigParameter, EntityDetail, EntityField, EntityKind,
        EnumDetail, InvariantDetail, Node, ObligationExpression, RuleClause, RuleDetail,
        SourcePart, SurfaceDetail, SurfaceOperation, TriggerDetail, TriggerSource,
    };

    fn rule(module: &str, name: &str, clauses: &[&str]) -> Node {
        Node::new(module, NodeKind::Rule, name).with(NodeDetail::Rule(RuleDetail {
            trigger: "Go".to_owned(),
            source: TriggerSource::External,
            clauses: clauses
                .iter()
                .map(|text| RuleClause {
                    keyword: "requires".to_owned(),
                    text: (*text).to_owned(),
                    span: None,
                })
                .collect(),
            creates: Vec::new(),
            emits: Vec::new(),
        }))
    }

    fn graph(nodes: Vec<Node>) -> SpecGraph {
        let mut graph = SpecGraph::new("v");
        graph.nodes = nodes;
        graph
    }

    fn find(graph: &SpecGraph, query: &str) -> Vec<(String, u8)> {
        SymbolIndex::new(graph, [])
            .find("d", query, Scope::All, MAX_LIMIT)
            .symbols
            .into_iter()
            .map(|symbol| (symbol.name, symbol.rank))
            .collect()
    }

    fn guided(module: &str, kind: NodeKind, name: &str, guidance: &str) -> Node {
        let mut node = Node::new(module, kind, name);
        node.prose.guidance = vec![guidance.to_owned()];
        node
    }

    #[test]
    fn a_word_only_in_guidance_is_found_and_ranked_after_every_name_match() {
        let graph = graph(vec![
            guided("lending", NodeKind::Rule, "Chase", "Overdue loans are chased weekly."),
            Node::new("lending", NodeKind::Entity, "Overdue"),
            Node::new("zzz", NodeKind::Entity, "LoanOverdueNotice"),
        ]);
        assert_eq!(
            find(&graph, "overdue"),
            vec![
                ("Overdue".to_owned(), 0),
                ("LoanOverdueNotice".to_owned(), 2),
                ("Chase".to_owned(), 4)
            ]
        );
    }

    #[test]
    fn a_query_needing_text_for_one_term_ranks_after_every_name_kind_module_match() {
        // `rule` matches all three on kind; `queue` names one, sits in the
        // module of another, and only the third's guidance says it.
        let graph = graph(vec![
            guided("aaa", NodeKind::Rule, "Hold", "Puts the message on the queue."),
            Node::new("queue", NodeKind::Rule, "Send"),
            Node::new("zzz", NodeKind::Rule, "QueueOnSend"),
        ]);
        assert_eq!(
            find(&graph, "rule queue"),
            vec![("QueueOnSend".to_owned(), 1), ("Send".to_owned(), 3), ("Hold".to_owned(), 4)]
        );
    }

    #[test]
    fn every_term_has_to_match_something() {
        let graph = graph(vec![guided("m", NodeKind::Rule, "Hold", "the queue")]);
        assert!(find(&graph, "queue nowhere").is_empty());
        assert!(find(&graph, "rule nowhere").is_empty());
    }

    #[test]
    fn rank_three_says_whether_the_kind_or_the_module_matched() {
        let graph = graph(vec![
            Node::new("lending", NodeKind::Rule, "Borrow"),
            Node::new("rules", NodeKind::Entity, "Copy"),
        ]);
        let index = SymbolIndex::new(&graph, []);
        let matched = |query: &str| -> Vec<Matched> {
            index.find("d", query, Scope::All, 10).symbols.into_iter().map(|s| s.matched).collect()
        };
        assert_eq!(matched("rule"), vec![Matched::Kind, Matched::Module]);
        assert_eq!(matched("lending"), vec![Matched::Module]);
        assert_eq!(matched("lending rule"), vec![Matched::Kind]);
        assert_eq!(matched("borrow lending"), vec![Matched::Name]);
    }

    #[test]
    fn matched_picks_the_first_term_needing_text_and_the_first_site_in_order() {
        let mut node = rule("m", "Hold", &["queue.size > 0"]);
        node.prose.note = vec!["Holds the queue until a courier is free.".to_owned()];
        node.prose.guidance = vec!["A courier is never paged twice.".to_owned()];
        let index = SymbolIndex::new(&graph(vec![node]), []);
        let site = |query: &str| match &index.find("d", query, Scope::All, 1).symbols[0].matched {
            Matched::Text { site, excerpt } => {
                (*site, excerpt.as_ref().map(|e| e.hit.clone()).unwrap_or_default())
            }
            other => panic!("{other:?}"),
        };
        // `courier` is first in the note, though guidance says it too.
        assert_eq!(site("courier"), (TextSite::Note, "courier".to_owned()));
        // `paged` needs text first; `queue` is in the note and a clause.
        assert_eq!(site("paged queue"), (TextSite::Guidance, "paged".to_owned()));
        assert_eq!(site("queue paged"), (TextSite::Note, "queue".to_owned()));
        assert_eq!(site("size"), (TextSite::Clause, "size".to_owned()));
        // A term the name answers does not choose the site.
        assert_eq!(site("hold paged"), (TextSite::Guidance, "paged".to_owned()));
    }

    #[test]
    fn ties_break_on_id_bytes_not_locale() {
        let graph = graph(vec![
            Node::new("m", NodeKind::Entity, "apfel"),
            Node::new("m", NodeKind::Entity, "Äpfel"),
            Node::new("m", NodeKind::Entity, "Zebra"),
        ]);
        // A locale would say apfel, Äpfel, Zebra.
        let names: Vec<String> = find(&graph, "e").into_iter().map(|(name, _)| name).collect();
        assert_eq!(names, ["Zebra", "apfel", "Äpfel"]);
        // And shuffled input lists the same order.
        let mut reversed = graph.clone();
        reversed.nodes.reverse();
        assert_eq!(find(&reversed, "e"), find(&graph, "e"));
    }

    #[test]
    fn the_position_counts_characters_after_an_em_dash() {
        let text = "-- a note — with a dash\n—— rule Hold { }\n";
        let mut node = Node::new("m", NodeKind::Rule, "Hold");
        let at = text.find("Hold").expect("present");
        node.span = Some(Span::new(at, at + 4));
        let mut graph = graph(vec![node]);
        graph.modules.push(crate::graph::Module {
            name: "m".to_owned(),
            path: "specs/m.allium".to_owned(),
            imports: Vec::new(),
            language_version: None,
        });
        let answer = SymbolIndex::new(&graph, [("m", text)]).find("d", "hold", Scope::All, 1);
        let location = &answer.symbols[0].location;
        assert_eq!(location.path.as_deref(), Some("specs/m.allium"));
        assert_eq!(location.span, Some(Span::new(at, at + 4)));
        assert_eq!(location.start, Some(Position { line: 2, column: 9 }));

        // No source, no position; an unknown module, no path.
        let answer = SymbolIndex::new(&graph, []).find("d", "hold", Scope::All, 1);
        assert_eq!(answer.symbols[0].location.start, None);
        graph.modules.clear();
        let answer = SymbolIndex::new(&graph, [("m", text)]).find("d", "hold", Scope::All, 1);
        assert_eq!(answer.symbols[0].location.path, None);
    }

    #[test]
    fn an_empty_query_lists_nothing() {
        let index = SymbolIndex::new(&graph(vec![Node::new("m", NodeKind::Rule, "Hold")]), []);
        for query in ["", "   ", "\t\n"] {
            let answer = index.find("d", query, Scope::All, 10);
            assert!(answer.symbols.is_empty(), "{query:?}");
            assert_eq!(answer.total, 0);
            assert_eq!(answer.query, query);
        }
    }

    fn owed(
        construct: &str,
        description: &str,
        expression: Option<ObligationExpression>,
    ) -> Obligation {
        Obligation {
            id: "x".to_owned(),
            category: "rule_failure".to_owned(),
            description: description.to_owned(),
            construct: construct.to_owned(),
            module: "m".to_owned(),
            span: None,
            expression,
            detail: Vec::new(),
        }
    }

    #[test]
    fn obligation_descriptions_and_unlocated_expressions_are_not_searched() {
        let mut graph = graph(vec![
            Node::new("m", NodeKind::Rule, "Hold"),
            Node::new("m", NodeKind::Rule, "Send"),
            Node::new("m", NodeKind::Rule, "Other"),
        ]);
        graph.obligations = vec![
            owed("Hold", "Verify the precondition fails", None),
            owed(
                "Send",
                "",
                Some(ObligationExpression {
                    reported: "courier.paged".to_owned(),
                    parts: Vec::new(),
                    one_line: None,
                }),
            ),
            owed(
                "Other",
                "",
                Some(ObligationExpression {
                    reported: "allium says this".to_owned(),
                    parts: vec![SourcePart { span: Span::new(0, 9), text: "parcel.ok".to_owned() }],
                    one_line: Some("parcel.ok".to_owned()),
                }),
            ),
        ];
        assert!(find(&graph, "verify").is_empty(), "the CLI's description");
        assert!(find(&graph, "paged").is_empty(), "an expression not found in the file");
        assert!(find(&graph, "allium").is_empty(), "the CLI's words for a located one");
        let index = SymbolIndex::new(&graph, []);
        let answer = index.find("d", "parcel", Scope::All, 10);
        assert_eq!(answer.symbols.len(), 1);
        assert_eq!(answer.symbols[0].name, "Other");
        assert!(matches!(
            answer.symbols[0].matched,
            Matched::Text { site: TextSite::Obligation, .. }
        ));
    }

    #[test]
    fn every_kind_of_author_text_is_searched_at_its_site() {
        let mut entity =
            Node::new("m", NodeKind::Entity, "E").with(NodeDetail::Entity(EntityDetail {
                kind: EntityKind::Internal,
                fields: vec![EntityField {
                    when: Some("fieldwhen".to_owned()),
                    note: vec!["fieldnote".to_owned()],
                    ..EntityField::new("fieldname", "Fieldtype")
                }],
                transitions: Vec::new(),
                parent: None,
            }));
        entity.prose.note = vec![String::new(), "  ".to_owned()];
        let nodes = vec![
            entity,
            Node::new("m", NodeKind::Trigger, "T").with(NodeDetail::Trigger(TriggerDetail {
                source: TriggerSource::State,
                parameters: Vec::new(),
                optional: Vec::new(),
                condition: Some("triggercondition".to_owned()),
                entity: None,
            })),
            Node::new("m", NodeKind::Actor, "A").with(NodeDetail::Actor(ActorDetail {
                entity: None,
                condition: Some("actorcondition".to_owned()),
                within: None,
            })),
            Node::new("m", NodeKind::Surface, "S").with(NodeDetail::Surface(SurfaceDetail {
                actor: None,
                actor_binding: None,
                context: None,
                exposes: vec!["exposedfield".to_owned()],
                provides: vec![SurfaceOperation {
                    trigger: "Go".to_owned(),
                    parameters: Vec::new(),
                    when: Some("operationguard".to_owned()),
                }],
                guarantees: vec!["guaranteetext".to_owned()],
            })),
            Node::new("m", NodeKind::Invariant, "I").with(NodeDetail::Invariant(InvariantDetail {
                expression: Some("invariantbody".to_owned()),
                entities: Vec::new(),
            })),
            rule("m", "R", &["clausetext"]),
            // Drawn as rows in their boxes on the canvas, so a search that
            // said the spec's words do not contain them would be contradicted
            // by the screen.
            Node::new("m", NodeKind::Enum, "M")
                .with(NodeDetail::Enum(EnumDetail { values: vec!["enumvalue".to_owned()] })),
            Node::new("m", NodeKind::Config, "C").with(NodeDetail::Config(ConfigDetail {
                parameters: vec![ConfigParameter {
                    name: "paramname".to_owned(),
                    type_expr: "paramtype".to_owned(),
                    default_expr: Some("paramdefault".to_owned()),
                }],
            })),
        ];
        let index = SymbolIndex::new(&graph(nodes), []);
        let cases = [
            ("fieldname", "E", TextSite::Field),
            ("fieldtype", "E", TextSite::Field),
            ("fieldwhen", "E", TextSite::Field),
            ("fieldnote", "E", TextSite::Field),
            ("triggercondition", "T", TextSite::Condition),
            ("actorcondition", "A", TextSite::Condition),
            ("exposedfield", "S", TextSite::Surface),
            ("guaranteetext", "S", TextSite::Surface),
            ("operationguard", "S", TextSite::Surface),
            ("invariantbody", "I", TextSite::Invariant),
            ("clausetext", "R", TextSite::Clause),
            ("enumvalue", "M", TextSite::Value),
            ("paramname", "C", TextSite::Parameter),
            ("paramtype", "C", TextSite::Parameter),
            ("paramdefault", "C", TextSite::Parameter),
        ];
        for (query, name, expected) in cases {
            let answer = index.find("d", query, Scope::All, 10);
            assert_eq!(answer.symbols.len(), 1, "{query}");
            assert_eq!(answer.symbols[0].name, name, "{query}");
            match &answer.symbols[0].matched {
                Matched::Text { site, excerpt } => {
                    assert_eq!(*site, expected, "{query}");
                    assert_eq!(
                        excerpt.as_ref().map(|e| e.hit.to_lowercase()),
                        Some(query.to_owned())
                    );
                }
                other => panic!("{query}: {other:?}"),
            }
        }
    }

    #[test]
    fn an_excerpt_in_a_clause_after_a_dotted_capital_i_is_the_authors_text() {
        let graph = graph(vec![rule("m", "Hold", &["İstanbul ẞtraße — Overdue.count > 0"])]);
        let answer = SymbolIndex::new(&graph, []).find("d", "overdue", Scope::All, 1);
        match &answer.symbols[0].matched {
            Matched::Text { excerpt: Some(excerpt), .. } => {
                assert_eq!(excerpt.hit, "Overdue");
                assert_eq!(excerpt.before, "İstanbul ẞtraße — ");
                assert_eq!(excerpt.after, ".count > 0");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn total_counts_every_match_and_limit_says_what_was_applied() {
        let nodes =
            (0..30).map(|at| Node::new("m", NodeKind::Rule, &format!("Rule{at:02}"))).collect();
        let index = SymbolIndex::new(&graph(nodes), []);
        let answer = index.find("d", "rule", Scope::All, 5);
        assert_eq!((answer.total, answer.limit, answer.symbols.len()), (30, 5, 5));
        assert_eq!(answer.symbols[0].name, "Rule00");
        let answer = index.find("d", "rule", Scope::All, 500);
        assert_eq!((answer.total, answer.limit, answer.symbols.len()), (30, MAX_LIMIT, 30));
        let answer = index.find("d", "rule", Scope::All, 0);
        assert_eq!((answer.total, answer.limit, answer.symbols.len()), (30, 1, 1));
        assert_eq!(answer.digest, "d");
    }

    #[test]
    fn scope_text_leaves_out_name_matches() {
        let graph = graph(vec![
            guided("m", NodeKind::Rule, "Chase", "Overdue loans."),
            Node::new("m", NodeKind::Entity, "Overdue"),
        ]);
        let index = SymbolIndex::new(&graph, []);
        let all = index.find("d", "overdue", Scope::All, 10);
        let text = index.find("d", "overdue", Scope::Text, 10);
        assert_eq!(all.total, 2);
        assert_eq!(text.total, 1);
        assert_eq!(text.symbols, all.symbols[1..]);
    }

    #[test]
    fn limits_and_scopes_are_parsed_and_clamped() {
        assert_eq!(clamp_limit(0), 1);
        assert_eq!(clamp_limit(1), 1);
        assert_eq!(clamp_limit(MAX_LIMIT), MAX_LIMIT);
        assert_eq!(clamp_limit(MAX_LIMIT + 1), MAX_LIMIT);
        assert_eq!(Scope::parse("all"), Some(Scope::All));
        assert_eq!(Scope::parse("text"), Some(Scope::Text));
        assert_eq!(Scope::parse("Text"), None);
        assert_eq!(Scope::parse(""), None);
    }
}
