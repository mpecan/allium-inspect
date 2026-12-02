//! The name search, held to the same answers in Rust and in the browser.
//!
//! Ranks 0–3 are implemented twice: by `SymbolIndex` here, and by
//! `ui/src/lib/search.ts`, which keeps answering when the server is gone. Two
//! implementations are two answers waiting to disagree, so both read one table
//! of cases, `tests/fixtures/search-cases.json`, and either drifting fails its
//! own suite.

#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeMap;

use inspect_model::{
    Node, NodeKind, SpecGraph, SymbolIndex,
    graph::{MAX_LIMIT, Scope},
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Table {
    sets: BTreeMap<String, Vec<Declared>>,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Declared {
    kind: NodeKind,
    name: String,
    module: String,
}

#[derive(Deserialize)]
struct Case {
    about: String,
    set: String,
    query: String,
    ids: Vec<String>,
}

fn table() -> Table {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/search-cases.json");
    let text = std::fs::read_to_string(path).expect("the case table is readable");
    serde_json::from_str(&text).expect("the case table parses")
}

#[test]
fn the_shared_case_table_holds_for_the_server() {
    let table = table();
    assert!(table.cases.len() >= 10, "the table is the browser's tests too");
    for case in &table.cases {
        let mut graph = SpecGraph::new("v");
        graph.nodes = table.sets[&case.set]
            .iter()
            .map(|node| Node::new(&node.module, node.kind, &node.name))
            .collect();
        let answer = SymbolIndex::new(&graph, []).find("d", &case.query, Scope::All, MAX_LIMIT);
        let ids: Vec<&str> = answer.symbols.iter().map(|symbol| symbol.id.as_str()).collect();
        assert_eq!(ids, case.ids, "{}: {:?}", case.about, case.query);
        assert!(answer.symbols.iter().all(|symbol| symbol.rank <= 3), "{}", case.about);
    }
}
