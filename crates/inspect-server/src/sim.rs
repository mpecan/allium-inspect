//! The simulator's routes.
//!
//! Stateless by design: the browser holds the world and posts it back with each
//! event, and the server answers with the world that resulted. There are no
//! sessions to expire, nothing to clean up, two people can drive two
//! simulations of the same spec at once, and a whole run is a value the client
//! can keep, undo through, or put in a URL.
//!
//! The expression trees never cross the wire in either direction. They are an
//! order of magnitude larger than the graph and only this side evaluates them,
//! so what travels is a world in and a step out.
//!
//! What a setup holds is decided in `inspect_sim::setup`, which a published
//! page's browser engine calls too; this file only puts it on a route.

use axum::{Json, extract::State};
use inspect_sim::{StepOutcome, World, setup::Setup, step::step, world::Event};
use serde::Deserialize;

use crate::state::AppState;

/// What the browser posts to take a step.
#[derive(Debug, Deserialize)]
pub struct StepRequest {
    pub world: World,
    pub event: Event,
}

/// `POST /api/sim/step` — fire one trigger.
pub async fn take_step(
    State(state): State<AppState>,
    Json(request): Json<StepRequest>,
) -> Json<StepOutcome> {
    let inspection = state.get();
    Json(step(
        &inspection.graph,
        &inspection.program,
        inspection.sources_by_module(),
        &request.world,
        &request.event,
    ))
}

/// `GET /api/sim/setup` — a seeded world and what can be done to it.
pub async fn setup(State(state): State<AppState>) -> Json<Setup> {
    Json(inspect_sim::setup::setup(&state.get().graph))
}
