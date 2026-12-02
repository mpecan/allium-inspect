//! A fingerprint of a graph and the text it came from.
//!
//! The browser holds an [`Outline`](super::Outline) and asks for a module's
//! detail later. Between the two requests the spec can be saved and re-read,
//! and a detail cut from the new version shown under an outline from the old
//! one would put text on screen that matches nothing around it. Every answer
//! therefore carries this digest, and an answer whose digest differs from the
//! outline's is refused rather than shown.
//!
//! **What it promises: stable for one binary.** It is
//! [`std::hash::DefaultHasher`] with its fixed keys, which std does not promise
//! to keep the same across Rust releases — and this crate is built by its users
//! with their own toolchain. That is enough, because equality is the only thing
//! ever trusted: a server and the outline it sent are the same binary. A digest
//! that changed under a toolchain upgrade costs one extra refetch, never wrong
//! data. Two different specs with one digest would need a 64-bit collision.

use std::hash::{DefaultHasher, Hasher};

use super::SpecGraph;

/// The digest of `graph` and the text of each `(module, text)` in `sources`.
///
/// The order of `sources` is part of the input; callers pass a `BTreeMap`'s
/// iteration, which is module order.
#[must_use]
pub fn digest<'a>(
    graph: &SpecGraph,
    sources: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> String {
    let mut hasher = DefaultHasher::new();
    // Serialising a graph of strings, vectors and derived enums cannot fail;
    // were it ever to, the error text is hashed rather than nothing, so two
    // graphs that both failed still do not share a digest with an empty one.
    match serde_json::to_vec(graph) {
        Ok(bytes) => hasher.write(&bytes),
        Err(error) => hasher.write(error.to_string().as_bytes()),
    }
    for (module, text) in sources {
        // Length-prefixed, so `("ab", "c")` and `("a", "bc")` differ.
        hasher.write_usize(module.len());
        hasher.write(module.as_bytes());
        hasher.write_usize(text.len());
        hasher.write(text.as_bytes());
    }
    format!("{:016x}", hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::{Edge, EdgeKind, Node, NodeId, NodeKind, Obligation};

    fn graph() -> SpecGraph {
        let mut graph = SpecGraph::new("v");
        graph.nodes.push(Node::new("lending", NodeKind::Entity, "Copy"));
        graph
    }

    const SOURCES: [(&str, &str); 2] =
        [("catalogue", "entity Book {}\n"), ("lending", "entity Copy {} -- “quoted”\n")];

    #[test]
    fn the_same_input_gives_the_same_digest() {
        // Catches a switch to a randomly keyed hasher, which would make every
        // detail answer look like it came from another version of the spec.
        assert_eq!(digest(&graph(), SOURCES), digest(&graph(), SOURCES));
        assert_eq!(digest(&graph(), SOURCES).len(), 16);
    }

    #[test]
    fn one_changed_byte_of_source_moves_the_digest() {
        let changed = [SOURCES[0], ("lending", "entity Copy {} -- “quoted”\r")];
        assert_ne!(digest(&graph(), SOURCES), digest(&graph(), changed));
    }

    #[test]
    fn a_source_moved_between_module_and_text_moves_the_digest() {
        assert_ne!(digest(&graph(), [("ab", "c")]), digest(&graph(), [("a", "bc")]));
        assert_ne!(digest(&graph(), [("a", "")]), digest(&graph(), []));
    }

    #[test]
    fn a_changed_node_moves_the_digest() {
        let mut changed = graph();
        changed.nodes[0].name = "Kopy".to_owned();
        assert_ne!(digest(&graph(), SOURCES), digest(&changed, SOURCES));
    }

    #[test]
    fn a_changed_edge_moves_the_digest() {
        let mut changed = graph();
        changed.edges.push(Edge::new(
            NodeId::new("lending", NodeKind::Entity, "Copy"),
            NodeId::new("lending", NodeKind::Entity, "Copy"),
            EdgeKind::Field,
            "self",
        ));
        assert_ne!(digest(&graph(), SOURCES), digest(&changed, SOURCES));
    }

    #[test]
    fn a_changed_obligation_moves_the_digest() {
        let mut changed = graph();
        changed.obligations.push(Obligation {
            id: "rule-success.X".to_owned(),
            category: "rule_success".to_owned(),
            description: String::new(),
            construct: "X".to_owned(),
            module: "lending".to_owned(),
            span: None,
            expression: None,
            detail: Vec::new(),
        });
        assert_ne!(digest(&graph(), SOURCES), digest(&changed, SOURCES));
    }
}
