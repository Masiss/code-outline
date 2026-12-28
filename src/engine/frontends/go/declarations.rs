//! Go declaration-fact classification over the generated schema.

use crate::engine::facts::{DeclarationFactKind, DeclarationLowering};
use crate::engine::frontends::shared::decl_lowering::{
    SchemaDeclarationLowering, SchemaDeclarationRules,
};
use crate::engine::frontends::shared::decl_tokens::{
    header_before_body, signature_end, syntax_tokens,
};
use crate::engine::schema::LanguageSpec;
use crate::engine::tree::{GreenChild, GreenNode};

struct GoDeclarationRules;

static GO_DECLARATION_LOWERING: SchemaDeclarationLowering<GoDeclarationRules> =
    SchemaDeclarationLowering::new(GoDeclarationRules);

pub(crate) fn lowering() -> &'static dyn DeclarationLowering {
    &GO_DECLARATION_LOWERING
}

fn child_field_kind(spec: &LanguageSpec, node: &GreenNode, field: &str) -> Option<u16> {
    let field_id = spec.fields.iter().find(|f| f.name == field)?.id;
    for child in node.children.as_slice() {
        if let GreenChild::Node {
            field: child_field,
            node: child,
        } = child
            && *child_field == field_id
        {
            return Some(child.kind);
        }
    }
    None
}

impl SchemaDeclarationRules for GoDeclarationRules {
    fn classify(
        &self,
        spec: &LanguageSpec,
        _source: &str,
        node: &GreenNode,
        _base: u32,
    ) -> Option<DeclarationFactKind> {
        let kind = spec.node_name(node.kind)?;
        Some(match kind {
            "function_declaration" | "method_declaration" | "method_elem" => {
                DeclarationFactKind::Function
            }
            "type_spec" => {
                let type_kind =
                    child_field_kind(spec, node, "type").and_then(|id| spec.node_name(id));
                match type_kind {
                    Some("interface_type") => DeclarationFactKind::Interface,
                    Some("struct_type") => DeclarationFactKind::Class,
                    _ => DeclarationFactKind::Alias,
                }
            }
            "field_declaration" | "var_spec" | "const_spec" => DeclarationFactKind::Value,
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

    fn descend(&self, _spec: &LanguageSpec, node: &GreenNode) -> bool {
        // Unclassified wrapper/type containers are traversed; classified
        // function/value/alias nodes are never descended into, so function
        // bodies and expressions cannot leak local declarations.
        let _ = node;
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
