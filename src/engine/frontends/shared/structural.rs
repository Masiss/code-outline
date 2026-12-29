//! Shared structural post-pass for generated brace-language bodies.
//!
//! The generated declaration grammars model function/method bodies as
//! balanced token groups. This pass upgrades common statement/expression
//! shapes into structured nodes for languages that opt in, while leaving
//! unsupported bodies byte-for-byte in their original grouped form.

use super::structural_parse::{Ast, FlatToken, StructuralParser};
use crate::engine::budget::{ParseBudget, StructuralBlockKey};
use crate::engine::schema::{LanguageSpec, NodeFlags, NodeKindId, TokenFlags};
use crate::engine::tree::leaf_cache::LeafCache;
use crate::engine::tree::{GreenChild, GreenNode, GreenToken};
use crate::span::Span;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StructuralRole {
    Block,
    ParenthesizedExpression,
    ArrayExpression,
    IfStatement,
    WhileStatement,
    ForStatement,
    ReturnStatement,
    ThrowStatement,
    BreakStatement,
    ContinueStatement,
    ExpressionStatement,
    LocalDeclaration,
    BinaryExpression,
    AssignmentExpression,
    UnaryExpression,
    CallExpression,
    MemberExpression,
    IndexExpression,
    ConditionalExpression,
    CastExpression,
    GenericArguments,
    LambdaExpression,
    Identifier,
    Number,
    String,
    DoWhileStatement,
    SwitchStatement,
    CaseClause,
    TryStatement,
    CatchClause,
    LoopExpression,
    MatchExpression,
    MatchArm,
    MacroInvocation,
    TryExpression,
}

