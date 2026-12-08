//! The engine as JSON text in and out, which is how the page talks to it.
//!
//! Everything crosses in the shapes the server's routes answer with, so the
//! browser's static fetcher hands each answer back as the body of the response
//! it stands in for, and the rest of the interface cannot tell. Kept apart
//! from the WebAssembly glue so that it compiles, and is tested, natively: the
//! glue only turns a `String` error into a JavaScript one.

use inspect_sim::{World, world::Event};
use serde::{Deserialize, Serialize};

use crate::{Bundle, Engine};

fn json<T: Serialize>(value: &T) -> Result<String, String> {
    serde_json::to_string(value).map_err(|error| error.to_string())
}

/// Read the bundle a page ships, as JSON text.
///
/// # Errors
///
/// When the text is not a bundle, or the spec in it cannot be read.
pub fn read(bundle: &str) -> Result<Engine, String> {
    let bundle: Bundle = serde_json::from_str(bundle)
        .map_err(|error| format!("the page's engine.json is not a bundle: {error}"))?;
    Engine::read(bundle)
}

/// `/api/sim/setup`.
///
/// # Errors
///
/// Only if the answer cannot be written as JSON.
pub fn setup(engine: &Engine) -> Result<String, String> {
    json(&engine.setup())
}

/// `/api/sim/step`, from the body the browser would have posted.
///
/// # Errors
///
/// When the body is not a world and an event.
pub fn step(engine: &Engine, request: &str) -> Result<String, String> {
    #[derive(Deserialize)]
    struct Request {
        world: World,
        event: Event,
    }
    let request: Request = serde_json::from_str(request)
        .map_err(|error| format!("a step needs a world and an event: {error}"))?;
    json(&engine.step(&request.world, &request.event))
}

/// `/api/symbols`.
///
/// # Errors
///
/// For a scope other than `all` or `text`.
pub fn symbols(
    engine: &Engine,
    query: &str,
    scope: Option<&str>,
    limit: Option<u32>,
) -> Result<String, String> {
    let limit = limit.map(|limit| usize::try_from(limit).unwrap_or(usize::MAX));
    json(&engine.symbols(query, scope, limit)?)
}
