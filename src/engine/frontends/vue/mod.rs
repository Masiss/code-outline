//! Vue component document frontend: document structure plus embedded region
//! descriptors routed to the existing JavaScript/TypeScript frontends.

pub mod schema;

use crate::engine::frontend::Frontend;
use crate::engine::frontends::component::{ComponentFrontend, ComponentLanguage};
use crate::engine::schema::LanguageSpec;

pub struct VueLanguage;

impl ComponentLanguage for VueLanguage {
    const ID: &'static str = "vue";
    const NAME: &'static str = "Vue component";
    const SVELTE: bool = false;
    const SPEC: &'static LanguageSpec = &schema::SPEC;
    const ROOT_KIND: u16 = schema::VUE_DOCUMENT;
}

static FRONTEND: ComponentFrontend<VueLanguage> = ComponentFrontend::new();

#[must_use]
pub fn frontend() -> &'static dyn Frontend {
    &FRONTEND
}

#[must_use]
pub fn spec() -> &'static LanguageSpec {
    &schema::SPEC
}