impl StructuralRole {
    pub(crate) const fn default_name(self) -> &'static str {
        match self {
            Self::Block => "block",
            Self::ParenthesizedExpression => "parenthesized_expression",
            Self::ArrayExpression => "array_expression",
            Self::IfStatement => "if_statement",
            Self::WhileStatement => "while_statement",
            Self::ForStatement => "for_statement",
            Self::ReturnStatement => "return_statement",
            Self::ThrowStatement => "throw_statement",
            Self::BreakStatement => "break_statement",
            Self::ContinueStatement => "continue_statement",
            Self::ExpressionStatement => "expression_statement",
            Self::LocalDeclaration => "local_declaration",
            Self::BinaryExpression => "binary_expression",
            Self::AssignmentExpression => "assignment_expression",
            Self::UnaryExpression => "unary_expression",
            Self::CallExpression => "call_expression",
            Self::MemberExpression => "member_expression",
            Self::IndexExpression => "index_expression",
            Self::ConditionalExpression => "conditional_expression",
            Self::CastExpression => "cast_expression",
            Self::GenericArguments => "generic_arguments",
            Self::LambdaExpression => "lambda_expression",
            Self::Identifier => "identifier",
            Self::Number => "number",
            Self::String => "string",
            Self::DoWhileStatement => "do_statement",
            Self::SwitchStatement => "switch_statement",
            Self::CaseClause => "case_clause",
            Self::TryStatement => "try_statement",
            Self::CatchClause => "catch_clause",
            Self::LoopExpression => "loop_expression",
            Self::MatchExpression => "match_expression",
            Self::MatchArm => "match_arm",
            Self::MacroInvocation => "macro_invocation",
            Self::TryExpression => "try_expression",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LambdaSyntax {
    None,
    Arrow(&'static str),
    CppCapture,
    RustClosure,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StructuralKeyword {
    If,
    Else,
    While,
    For,
    Return,
    Throw,
    Break,
    Continue,
    Do,
    Switch,
    Match,
    Loop,
    Try,
}

/// Language-owned syntax roles for the shared structural body parser. The
/// parser owns statement/expression shape; each language owns keyword and
/// schema-kind mapping.
pub(crate) trait StructuralLanguage: Send + Sync {
    fn keyword(&self, text: &str) -> Option<StructuralKeyword>;
    fn parenthesized_control_headers(&self) -> bool {
        true
    }
    fn supports_ternary(&self) -> bool {
        true
    }
    fn supports_prefix_cast(&self) -> bool {
        false
    }
    fn supports_generic_arguments(&self) -> bool {
        false
    }
    fn lambda_syntax(&self) -> LambdaSyntax {
        LambdaSyntax::None
    }
    fn kind_name(&self, role: StructuralRole) -> &'static str {
        role.default_name()
    }
    fn is_macro_invocation(&self, _token_kind: u16) -> bool {
        false
    }
    fn declaration_name_spans(
        &self,
        _spec: &LanguageSpec,
        _source: &str,
        _node: &GreenNode,
        _base: u32,
    ) -> Vec<Span> {
        Vec::new()
    }
}

#[derive(Clone, Copy)]
pub(super) struct StructuralKinds {
    pub block: NodeKindId,
    pub parenthesized: NodeKindId,
    pub array: NodeKindId,
    pub if_statement: NodeKindId,
    pub while_statement: NodeKindId,
    pub for_statement: NodeKindId,
    pub return_statement: NodeKindId,
    pub throw_statement: NodeKindId,
    pub break_statement: NodeKindId,
    pub continue_statement: NodeKindId,
    pub expression_statement: NodeKindId,
    pub local_declaration: NodeKindId,
    pub binary_expression: NodeKindId,
    pub assignment_expression: NodeKindId,
    pub unary_expression: NodeKindId,
    pub call_expression: NodeKindId,
    pub member_expression: NodeKindId,
    pub index_expression: NodeKindId,
    pub conditional_expression: NodeKindId,
    pub cast_expression: Option<NodeKindId>,
    pub generic_arguments: Option<NodeKindId>,
    pub lambda_expression: Option<NodeKindId>,
    pub identifier: NodeKindId,
    pub number: NodeKindId,
    pub string: NodeKindId,
    pub do_while_statement: Option<NodeKindId>,
    pub switch_statement: Option<NodeKindId>,
    pub case_clause: Option<NodeKindId>,
    pub try_statement: Option<NodeKindId>,
    pub catch_clause: Option<NodeKindId>,
    pub loop_expression: Option<NodeKindId>,
    pub match_expression: Option<NodeKindId>,
    pub match_arm: Option<NodeKindId>,
    pub macro_invocation: Option<NodeKindId>,
    pub try_expression: Option<NodeKindId>,
    pub name_field: u16,
}

fn lookup_kind(spec: &LanguageSpec, name: &str) -> Option<NodeKindId> {
    spec.node_kinds
        .iter()
        .find(|kind| kind.name == name)
        .map(|kind| kind.id)
}

impl StructuralKinds {
    pub(super) fn resolve(spec: &LanguageSpec, language: &dyn StructuralLanguage) -> Option<Self> {
        let kind = |role: StructuralRole| lookup_kind(spec, language.kind_name(role));
        let optional = |role: StructuralRole| lookup_kind(spec, language.kind_name(role));
        Some(Self {
            block: kind(StructuralRole::Block)?,
            parenthesized: kind(StructuralRole::ParenthesizedExpression)?,
            array: kind(StructuralRole::ArrayExpression)?,
            if_statement: kind(StructuralRole::IfStatement)?,
            while_statement: kind(StructuralRole::WhileStatement)?,
            for_statement: kind(StructuralRole::ForStatement)?,
            return_statement: kind(StructuralRole::ReturnStatement)?,
            throw_statement: kind(StructuralRole::ThrowStatement)?,
            break_statement: kind(StructuralRole::BreakStatement)?,
            continue_statement: kind(StructuralRole::ContinueStatement)?,
            expression_statement: kind(StructuralRole::ExpressionStatement)?,
            local_declaration: kind(StructuralRole::LocalDeclaration)?,
            binary_expression: kind(StructuralRole::BinaryExpression)?,
            assignment_expression: kind(StructuralRole::AssignmentExpression)?,
            unary_expression: kind(StructuralRole::UnaryExpression)?,
            call_expression: kind(StructuralRole::CallExpression)?,
            member_expression: kind(StructuralRole::MemberExpression)?,
            index_expression: kind(StructuralRole::IndexExpression)?,
            conditional_expression: kind(StructuralRole::ConditionalExpression)?,
            cast_expression: optional(StructuralRole::CastExpression),
            generic_arguments: optional(StructuralRole::GenericArguments),
            lambda_expression: optional(StructuralRole::LambdaExpression),
            identifier: kind(StructuralRole::Identifier)?,
            number: kind(StructuralRole::Number)?,
            string: kind(StructuralRole::String)?,
            do_while_statement: optional(StructuralRole::DoWhileStatement),
            switch_statement: optional(StructuralRole::SwitchStatement),
            case_clause: optional(StructuralRole::CaseClause),
            try_statement: optional(StructuralRole::TryStatement),
            catch_clause: optional(StructuralRole::CatchClause),
            loop_expression: optional(StructuralRole::LoopExpression),
            match_expression: optional(StructuralRole::MatchExpression),
            match_arm: optional(StructuralRole::MatchArm),
            macro_invocation: optional(StructuralRole::MacroInvocation),
            try_expression: optional(StructuralRole::TryExpression),
            name_field: spec
                .fields
                .iter()
                .find(|field| field.name == "name")
                .map_or(0, |field| field.id),
        })
    }
}

pub(crate) fn transform_tree(
    source: &str,
    spec: &LanguageSpec,
    node: Arc<GreenNode>,
    base: u32,
    language: &dyn StructuralLanguage,
    budget: &mut ParseBudget,
) -> Arc<GreenNode> {
    let Some(kinds) = StructuralKinds::resolve(spec, language) else {
        return node;
    };
    transform_node(source, spec, &node, base, &kinds, language, budget)
}

fn transform_node(
    source: &str,
    spec: &LanguageSpec,
    node: &Arc<GreenNode>,
    base: u32,
    kinds: &StructuralKinds,
    language: &dyn StructuralLanguage,
    budget: &mut ParseBudget,
) -> Arc<GreenNode> {
    if node.kind == kinds.block
        && let Some(block_children) =
            transform_block_children(source, spec, &node.children, base, kinds, language, budget)
    {
        return Arc::new(GreenNode::new(
            node.kind,
            node.width,
            node.flags,
            block_children,
        ));
    }
    let mut transformed_children: Option<Vec<GreenChild>> = None;
    let mut offset = base;
    for (index, child) in node.children.iter().enumerate() {
        match child {
            GreenChild::Token(token) => {
                if let Some(children) = transformed_children.as_mut() {
                    children.push(GreenChild::Token(*token));
                }
                offset = offset.saturating_add(token.width);
            }
            GreenChild::Node { field, node: child } => {
                let transformed =
                    transform_node(source, spec, child, offset, kinds, language, budget);
                if !Arc::ptr_eq(&transformed, child) && transformed_children.is_none() {
                    let mut children = Vec::with_capacity(node.children.len());
                    children.extend_from_slice(&node.children[..index]);
                    transformed_children = Some(children);
                }
                let width = transformed.width;
                if let Some(children) = transformed_children.as_mut() {
                    children.push(GreenChild::Node {
                        field: *field,
                        node: transformed,
                    });
                }
                offset = offset.saturating_add(width);
            }
        }
    }
    let name_spans = if kinds.name_field != 0 {
        language.declaration_name_spans(spec, source, node, base)
    } else {
        Vec::new()
    };
    if !name_spans.is_empty() {
        let current = transformed_children
            .as_deref()
            .unwrap_or(node.children.as_slice());
        if let Some(wrapped) = wrap_name_spans(
            current,
            base,
            &name_spans,
            kinds.identifier,
            kinds.name_field,
        ) {
            transformed_children = Some(wrapped);
        }
    }
    match transformed_children {
        Some(children) => Arc::new(GreenNode::new(node.kind, node.width, node.flags, children)),
        None => Arc::clone(node),
    }
}

fn child_width(child: &GreenChild) -> u32 {
    match child {
        GreenChild::Token(token) => token.width,
        GreenChild::Node { node, .. } => node.width,
    }
}

fn wrap_name_spans(
    children: &[GreenChild],
    base: u32,
    spans: &[Span],
    identifier_kind: NodeKindId,
    name_field: u16,
) -> Option<Vec<GreenChild>> {
    let mut out = Vec::with_capacity(children.len());
    let mut offset = base;
    let mut index = 0usize;
    while index < children.len() {
        let child = &children[index];
        let width = child_width(child);
        let end = offset.saturating_add(width);
        if let Some(span) = spans
            .iter()
            .find(|span| span.start == offset && span.end > span.start)
        {
            if let GreenChild::Node { node, .. } = child
                && node.kind == identifier_kind
                && span.end == end
            {
                out.push(child.clone());
                index += 1;
                offset = end;
                continue;
            }
            let mut grouped = Vec::new();
            let mut cursor = offset;
            let mut next = index;
            let mut complete = false;
            while next < children.len() && cursor < span.end {
                let part = &children[next];
                let part_width = child_width(part);
                grouped.push(part.clone());
                cursor = cursor.saturating_add(part_width);
                next += 1;
                if cursor == span.end {
                    complete = true;
                    break;
                }
                if cursor > span.end {
                    break;
                }
            }
            if complete {
                let node = Arc::new(GreenNode::new(
                    identifier_kind,
                    span.end.saturating_sub(span.start),
                    NodeFlags::NONE,
                    grouped,
                ));
                out.push(GreenChild::Node {
                    field: name_field,
                    node,
                });
                index = next;
                offset = cursor;
                continue;
            }
        }
        if let GreenChild::Node { field, node } = child {
            let inner: Vec<Span> = spans
                .iter()
                .filter(|span| {
                    span.start >= offset
                        && span.end <= end
                        && (span.start > offset || span.end < end)
                })
                .cloned()
                .collect();
            if !inner.is_empty() {
                let wrapped = wrap_name_spans(
                    node.children.as_slice(),
                    offset,
                    &inner,
                    identifier_kind,
                    name_field,
                )?;
                out.push(GreenChild::Node {
                    field: *field,
                    node: Arc::new(GreenNode::new(node.kind, node.width, node.flags, wrapped)),
                });
                index += 1;
                offset = end;
                continue;
            }
        }
        out.push(child.clone());
        index += 1;
        offset = end;
    }
    Some(out)
}

fn transform_block_children(
    source: &str,
    _spec: &LanguageSpec,
    children: &[GreenChild],
    base: u32,
    kinds: &StructuralKinds,
    language: &dyn StructuralLanguage,
    budget: &mut ParseBudget,
) -> Option<Vec<GreenChild>> {
    let width = children.iter().map(child_width).sum::<u32>();
    let start = base as usize;
    let end = start.checked_add(width as usize)?;
    let block_source = source.get(start..end)?;
    let mut first = 0xcbf2_9ce4_8422_2325u64;
    let mut second = 0x9e37_79b9_7f4a_7c15u64;
    for byte in block_source.as_bytes() {
        first ^= u64::from(*byte);
        first = first.wrapping_mul(0x0000_0100_0000_01b3);
        second = second
            .wrapping_mul(0x9e37_79b9_7f4a_7c15)
            .wrapping_add(u64::from(*byte));
    }
    let key = StructuralBlockKey {
        bytes: width,
        first,
        second,
    };
    if let Some(cached) = budget.structural_block_cache_get(&key) {
        return Some(cached);
    }
    let mut flat = Vec::with_capacity(children.len());
    let mut offset = base;
    flatten_children(source, children, &mut offset, &mut flat);
    let mut syntax = Vec::with_capacity(flat.len());
    for (index, token) in flat.iter().enumerate() {
        if !token.flags.contains(TokenFlags::TRIVIA) {
            syntax.push(index);
        }
    }
    if syntax.len() < 2 {
        return None;
    }
    if flat[syntax[0]].text != "{" || flat[*syntax.last()?].text != "}" {
        return None;
    }
    let parser = StructuralParser::new(source, &flat, &syntax, *kinds, language);
    let (ast, next) = parser.parse_block_at(0)?;
    if next != syntax.len() {
        return None;
    }
    let materialized = materialize_node(&ast, &flat, budget)?;
    let GreenChild::Node { node, .. } = materialized else {
        return None;
    };
    if node.width != flat.iter().map(|token| token.width).sum::<u32>() {
        return None;
    }
    let transformed = node.children.to_vec();
    budget.structural_block_cache_insert(key, transformed.clone());
    Some(transformed)
}

fn flatten_children<'a>(
    source: &'a str,
    children: &[GreenChild],
    offset: &mut u32,
    out: &mut Vec<FlatToken<'a>>,
) {
    for child in children {
        match child {
            GreenChild::Token(token) => {
                let start = *offset as usize;
                let end = start.saturating_add(token.width as usize);
                let text = source.get(start..end).unwrap_or("");
                out.push(FlatToken {
                    kind: token.kind,
                    width: token.width,
                    flags: token.flags,
                    text,
                });
                *offset = offset.saturating_add(token.width);
            }
            GreenChild::Node { node, .. } => {
                flatten_children(source, &node.children, offset, out);
            }
        }
    }
}

pub(super) fn materialize_node(
    ast: &Ast,
    flat: &[FlatToken<'_>],
    budget: &mut ParseBudget,
) -> Option<GreenChild> {
    if ast.children.is_empty() && ast.start_flat == ast.end_flat {
        let token = flat.get(ast.start_flat)?;
        let green_token = GreenToken::new(token.kind, token.width, token.flags);
        let key = LeafCache::key(ast.kind, NodeFlags::NONE, green_token);
        if let Some(existing) = budget.leaf_cache_mut().get(key) {
            budget.record_reused_leaf();
            return Some(GreenChild::Node {
                field: 0,
                node: existing,
            });
        }
        let node = Arc::new(GreenNode::new(
            ast.kind,
            token.width,
            NodeFlags::NONE,
            vec![GreenChild::Token(green_token)],
        ));
        budget.leaf_cache_mut().insert(key, Arc::clone(&node));
        return Some(GreenChild::Node { field: 0, node });
    }
    let mut children = Vec::with_capacity(ast.children.len().saturating_mul(2).saturating_add(1));
    let mut cursor = ast.start_flat;
    for child in &ast.children {
        if child.start_flat < cursor || child.end_flat >= flat.len() {
            return None;
        }
        for token in &flat[cursor..child.start_flat] {
            children.push(GreenChild::Token(GreenToken::new(
                token.kind,
                token.width,
                token.flags,
            )));
        }
        children.push(materialize_node(child, flat, budget)?);
        cursor = child.end_flat + 1;
    }
    let end = ast.end_flat.checked_add(1)?;
    if end > flat.len() || cursor > end {
        return None;
    }
    for token in &flat[cursor..end] {
        children.push(GreenChild::Token(GreenToken::new(
            token.kind,
            token.width,
            token.flags,
        )));
    }
    let width = children.iter().try_fold(0u32, |sum, child| match child {
        GreenChild::Token(token) => sum.checked_add(token.width),
        GreenChild::Node { node, .. } => sum.checked_add(node.width),
    })?;
    Some(GreenChild::Node {
        field: 0,
        node: Arc::new(GreenNode::new(ast.kind, width, NodeFlags::NONE, children)),
    })
}
