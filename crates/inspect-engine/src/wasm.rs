//! The engine as JavaScript sees it.
//!
//! Everything crosses as JSON text, in the shapes the server's routes answer
//! with, so the browser's static fetcher hands each one back as the body of the
//! response it stands in for and the rest of the interface cannot tell.

use wasm_bindgen::prelude::{JsError, wasm_bindgen};

use crate::{Bundle, Engine};

/// [`Engine`], held by the page.
#[wasm_bindgen]
pub struct PageEngine(Engine);

fn json<T: serde::Serialize>(value: &T) -> Result<String, JsError> {
    serde_json::to_string(value).map_err(|error| JsError::new(&error.to_string()))
}

#[wasm_bindgen]
impl PageEngine {
    /// Read the bundle a page ships, as JSON text.
    ///
    /// # Errors
    ///
    /// When the bundle is not JSON of that shape, or the spec in it cannot be
    /// read.
    #[wasm_bindgen(constructor)]
    pub fn new(bundle: &str) -> Result<PageEngine, JsError> {
        let bundle: Bundle =
            serde_json::from_str(bundle).map_err(|error| JsError::new(&error.to_string()))?;
        Engine::read(bundle).map(PageEngine).map_err(|error| JsError::new(&error))
    }

    /// `/api/sim/setup`.
    ///
    /// # Errors
    ///
    /// Only if the answer cannot be written as JSON.
    pub fn setup(&self) -> Result<String, JsError> {
        json(&self.0.setup())
    }

    /// `/api/sim/step`, from the body the browser would have posted.
    ///
    /// # Errors
    ///
    /// When the body is not a world and an event.
    pub fn step(&self, request: &str) -> Result<String, JsError> {
        #[derive(serde::Deserialize)]
        struct Request {
            world: inspect_sim::World,
            event: inspect_sim::world::Event,
        }
        let request: Request =
            serde_json::from_str(request).map_err(|error| JsError::new(&error.to_string()))?;
        json(&self.0.step(&request.world, &request.event))
    }

    /// `/api/symbols`.
    ///
    /// # Errors
    ///
    /// For a scope other than `all` or `text`.
    pub fn symbols(
        &self,
        query: &str,
        scope: Option<String>,
        limit: Option<u32>,
    ) -> Result<String, JsError> {
        let found = self
            .0
            .symbols(query, scope.as_deref(), limit.map(|limit| limit as usize))
            .map_err(|error| JsError::new(&error))?;
        json(&found)
    }
}
