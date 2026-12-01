//! The routes the browser reads the spec through: an outline first, and a
//! module's detail and source when something in it is selected.
//!
//! The split is server → browser only. The server keeps the whole
//! [`crate::Inspection`]; linking, the simulator and the journeys
//! never see an outline.
//!
//! Every answer here carries the inspection's digest, and a request that names
//! the digest it expects is refused with **409** when the spec has been re-read
//! since — with the current digest in the body, so the browser knows it has to
//! fetch a new outline rather than show text from one version of the spec
//! under a picture of another. Each handler reads the inspection once, so the
//! check and the data it guards cannot straddle a swap.

use axum::{
    Json,
    extract::{Path, Query, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use inspect_model::ModuleDetail;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::state::{AppState, Inspection};

/// The body of a 409: the answer asked for belongs to another version.
#[derive(Debug, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct RefusedDetail {
    /// The digest of the spec the server holds now.
    pub digest: String,
    pub message: String,
}

/// `?digest=…`: the version of the spec the caller is showing.
#[derive(Debug, Deserialize)]
pub struct Expected {
    digest: Option<String>,
}

/// Never cached: each answer is a fact about one version of the spec.
pub(crate) fn uncached(response: impl IntoResponse) -> Response {
    let mut response = response.into_response();
    response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// A 409 when the caller expected a digest the server no longer holds.
fn refuse_if_stale(inspection: &Inspection, expected: &Expected) -> Option<Response> {
    match &expected.digest {
        Some(digest) if *digest != inspection.digest => Some(uncached((
            StatusCode::CONFLICT,
            Json(RefusedDetail {
                digest: inspection.digest.clone(),
                message: format!(
                    "the spec was re-read: this answer would be from version {}, \
                     and the caller is showing {digest}",
                    inspection.digest
                ),
            }),
        ))),
        _ => None,
    }
}

/// A 404 that names the modules that *are* loaded.
///
/// A 404 whose body names the alternatives is the difference between a dead
/// end and a correction.
fn no_such_module(inspection: &Inspection, module: &str) -> Response {
    // The graph's modules and the ones with source: the same set unless a
    // file vanished, and a name in either is one the reader can see.
    let known: std::collections::BTreeSet<&str> = inspection
        .graph
        .modules
        .iter()
        .map(|declared| declared.name.as_str())
        .chain(inspection.modules())
        .collect();
    let known: Vec<&str> = known.into_iter().collect();
    (
        StatusCode::NOT_FOUND,
        format!(
            "no module named `{module}` is loaded. Loaded modules: {}",
            if known.is_empty() { "none".to_owned() } else { known.join(", ") }
        ),
    )
        .into_response()
}

/// `GET /api/spec/outline`: what the browser needs before anything is picked.
pub async fn outline(State(state): State<AppState>) -> Response {
    let inspection = state.get();
    // Serialised straight from the held value: no clone of a megabyte-sized
    // structure per request.
    uncached(Json(&inspection.outline))
}

/// `GET /api/spec/detail/{module}[?digest=…]`: one module's full detail.
pub async fn detail(
    State(state): State<AppState>,
    Path(module): Path<String>,
    Query(expected): Query<Expected>,
) -> Response {
    let inspection = state.get();
    if let Some(refused) = refuse_if_stale(&inspection, &expected) {
        return refused;
    }
    match ModuleDetail::of(&inspection.graph, &module, &inspection.digest) {
        Some(detail) => uncached(Json(detail)),
        None => no_such_module(&inspection, &module),
    }
}

/// `GET /api/spec/source/{module}[?digest=…]`: one module's source text.
pub async fn source(
    State(state): State<AppState>,
    Path(module): Path<String>,
    Query(expected): Query<Expected>,
) -> Response {
    let inspection = state.get();
    if let Some(refused) = refuse_if_stale(&inspection, &expected) {
        return refused;
    }
    if let Some(source) = inspection.source(&module) {
        return uncached(Json(source));
    }
    // Two different answers. A module the graph does not have is a wrong
    // name, and the list of right ones is the correction. A module the graph
    // *does* have, whose file could not be re-read, is a missing file — and
    // telling that reader "no module named `lending` is loaded" denies
    // something they can see on the canvas in front of them.
    if inspection.graph.modules.iter().any(|declared| declared.name == module) {
        return (
            StatusCode::NOT_FOUND,
            format!(
                "`{module}` is in the graph, but its file could not be read back. It was \
                 readable when the spec was ingested, so it has most likely been moved, \
                 renamed or deleted since."
            ),
        )
            .into_response();
    }
    no_such_module(&inspection, &module)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::panic, clippy::expect_used)]

    use axum::{
        Router,
        body::{Body, to_bytes},
    };
    use http::Request;
    use inspect_model::{Module, Node, NodeDetail, NodeKind, SpecGraph, graph::EnumDetail};
    use serde_json::Value;
    use tower::ServiceExt;

    use crate::{
        router,
        state::{AppState, Inspection, ModuleSource},
    };

    fn graph(values: &[&str]) -> SpecGraph {
        let mut graph = SpecGraph::new("v");
        graph.modules.push(Module {
            name: "catalogue".to_owned(),
            path: "specs/catalogue.allium".to_owned(),
            imports: Vec::new(),
            language_version: Some(3),
        });
        graph.modules.push(Module {
            name: "empty".to_owned(),
            path: "specs/empty.allium".to_owned(),
            imports: Vec::new(),
            language_version: Some(3),
        });
        let mut medium =
            Node::new("catalogue", NodeKind::Enum, "Medium").with(NodeDetail::Enum(EnumDetail {
                values: values.iter().map(|value| (*value).to_owned()).collect(),
            }));
        medium.prose.note = vec!["How a copy reaches a reader — in print or aloud.".to_owned()];
        graph.nodes.push(medium);
        graph
    }

    fn inspection(values: &[&str], text: &str) -> Inspection {
        Inspection::from_parts(
            graph(values),
            vec![ModuleSource {
                digest: String::new(),
                module: "catalogue".to_owned(),
                path: "specs/catalogue.allium".to_owned(),
                text: text.to_owned(),
            }],
        )
    }

    fn state() -> AppState {
        AppState::new(inspection(&["print"], "enum Medium { print }\n"))
    }

    struct Answer {
        status: http::StatusCode,
        cache: Option<String>,
        json: Value,
        text: String,
    }

    async fn get(app: Router, uri: &str) -> Answer {
        let response = app
            .oneshot(Request::builder().uri(uri).body(Body::empty()).expect("a request"))
            .await
            .expect("a response");
        let status = response.status();
        let cache = response
            .headers()
            .get(http::header::CACHE_CONTROL)
            .map(|value| value.to_str().expect("ASCII").to_owned());
        let bytes = to_bytes(response.into_body(), 1 << 20).await.expect("a body");
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let json = serde_json::from_str(&text).unwrap_or(Value::Null);
        Answer { status, cache, json, text }
    }

    #[tokio::test]
    async fn the_outline_route_carries_the_digest_of_the_current_inspection() {
        let state = state();
        let digest = state.get().digest.clone();
        let answer = get(router(state), "/api/spec/outline").await;
        assert_eq!(answer.status, http::StatusCode::OK);
        assert_eq!(answer.json["digest"], digest.as_str());
        assert_eq!(answer.json["nodes"][0]["summary"]["type"], "enum");
        assert_eq!(answer.json["nodes"][0].get("detail"), None, "no detail up front");
        assert_eq!(answer.json["nodes"][0].get("prose"), None, "no prose up front");
    }

    #[tokio::test]
    async fn a_module_detail_carries_the_same_digest_as_the_outline_it_belongs_to() {
        let state = state();
        let outline = get(router(state.clone()), "/api/spec/outline").await;
        let digest = outline.json["digest"].as_str().expect("a digest").to_owned();
        let answer =
            get(router(state), &format!("/api/spec/detail/catalogue?digest={digest}")).await;
        assert_eq!(answer.status, http::StatusCode::OK);
        assert_eq!(answer.json["digest"], digest.as_str());
        assert_eq!(answer.json["module"], "catalogue");
        assert_eq!(answer.json["constructs"][0]["detail"]["values"][0], "print");
        assert_eq!(
            answer.json["constructs"][0]["prose"]["note"][0],
            "How a copy reaches a reader — in print or aloud."
        );
    }

    #[tokio::test]
    async fn a_detail_without_a_digest_is_answered_for_curl() {
        let answer = get(router(state()), "/api/spec/detail/catalogue").await;
        assert_eq!(answer.status, http::StatusCode::OK);
        assert!(answer.json["digest"].is_string());
    }

    #[tokio::test]
    async fn a_detail_asked_for_at_an_old_digest_is_refused_with_the_current_one() {
        let state = state();
        let current = state.get().digest.clone();
        let answer = get(router(state), "/api/spec/detail/catalogue?digest=0000").await;
        assert_eq!(answer.status, http::StatusCode::CONFLICT);
        assert_eq!(answer.json["digest"], current.as_str());
        assert!(answer.json["message"].as_str().is_some_and(|m| m.contains("re-read")));
        assert_eq!(answer.cache.as_deref(), Some("no-store"));
    }

    #[tokio::test]
    async fn a_source_asked_for_at_an_old_digest_is_refused_with_the_current_one() {
        let state = state();
        let current = state.get().digest.clone();
        let answer = get(router(state.clone()), "/api/spec/source/catalogue?digest=0000").await;
        assert_eq!(answer.status, http::StatusCode::CONFLICT);
        assert_eq!(answer.json["digest"], current.as_str());

        let answer =
            get(router(state), &format!("/api/spec/source/catalogue?digest={current}")).await;
        assert_eq!(answer.status, http::StatusCode::OK);
        assert_eq!(answer.json["digest"], current.as_str());
        assert_eq!(answer.json["text"], "enum Medium { print }\n");
    }

    #[tokio::test]
    async fn the_digest_moves_when_the_spec_changes_and_holds_when_it_does_not() {
        let state = state();
        let first = state.get().digest.clone();
        state.replace(inspection(&["print"], "enum Medium { print }\n"));
        assert_eq!(state.get().digest, first, "the same spec read again");

        state.replace(inspection(&["print", "audio"], "enum Medium { print }\n"));
        let graph_moved = state.get().digest.clone();
        assert_ne!(graph_moved, first, "the graph changed");

        state.replace(inspection(&["print", "audio"], "enum Medium { print } \n"));
        assert_ne!(state.get().digest, graph_moved, "only the text changed");

        let refused =
            get(router(state), &format!("/api/spec/detail/catalogue?digest={first}")).await;
        assert_eq!(refused.status, http::StatusCode::CONFLICT);
    }

    #[tokio::test]
    async fn an_error_only_revision_holds_the_health_digest() {
        let state = state();
        let before = get(router(state.clone()), "/api/health").await;
        state.set_error(Some("expected '{'".to_owned()));
        let after = get(router(state), "/api/health").await;
        assert_ne!(after.json["revision"], before.json["revision"]);
        assert!(before.json["digest"].is_string());
        assert_eq!(after.json["digest"], before.json["digest"]);
    }

    #[tokio::test]
    async fn an_unknown_modules_detail_names_the_loaded_ones() {
        let answer = get(router(state()), "/api/spec/detail/nonesuch").await;
        assert_eq!(answer.status, http::StatusCode::NOT_FOUND);
        assert!(answer.text.contains("`nonesuch`"), "{}", answer.text);
        assert!(answer.text.contains("catalogue, empty"), "{}", answer.text);
    }

    #[tokio::test]
    async fn a_module_with_no_constructs_has_an_empty_detail() {
        let answer = get(router(state()), "/api/spec/detail/empty").await;
        assert_eq!(answer.status, http::StatusCode::OK);
        assert_eq!(answer.json["constructs"], Value::Array(Vec::new()));
    }

    #[tokio::test]
    async fn detail_outline_and_source_answers_are_not_cached() {
        for uri in ["/api/spec/outline", "/api/spec/detail/catalogue", "/api/spec/source/catalogue"]
        {
            let answer = get(router(state()), uri).await;
            assert_eq!(answer.status, http::StatusCode::OK, "{uri}");
            assert_eq!(answer.cache.as_deref(), Some("no-store"), "{uri}");
        }
    }

    #[tokio::test]
    async fn an_unknown_modules_source_names_the_loaded_ones() {
        let answer = get(
            router(AppState::new(Inspection::from_parts(SpecGraph::new("v"), vec![]))),
            "/api/spec/source/x",
        )
        .await;
        assert_eq!(answer.status, http::StatusCode::NOT_FOUND);
        assert!(answer.text.contains("Loaded modules: none"), "{}", answer.text);
    }
}
