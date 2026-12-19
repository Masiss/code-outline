//! Bounded syntactic declaration facts derived from a validated green tree.
//! These are syntax-level facts, not a semantic binding/type/CFG engine.

use crate::engine::schema::LanguageSpec;
use crate::engine::tree::{CoreTree, WalkItem};
use crate::span::Span;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyntaxFact {
    pub role: &'static str,
    pub node_kind: u16,
    pub span: Span,
    pub name: Option<String>,
    pub name_span: Option<Span>,
}

const FACT_ROLES: &[(&str, &str)] = &[
    ("function_declaration", "function"),
    ("function_definition", "function"),
    ("method_definition", "method"),
    ("class_declaration", "class"),
    ("class_definition", "class"),
    ("variable_declaration", "variable"),
    ("interface_declaration", "interface"),
    ("type_alias_declaration", "alias"),
    ("enum_declaration", "enum"),
    ("namespace_declaration", "namespace"),
    ("import_statement", "import"),
    ("import_from_statement", "import"),
    ("export_statement", "export"),
];

/// Extract deterministic source-ordered declaration facts from `tree`.
/// Names come from the first descendant identifier node; when a declaration
/// has no identifier (for example Python imports) the name stays `None`.
#[must_use]
pub fn extract_syntax_facts(spec: &LanguageSpec, source: &str, tree: &CoreTree) -> Vec<SyntaxFact> {
    let mut facts = Vec::new();
    for item in tree.walk() {
        let WalkItem::Node {
            node, span, kind, ..
        } = item
        else {
            continue;
        };
        let Some(role) = FACT_ROLES
            .iter()
            .find(|(name, _)| *name == spec.node_name(kind).unwrap_or(""))
            .map(|(_, role)| *role)
        else {
            continue;
        };
        let mut name = None;
        let mut name_span = None;
        for descendant in crate::engine::tree::Walk::new(node) {
            if let WalkItem::Node {
                span: child_span,
                kind: child_kind,
                ..
            } = descendant
                && spec.node_name(child_kind) == Some("identifier")
            {
                let absolute = Span::new(
                    span.start.saturating_add(child_span.start),
                    span.start.saturating_add(child_span.end),
                );
                let text = source
                    .get(absolute.start as usize..absolute.end as usize)
                    .unwrap_or("")
                    .to_owned();
                if !text.is_empty() {
                    name = Some(text);
                    name_span = Some(absolute);
                    break;
                }
            }
        }
        facts.push(SyntaxFact {
            role,
            node_kind: kind,
            span,
            name,
            name_span,
        });
    }
    facts
}
