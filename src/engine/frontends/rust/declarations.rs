//! Rust declaration-fact classification over the generated schema.

use crate::engine::facts::{DeclarationFactKind, DeclarationLowering};
use crate::engine::frontends::shared::decl_lowering::{
    SchemaDeclarationLowering, SchemaDeclarationRules,
};
use crate::engine::frontends::shared::decl_tokens::{
    header_before_body, signature_end, syntax_tokens,
};
use crate::engine::schema::LanguageSpec;
use crate::engine::tree::GreenNode;

struct RustDeclarationRules;

static RUST_DECLARATION_LOWERING: SchemaDeclarationLowering<RustDeclarationRules> =
    SchemaDeclarationLowering::new(RustDeclarationRules);

pub(crate) fn lowering() -> &'static dyn DeclarationLowering {
    &RUST_DECLARATION_LOWERING
}

impl SchemaDeclarationRules for RustDeclarationRules {
    fn classify(
        &self,
        spec: &LanguageSpec,
        _source: &str,
        node: &GreenNode,
        _base: u32,
    ) -> Option<DeclarationFactKind> {
        let kind = spec.node_name(node.kind)?;
        Some(match kind {
            "function_item" | "function_signature" => DeclarationFactKind::Function,
            "struct_item" => DeclarationFactKind::Class,
            "enum_item" => DeclarationFactKind::Enum,
            "trait_item" => DeclarationFactKind::Interface,
            "type_item" => DeclarationFactKind::Alias,
            "const_item" | "static_item" => DeclarationFactKind::Value,
            "mod_item" => DeclarationFactKind::Module,
            _ => return None,
        })
    }

    fn descend_classified(&self, kind: DeclarationFactKind) -> bool {
        matches!(
            kind,
            DeclarationFactKind::Class
                | DeclarationFactKind::Interface
                | DeclarationFactKind::Enum
                | DeclarationFactKind::Module
        )
    }

    fn descend(&self, _spec: &LanguageSpec, _node: &GreenNode) -> bool {
        true
    }

    fn scope_signature_end(
        &self,
        spec: &LanguageSpec,
        source: &str,
        node: &GreenNode,
        base: u32,
    ) -> Option<u32> {
        let tokens = syntax_tokens(spec, source, node, base);
        let header = header_before_body(&tokens);
        Some(signature_end(header, base.saturating_add(node.width)))
    }
}
