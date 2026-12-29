//! Shared structural post-pass for generated brace-language bodies.
//!
//! The generated declaration grammars model function/method bodies as
//! balanced token groups. This pass upgrades common statement/expression
//! shapes into structured nodes for languages that opt in, while leaving
//! unsupported bodies byte-for-byte in their original grouped form.

use super::structural_parse::{Ast, FlatToken, StructuralParser};
use crate::engine::schema::{LanguageSpec, NodeFlags, NodeKindId, TokenFlags};
use crate::engine::tree::{GreenChild, GreenNode, GreenToken};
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
    Identifier,
    Number,
    String,
}

impl StructuralRole {
    const fn default_name(self) -> &'static str {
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
            Self::Identifier => "identifier",
            Self::Number => "number",
            Self::String => "string",
        }
    }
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
    fn kind_name(&self, role: StructuralRole) -> &'static str {
        role.default_name()
    }
}

#[derive(Clone, Copy)]
pub(crate) struct BraceStructuralLanguage {
    rust: bool,
}

pub(crate) static C_LANGUAGE: BraceStructuralLanguage = BraceStructuralLanguage { rust: false };
pub(crate) static CPP_LANGUAGE: BraceStructuralLanguage = BraceStructuralLanguage { rust: false };
pub(crate) static JAVA_LANGUAGE: BraceStructuralLanguage = BraceStructuralLanguage { rust: false };
pub(crate) static CSHARP_LANGUAGE: BraceStructuralLanguage =
    BraceStructuralLanguage { rust: false };
pub(crate) static RUST_LANGUAGE: BraceStructuralLanguage = BraceStructuralLanguage { rust: true };

impl StructuralLanguage for BraceStructuralLanguage {
    fn keyword(&self, text: &str) -> Option<StructuralKeyword> {
        let keyword = match text {
            "if" => StructuralKeyword::If,
            "else" => StructuralKeyword::Else,
            "while" => StructuralKeyword::While,
            "for" | "foreach" => StructuralKeyword::For,
            "return" => StructuralKeyword::Return,
            "break" => StructuralKeyword::Break,
            "continue" => StructuralKeyword::Continue,
            "do" => StructuralKeyword::Do,
            "switch" => StructuralKeyword::Switch,
            "try" => StructuralKeyword::Try,
            "throw" if !self.rust => StructuralKeyword::Throw,
            "match" if self.rust => StructuralKeyword::Match,
            "loop" if self.rust => StructuralKeyword::Loop,
            _ => return None,
        };
        Some(keyword)
    }

    fn parenthesized_control_headers(&self) -> bool {
        !self.rust
    }

    fn supports_ternary(&self) -> bool {
        !self.rust
    }

    fn kind_name(&self, role: StructuralRole) -> &'static str {
        if !self.rust {
            return role.default_name();
        }
        match role {
            StructuralRole::ParenthesizedExpression => "tuple_expression",
            StructuralRole::IfStatement => "if_expression",
            StructuralRole::WhileStatement => "while_expression",
            StructuralRole::ForStatement => "for_expression",
            StructuralRole::ReturnStatement => "return_expression",
            StructuralRole::ThrowStatement => "return_expression",
            StructuralRole::BreakStatement => "break_expression",
            StructuralRole::ContinueStatement => "continue_expression",
            StructuralRole::LocalDeclaration => "let_declaration",
            StructuralRole::MemberExpression => "field_expression",
            StructuralRole::ConditionalExpression => "if_expression",
            _ => role.default_name(),
        }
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
    pub identifier: NodeKindId,
    pub number: NodeKindId,
    pub string: NodeKindId,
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
            identifier: kind(StructuralRole::Identifier)?,
            number: kind(StructuralRole::Number)?,
            string: kind(StructuralRole::String)?,
        })
    }
}

pub(crate) fn transform_tree(
    source: &str,
    spec: &LanguageSpec,
    node: Arc<GreenNode>,
    base: u32,
    language: &dyn StructuralLanguage,
) -> Arc<GreenNode> {
    let Some(kinds) = StructuralKinds::resolve(spec, language) else {
        return node;
    };
    transform_node(source, &node, base, &kinds, language)
}

fn transform_node(
    source: &str,
    node: &Arc<GreenNode>,
    base: u32,
    kinds: &StructuralKinds,
    language: &dyn StructuralLanguage,
) -> Arc<GreenNode> {
    let mut children = Vec::with_capacity(node.children.len());
    let mut offset = base;
    let mut changed = false;
    for child in node.children.iter() {
        match child {
            GreenChild::Token(token) => {
                children.push(GreenChild::Token(*token));
                offset = offset.saturating_add(token.width);
            }
            GreenChild::Node { field, node: child } => {
                let transformed = transform_node(source, child, offset, kinds, language);
                if !Arc::ptr_eq(&transformed, child) {
                    changed = true;
                }
                let width = transformed.width;
                children.push(GreenChild::Node {
                    field: *field,
                    node: transformed,
                });
                offset = offset.saturating_add(width);
            }
        }
    }
    if node.kind == kinds.block
        && let Some(block_children) =
            transform_block_children(source, &children, base, kinds, language)
    {
        return Arc::new(GreenNode::new(
            node.kind,
            node.width,
            node.flags,
            block_children.into_boxed_slice(),
        ));
    }
    if changed {
        Arc::new(GreenNode::new(
            node.kind,
            node.width,
            node.flags,
            children.into_boxed_slice(),
        ))
    } else {
        Arc::clone(node)
    }
}

fn transform_block_children(
    source: &str,
    children: &[GreenChild],
    base: u32,
    kinds: &StructuralKinds,
    language: &dyn StructuralLanguage,
) -> Option<Vec<GreenChild>> {
    let mut flat = Vec::new();
    let mut offset = base;
    flatten_children(source, children, &mut offset, &mut flat);
    let syntax: Vec<usize> = flat
        .iter()
        .enumerate()
        .filter(|(_, token)| !token.flags.contains(TokenFlags::TRIVIA))
        .map(|(index, _)| index)
        .collect();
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
    let materialized = materialize_node(&ast, &flat)?;
    let GreenChild::Node { node, .. } = materialized else {
        return None;
    };
    if node.width != flat.iter().map(|token| token.width).sum::<u32>() {
        return None;
    }
    Some(node.children.to_vec())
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

pub(super) fn materialize_node(ast: &Ast, flat: &[FlatToken<'_>]) -> Option<GreenChild> {
    let mut children = Vec::new();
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
        children.push(materialize_node(child, flat)?);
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
        node: Arc::new(GreenNode::new(
            ast.kind,
            width,
            NodeFlags::NONE,
            children.into_boxed_slice(),
        )),
    })
}
