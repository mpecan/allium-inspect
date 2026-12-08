//! The engine as JavaScript sees it: [`crate::text`], with its errors turned
//! into JavaScript ones. Nothing else belongs here — this file compiles only
//! for wasm32, so no native test reaches it, and `.cargo/mutants.toml` leaves
//! it out for that reason.

use wasm_bindgen::prelude::{JsError, wasm_bindgen};

use crate::{Engine, text};

/// [`Engine`], held by the page.
#[wasm_bindgen]
pub struct PageEngine(Engine);

fn thrown(error: String) -> JsError {
    JsError::new(&error)
}

#[wasm_bindgen]
impl PageEngine {
    /// [`text::read`].
    ///
    /// # Errors
    ///
    /// As [`text::read`].
    #[wasm_bindgen(constructor)]
    pub fn new(bundle: &str) -> Result<PageEngine, JsError> {
        text::read(bundle).map(PageEngine).map_err(thrown)
    }

    /// [`text::setup`].
    ///
    /// # Errors
    ///
    /// As [`text::setup`].
    pub fn setup(&self) -> Result<String, JsError> {
        text::setup(&self.0).map_err(thrown)
    }

    /// [`text::step`].
    ///
    /// # Errors
    ///
    /// As [`text::step`].
    pub fn step(&self, request: &str) -> Result<String, JsError> {
        text::step(&self.0, request).map_err(thrown)
    }

    /// [`text::symbols`].
    ///
    /// # Errors
    ///
    /// As [`text::symbols`].
    pub fn symbols(
        &self,
        query: &str,
        scope: Option<String>,
        limit: Option<u32>,
    ) -> Result<String, JsError> {
        text::symbols(&self.0, query, scope.as_deref(), limit).map_err(thrown)
    }
}
