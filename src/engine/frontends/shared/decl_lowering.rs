//! Schema-driven declaration-fact lowering shared by generated frontends.
//!
//! Language modules supply a small classifier over schema node kinds; this
//! module owns name/signature/range extraction, nested declaration traversal
//! and neutral `DeclarationFact` assembly. Names come only from nodes marked
//! with the schema `name` field (never from positional identifier guesses).

use crate::engine::budget::ParseBudget;
use crate::engine::facts::{DeclarationFact, DeclarationFactKind, DeclarationLowering};
use crate::engine::schema::{LanguageSpec, NodeKindId};
use crate::engine::tree::{GreenChild, GreenNode};
use crate::span::Span;

/// Language-owned classification over the generated schema.
pub(crate) trait SchemaDeclarationRules: Send + Sync {
    /// Classify one node as a declaration fact, or `None` for a container or
    /// non-declaration node. `source` is available when kind classification
    /// depends on token text or child shape.
    fn classify(
        &self,
        spec: &LanguageSpec,
        source: &str,
        node: &GreenNode,
        base: u32,
    ) -> Option<DeclarationFactKind>;

    /// Whether traversal descends into a classified declaration's children.
    /// Function bodies are never descended into by the shared walker.
    fn descend_classified(&self, _kind: DeclarationFactKind) -> bool {
        false
    }

    /// Optional language-specific declaration range start (inclusive).
    /// Defaults to the node base; languages whose lexer treats leading item
    /// modifiers (for example Rust `pub`) as trivia override this so fact
    /// ranges/signatures still begin at the first modifier.
    fn declaration_range_start(
        &self,
        _spec: &LanguageSpec,
        _source: &str,
        _node: &GreenNode,
        base: u32,
    ) -> u32 {
        base
    }

    /// Optional language-specific declaration range end (exclusive). Defaults
    /// to the node end; languages whose item nodes retain trailing layout
    /// trivia override this to keep ranges equal to syntax ownership.
    fn declaration_range_end(&self, _source: &str, node: &GreenNode, base: u32) -> u32 {
        base.saturating_add(node.width)
    }

    /// Optional language-owned member facts for a classified declaration node
    /// whose members are represented as flattened body tokens (for example
    /// Rust struct fields or enum variants). Called immediately after the
    /// node's own fact(s) so facts remain in source order.
    fn member_facts(
        &self,
        _spec: &LanguageSpec,
        _source: &str,
        _node: &GreenNode,
        _base: u32,
        _parent: Option<u32>,
        _out: &mut Vec<DeclarationFact>,
    ) {
    }

    /// Optional language-owned cross-item fact finalization.
    fn finalize_facts(&self, _spec: &LanguageSpec, _source: &str, _facts: &mut [DeclarationFact]) {}

    /// Optional language-specific signature end (exclusive). Returning
    /// `None` keeps the shared body-field/range fallback.
    fn scope_signature_end(
        &self,
        _spec: &LanguageSpec,
        _source: &str,
        _node: &GreenNode,
        _base: u32,
    ) -> Option<u32> {
        None
    }

    /// Whether an unclassified container node should be traversed.
    fn descend(&self, _spec: &LanguageSpec, node: &GreenNode) -> bool {
        let _ = node;
        true
    }
}

pub(crate) struct SchemaDeclarationLowering<R: SchemaDeclarationRules> {
    rules: R,
}

impl<R: SchemaDeclarationRules> SchemaDeclarationLowering<R> {
    pub(crate) const fn new(rules: R) -> Self {
        Self { rules }
    }
}

impl<R: SchemaDeclarationRules> DeclarationLowering for SchemaDeclarationLowering<R> {
    fn item_declaration_facts(
        &self,
        spec: &LanguageSpec,
        source: &str,
        node: &GreenNode,
        base: u32,
        leading_documentation: Option<Span>,
        _budget: &mut ParseBudget,
    ) -> Option<Vec<DeclarationFact>> {
        let mut out = Vec::new();
        let mut doc = leading_documentation;
        walk(
            &self.rules,
            spec,
            source,
            node,
            base,
            None,
            &mut doc,
            &mut out,
        );
        Some(out)
    }

    fn finalize_facts(&self, spec: &LanguageSpec, source: &str, facts: &mut [DeclarationFact]) {
        self.rules.finalize_facts(spec, source, facts);
    }
}

fn field_id(spec: &LanguageSpec, name: &str) -> Option<u16> {
    spec.fields
        .iter()
        .find(|field| field.name == name)
        .map(|field| field.id)
}

