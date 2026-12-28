//! Go declaration-fact classification over the generated schema.

use crate::engine::facts::{DeclarationFact, DeclarationFactKind, DeclarationLowering};
use crate::engine::frontends::shared::decl_lowering::{
    SchemaDeclarationLowering, SchemaDeclarationRules,
};
use crate::engine::frontends::shared::decl_tokens::{
    header_before_body, signature_end, syntax_tokens, trim_range_end,
};
use crate::engine::schema::LanguageSpec;
use crate::engine::tree::{GreenChild, GreenNode};
use crate::span::Span;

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

    fn declaration_range_end(&self, source: &str, node: &GreenNode, base: u32) -> u32 {
        trim_range_end(source, base, base.saturating_add(node.width))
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
        let range_end = trim_range_end(source, base, base.saturating_add(node.width));
        Some(signature_end(header, range_end))
    }

    fn finalize_facts(&self, _spec: &LanguageSpec, source: &str, facts: &mut [DeclarationFact]) {
        for index in 0..facts.len() {
            if facts[index].kind != DeclarationFactKind::Function {
                continue;
            }
            let Some(receiver) = go_receiver_type(source, facts[index].signature) else {
                continue;
            };
            let Some(target) = facts.iter().enumerate().find_map(|(candidate, fact)| {
                if matches!(
                    fact.kind,
                    DeclarationFactKind::Class
                        | DeclarationFactKind::Interface
                        | DeclarationFactKind::Enum
                        | DeclarationFactKind::Module
                ) && span_text(source, fact.name) == Some(receiver.as_str())
                {
                    Some(candidate)
                } else {
                    None
                }
            }) else {
                continue;
            };
            if let Ok(target) = u32::try_from(target) {
                facts[index].parent = Some(target);
            }
        }
    }
}

fn span_text(source: &str, span: Span) -> Option<&str> {
    source.get(span.start as usize..span.end as usize)
}

fn go_receiver_type(source: &str, signature: Span) -> Option<String> {
    let text = span_text(source, signature)?;
    let rest = text.trim_start().strip_prefix("func")?.trim_start();
    let receiver = rest.strip_prefix('(')?;
    let end = receiver.find(')')?;
    let receiver = &receiver[..end];
    let receiver = receiver.split('[').next().unwrap_or(receiver);
    let mut parts = receiver.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'));
    let name = parts.rfind(|part| !part.is_empty())?;
    Some(name.to_owned())
}
