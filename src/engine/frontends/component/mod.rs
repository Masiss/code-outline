//! Mixed-language document frontends (Vue, Svelte) over shared region lexing,
//! embedded JS/TS routing, source mapping and recovery.

pub(crate) mod declarations;
pub(crate) mod lexer;
pub(crate) mod parser;
pub mod style;
mod style_lexer;
pub(crate) mod template;
mod template_validate;
pub mod tokens;

use crate::engine::schema::{LanguageSpec, NodeKindId};

pub const COMPONENT_DOCUMENT: NodeKindId = 1;
pub const COMPONENT_ERROR: NodeKindId = 2;
pub const COMPONENT_TEMPLATE_ELEMENT: NodeKindId = 3;
pub const COMPONENT_SCRIPT_ELEMENT: NodeKindId = 4;
pub const COMPONENT_STYLE_ELEMENT: NodeKindId = 5;

/// Per-component-language static configuration; all document machinery lives
/// in the shared module.
pub trait ComponentLanguage: Send + Sync + 'static {
    const ID: &'static str;
    const NAME: &'static str;
    /// True for Svelte's top-level markup chunks; false for Vue's explicit
    /// `<template>` blocks.
    const SVELTE: bool;
    const SPEC: &'static LanguageSpec;
    const ROOT_KIND: u16;
}

pub(crate) struct ComponentFrontend<K: ComponentLanguage> {
    marker: std::marker::PhantomData<fn() -> K>,
}

impl<K: ComponentLanguage> ComponentFrontend<K> {
    pub(crate) const fn new() -> Self {
        Self {
            marker: std::marker::PhantomData,
        }
    }
}