fn node_id(spec: &LanguageSpec, name: &str) -> Option<NodeKindId> {
    spec.node_kinds
        .iter()
        .find(|kind| kind.name == name)
        .map(|kind| kind.id)
}

fn identifier_spans(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    out: &mut Vec<Span>,
) {
    let identifier = node_id(spec, "identifier");
    if Some(node.kind) == identifier && node.width > 0 {
        out.push(Span::new(base, base.saturating_add(node.width)));
        return;
    }
    let _ = source;
    let mut offset = base;
    for child in node.children.as_slice() {
        match child {
            GreenChild::Token(token) => offset = offset.saturating_add(token.width),
            GreenChild::Node { node: child, .. } => {
                identifier_spans(spec, source, child, offset, out);
                offset = offset.saturating_add(child.width);
            }
        }
    }
}

fn name_spans(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    name_field: u16,
) -> Vec<Span> {
    let mut out = Vec::new();
    let mut offset = base;
    for child in node.children.as_slice() {
        match child {
            GreenChild::Token(token) => offset = offset.saturating_add(token.width),
            GreenChild::Node { field, node: child } => {
                if *field == name_field {
                    identifier_spans(spec, source, child, offset, &mut out);
                }
                offset = offset.saturating_add(child.width);
            }
        }
    }
    out
}

fn body_start(node: &GreenNode, base: u32, body_field: Option<u16>) -> Option<u32> {
    let body_field = body_field?;
    let mut offset = base;
    for child in node.children.as_slice() {
        if let GreenChild::Node { field, .. } = child
            && *field == body_field
        {
            return Some(offset);
        }
        offset = offset.saturating_add(child.width());
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn walk<R: SchemaDeclarationRules>(
    rules: &R,
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    parent: Option<u32>,
    pending_doc: &mut Option<Span>,
    out: &mut Vec<DeclarationFact>,
) {
    let name_field = field_id(spec, "name").unwrap_or(0);
    let body_field = field_id(spec, "body");
    if let Some(kind) = rules.classify(spec, source, node, base) {
        let names = name_spans(spec, source, node, base, name_field);
        let range_start = rules.declaration_range_start(spec, source, node, base);
        let range = Span::new(range_start, rules.declaration_range_end(source, node, base));
        let opens_scope = matches!(
            kind,
            DeclarationFactKind::Function
                | DeclarationFactKind::Class
                | DeclarationFactKind::Interface
                | DeclarationFactKind::Enum
                | DeclarationFactKind::Module
        );
        let signature_end = if matches!(
            kind,
            DeclarationFactKind::Function
                | DeclarationFactKind::Class
                | DeclarationFactKind::Interface
                | DeclarationFactKind::Enum
                | DeclarationFactKind::Module
        ) {
            rules
                .scope_signature_end(spec, source, node, base)
                .or_else(|| body_start(node, base, body_field))
                .unwrap_or(range.end)
        } else {
            range.end
        };
        let mut first_index = None;
        let had_names = !names.is_empty();
        for (position, name) in names.into_iter().enumerate() {
            let index = u32::try_from(out.len()).ok();
            if first_index.is_none() {
                first_index = index;
            }
            out.push(DeclarationFact {
                kind,
                name,
                range,
                signature: Span::new(range_start, signature_end),
                parent,
                opens_scope,
                documentation: if position == 0 { *pending_doc } else { None },
            });
        }
        if had_names {
            *pending_doc = None;
        }
        let container_parent = first_index.or(parent);
        rules.member_facts(spec, source, node, base, container_parent, out);
        if rules.descend_classified(kind) {
            walk_children(
                rules,
                spec,
                source,
                node,
                base,
                container_parent,
                pending_doc,
                out,
            );
        }
        return;
    }
    if rules.descend(spec, node) {
        walk_children(rules, spec, source, node, base, parent, pending_doc, out);
    }
}

#[allow(clippy::too_many_arguments)]
fn walk_children<R: SchemaDeclarationRules>(
    rules: &R,
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    parent: Option<u32>,
    pending_doc: &mut Option<Span>,
    out: &mut Vec<DeclarationFact>,
) {
    let mut offset = base;
    for child in node.children.as_slice() {
        match child {
            GreenChild::Token(token) => offset = offset.saturating_add(token.width),
            GreenChild::Node { node: child, .. } => {
                walk(rules, spec, source, child, offset, parent, pending_doc, out);
                offset = offset.saturating_add(child.width);
            }
        }
    }
}
