//! Svelte component document frontend: document structure plus embedded region
//! descriptors routed to the existing JavaScript/TypeScript frontends.

pub mod schema;

use crate::engine::frontend::Frontend;
use crate::engine::frontends::component::{ComponentFrontend, ComponentLanguage};
use crate::engine::schema::LanguageSpec;

pub struct SvelteLanguage;

impl ComponentLanguage for SvelteLanguage {
    const ID: &'static str = "svelte";
    const NAME: &'static str = "Svelte component";
    const SVELTE: bool = true;
    const SPEC: &'static LanguageSpec = &schema::SPEC;
    const ROOT_KIND: u16 = schema::SVELTE_DOCUMENT;
}

static FRONTEND: ComponentFrontend<SvelteLanguage> = ComponentFrontend::new();

#[must_use]
pub fn frontend() -> &'static dyn Frontend {
    &FRONTEND
}

#[must_use]
pub fn spec() -> &'static LanguageSpec {
    &schema::SPEC
}
