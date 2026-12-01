//! `GET /api/symbols?q=…[&limit=…][&scope=all|text]`: find a construct by its
//! name or by the words written in it.
//!
//! The shape is the language server's `workspace/symbol`, answered from the
//! inspection's own index (`inspect_model::SymbolIndex`); the ranking lives
//! there so the mutation run covers it. This file only reads the parameters.
//!
//! A parameter that does not parse is a 400 whose JSON body names it and what
//! it accepts — axum's default rejection is a sentence about a deserialiser,
//! which tells a person typing a URL nothing about what to type instead.

use axum::{
    Json,
    extract::{Query, State, rejection::QueryRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use inspect_model::graph::{DEFAULT_LIMIT, MAX_LIMIT, Scope};
use serde::{Deserialize, Serialize};

use crate::{outline::uncached, state::AppState};

/// The query string, every field read as text and checked here.
#[derive(Debug, Deserialize)]
pub struct Asked {
    q: Option<String>,
    limit: Option<String>,
    scope: Option<String>,
}

/// The body of a 400.
#[derive(Debug, Serialize)]
struct Unusable {
    message: String,
}

fn unusable(message: String) -> Response {
    (StatusCode::BAD_REQUEST, Json(Unusable { message })).into_response()
}

/// `GET /api/symbols`.
pub async fn symbols(
    State(state): State<AppState>,
    asked: Result<Query<Asked>, QueryRejection>,
) -> Response {
    // Every field is text, so this is a repeated parameter or a malformed
    // escape; still a JSON 400, as the module doc promises.
    let Query(asked) = match asked {
        Ok(asked) => asked,
        Err(rejection) => {
            return unusable(format!(
                "{}; `q`, `limit` and `scope` may each be given once",
                rejection.body_text()
            ));
        }
    };
    let limit = match asked.limit.as_deref().map(str::parse::<usize>) {
        None => DEFAULT_LIMIT,
        Some(Ok(limit)) => limit,
        Some(Err(_)) => {
            return unusable(format!(
                "`limit` must be a whole number; it is clamped to 1..={MAX_LIMIT}"
            ));
        }
    };
    let scope = match asked.scope.as_deref() {
        None => Scope::All,
        Some(text) => match Scope::parse(text) {
            Some(scope) => scope,
            None => {
                return unusable(format!("`scope` must be `all` or `text`, not `{text}`"));
            }
        },
    };
    let inspection = state.get();
    let query = asked.q.unwrap_or_default();
    uncached(Json(inspection.symbols.find(&inspection.digest, &query, scope, limit)))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::panic, clippy::expect_used)]

    use axum::body::{Body, to_bytes};
    use http::Request;
    use inspect_model::{Module, Node, NodeKind, SpecGraph};
    use serde_json::Value;
    use tower::ServiceExt;

    use crate::{
        router,
        state::{AppState, Inspection, ModuleSource},
    };

    const TEXT: &str = "-- Overdue loans — chased weekly.\nrule Chase {}\nentity Overdue {}\n";

    fn state() -> AppState {
        let mut graph = SpecGraph::new("v");
        graph.modules.push(Module {
            name: "lending".to_owned(),
            path: "specs/lending.allium".to_owned(),
            imports: Vec::new(),
            language_version: Some(3),
        });
        let mut chase = Node::new("lending", NodeKind::Rule, "Chase");
        chase.prose.note = vec!["Overdue loans — chased weekly.".to_owned()];
        let at = TEXT.find("rule Chase").expect("present");
        chase.span = Some(inspect_model::Span::new(at, at + 13));
        graph.nodes.push(chase);
        graph.nodes.push(Node::new("lending", NodeKind::Entity, "Overdue"));
        for at in 0..30 {
            graph.nodes.push(Node::new("lending", NodeKind::Rule, &format!("Rule{at:02}")));
        }
        AppState::new(Inspection::from_parts(
            graph,
            vec![ModuleSource {
                digest: String::new(),
                module: "lending".to_owned(),
                path: "specs/lending.allium".to_owned(),
                text: TEXT.to_owned(),
            }],
        ))
    }

    async fn get(state: AppState, uri: &str) -> (http::StatusCode, Option<String>, Value) {
        let response = router(state)
            .oneshot(Request::builder().uri(uri).body(Body::empty()).expect("a request"))
            .await
            .expect("a response");
        let status = response.status();
        let cache = response
            .headers()
            .get(http::header::CACHE_CONTROL)
            .map(|value| value.to_str().expect("ASCII").to_owned());
        let bytes = to_bytes(response.into_body(), 1 << 20).await.expect("a body");
        (status, cache, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    #[tokio::test]
    async fn the_symbols_route_carries_the_digest_and_is_not_cached() {
        let state = state();
        let digest = state.get().digest.clone();
        let (status, cache, json) = get(state, "/api/symbols?q=overdue").await;
        assert_eq!(status, http::StatusCode::OK);
        assert_eq!(cache.as_deref(), Some("no-store"));
        assert_eq!(json["digest"], digest.as_str());
        assert_eq!(json["query"], "overdue");
        assert_eq!(json["symbols"][0]["id"], "lending::entity::Overdue");
        assert_eq!(json["symbols"][0]["matched"]["on"], "name");
        let chase = &json["symbols"][1];
        assert_eq!(chase["rank"], 4);
        assert_eq!(chase["container"], "lending");
        assert_eq!(chase["location"]["path"], "specs/lending.allium");
        assert_eq!(chase["location"]["start"]["line"], 2);
        assert_eq!(chase["matched"]["on"], "text");
        assert_eq!(chase["matched"]["site"], "note");
        assert_eq!(chase["matched"]["excerpt"]["hit"], "Overdue");
        assert_eq!(chase["matched"]["excerpt"]["after"], " loans — chased weekly.");
    }

    #[tokio::test]
    async fn total_counts_every_match_and_limit_says_what_was_applied() {
        let (_, _, json) = get(state(), "/api/symbols?q=rule").await;
        assert_eq!(json["limit"], 12, "the default");
        assert_eq!(json["total"], 31);
        assert_eq!(json["symbols"].as_array().map(Vec::len), Some(12));

        let (_, _, json) = get(state(), "/api/symbols?q=rule&limit=500").await;
        assert_eq!(json["limit"], 200);
        assert_eq!(json["total"], 31);
        assert_eq!(json["symbols"].as_array().map(Vec::len), Some(31));
    }

    #[tokio::test]
    async fn a_non_numeric_limit_is_a_400_naming_it() {
        for uri in ["/api/symbols?q=rule&limit=lots", "/api/symbols?q=rule&limit=-1"] {
            let (status, _, json) = get(state(), uri).await;
            assert_eq!(status, http::StatusCode::BAD_REQUEST, "{uri}");
            assert!(json["message"].as_str().is_some_and(|m| m.contains("`limit`")), "{json}");
        }
    }

    #[tokio::test]
    async fn an_unknown_scope_is_a_400_naming_it() {
        let (status, _, json) = get(state(), "/api/symbols?q=rule&scope=names").await;
        assert_eq!(status, http::StatusCode::BAD_REQUEST);
        let message = json["message"].as_str().unwrap_or_default();
        assert!(message.contains("`scope`") && message.contains("`names`"), "{message}");
    }

    #[tokio::test]
    async fn a_query_string_that_does_not_parse_is_a_json_400_too() {
        // Not one of the parameters checked by hand: the deserialiser itself
        // refuses a repeated `q`. That is still a JSON body saying so, not
        // axum's plain-text sentence.
        let (status, _, json) = get(state(), "/api/symbols?q=copy&q=loan").await;
        assert_eq!(status, http::StatusCode::BAD_REQUEST);
        let message = json["message"].as_str().unwrap_or_default();
        assert!(message.contains("`q`"), "{json}");
    }

    #[tokio::test]
    async fn scope_text_leaves_out_name_matches() {
        let (status, _, json) = get(state(), "/api/symbols?q=overdue&scope=text").await;
        assert_eq!(status, http::StatusCode::OK);
        assert_eq!(json["total"], 1);
        assert_eq!(json["symbols"][0]["id"], "lending::rule::Chase");
    }

    #[tokio::test]
    async fn no_query_lists_nothing() {
        for uri in ["/api/symbols", "/api/symbols?q=", "/api/symbols?q=%20%20"] {
            let (status, _, json) = get(state(), uri).await;
            assert_eq!(status, http::StatusCode::OK, "{uri}");
            assert_eq!(json["total"], 0, "{uri}");
            assert_eq!(json["symbols"], Value::Array(Vec::new()), "{uri}");
        }
    }
}
