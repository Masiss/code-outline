//! Textual structural query language and bounded execution engine.
//!
//! This layer compiles S-expression source against a `LanguageSpec` into
//! schema-resolved IDs, then performs read-only, deterministic matching over
//! the immutable lossless tree. It complements the typed `query::Pattern` API
//! without changing that API's semantics.

mod parse;
mod predicates;

use predicates::evaluate_predicates;

use crate::engine::query::{Capture, CaptureKind};
use crate::engine::schema::{FieldId, LanguageSpec, NodeKindId, TokenKindId};
use crate::engine::tree::{CoreTree, GreenChild, GreenNode, WalkItem};
use crate::span::Span;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QueryCompileError {
    pub offset: usize,
    pub message: String,
}

impl QueryCompileError {
    fn at(offset: usize, message: impl Into<String>) -> Self {
        Self {
            offset,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for QueryCompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "query error at byte {}: {}", self.offset, self.message)
    }
}

impl std::error::Error for QueryCompileError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum QueryError {
    Compile(QueryCompileError),
    LimitExceeded(&'static str),
}

impl std::fmt::Display for QueryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Compile(error) => error.fmt(f),
            Self::LimitExceeded(reason) => write!(f, "query limit exceeded: {reason}"),
        }
    }
}

impl std::error::Error for QueryError {}

impl From<QueryCompileError> for QueryError {
    fn from(value: QueryCompileError) -> Self {
        Self::Compile(value)
    }
}

/// Deterministic execution limits. `max_steps` bounds total matcher/traversal
/// work for the request and `max_captures` bounds returned/candidate captures.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QueryLimits {
    pub max_steps: u64,
    pub max_captures: usize,
}

impl Default for QueryLimits {
    fn default() -> Self {
        Self {
            max_steps: 1_000_000,
            max_captures: 65_536,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Quantifier {
    One,
    Optional,
    ZeroOrMore,
    OneOrMore,
}

impl Quantifier {
    fn bounds(self, remaining: usize) -> (usize, usize) {
        match self {
            Self::One => (1, 1),
            Self::Optional => (0, 1),
            Self::ZeroOrMore => (0, remaining),
            Self::OneOrMore => (1, remaining),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompiledQuery {
    roots: Vec<Elem>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Elem {
    field: Option<FieldId>,
    captures: Vec<String>,
    quantifier: Quantifier,
    atom: Atom,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum Atom {
    Node(NodePattern),
    Token(TokenPattern),
    Text(String),
    Any,
    Alt(Vec<Elem>),
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct NodePattern {
    kind: Option<NodeKindId>,
    children: Vec<Elem>,
    predicates: Vec<Predicate>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct TokenPattern {
    kind: TokenKindId,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Predicate {
    kind: PredicateKind,
    args: Vec<PredArg>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PredicateKind {
    Eq,
    NotEq,
    StartsWith,
    EndsWith,
    Contains,
    NotContains,
    AnyOf,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum PredArg {
    Capture(String),
    Text(String),
}

impl CompiledQuery {
    pub fn compile(spec: &LanguageSpec, source: &str) -> Result<Self, QueryCompileError> {
        parse::compile(spec, source)
    }

    pub fn execute(
        &self,
        tree: &CoreTree,
        source: &str,
        range: Option<Span>,
        limits: QueryLimits,
    ) -> Result<Vec<Capture>, QueryError> {
        let mut output = Vec::new();
        let mut state = MatchState::new(source, limits);
        match range {
            Some(range) => self.execute_items(
                tree.walk_range(range),
                &mut state,
                &mut output,
                limits.max_captures,
            )?,
            None => {
                self.execute_items(tree.walk(), &mut state, &mut output, limits.max_captures)?
            }
        }
        Ok(output)
    }

    fn execute_items<'a>(
        &self,
        items: impl Iterator<Item = WalkItem<'a>>,
        state: &mut MatchState<'a>,
        output: &mut Vec<Capture>,
        max_captures: usize,
    ) -> Result<(), QueryError> {
        for item in items {
            for root in &self.roots {
                let matched = match_elem_item(root, item, state)?;
                if matched {
                    state.finish(output, max_captures)?;
                }
            }
        }
        Ok(())
    }
}

struct MatchState<'a> {
    source: &'a str,
    captures: Vec<Capture>,
    steps: u64,
    limits: QueryLimits,
}

impl<'a> MatchState<'a> {
    fn new(source: &'a str, limits: QueryLimits) -> Self {
        Self {
            source,
            captures: Vec::new(),
            steps: 0,
            limits,
        }
    }

    fn tick(&mut self) -> Result<(), QueryError> {
        self.steps = self.steps.saturating_add(1);
        if self.steps > self.limits.max_steps {
            Err(QueryError::LimitExceeded("step budget"))
        } else {
            Ok(())
        }
    }

    fn checkpoint(&self) -> usize {
        self.captures.len()
    }

    fn rollback(&mut self, checkpoint: usize) {
        self.captures.truncate(checkpoint);
    }

    fn finish(&mut self, output: &mut Vec<Capture>, max_captures: usize) -> Result<(), QueryError> {
        if output.len().saturating_add(self.captures.len()) > max_captures {
            return Err(QueryError::LimitExceeded("capture budget"));
        }
        output.append(&mut self.captures);
        Ok(())
    }

    fn push_capture(
        &mut self,
        name: &str,
        span: Span,
        kind: CaptureKind,
    ) -> Result<(), QueryError> {
        if self.captures.len() >= self.limits.max_captures {
            return Err(QueryError::LimitExceeded("capture budget"));
        }
        self.captures.push(Capture {
            name: name.to_owned(),
            span,
            kind,
        });
        Ok(())
    }

    fn text(&self, span: Span) -> Option<&'a str> {
        let start = usize::try_from(span.start).ok()?;
        let end = usize::try_from(span.end).ok()?;
        self.source.get(start..end)
    }

    pub(super) fn capture_values(&self, name: &str) -> Vec<&'a str> {
        self.captures
            .iter()
            .filter(|capture| capture.name == name)
            .filter_map(|capture| self.text(capture.span))
            .collect()
    }
}

fn item_kind(item: WalkItem<'_>) -> CaptureKind {
    match item {
        WalkItem::Node { kind, .. } => CaptureKind::Node(kind),
        WalkItem::Token { kind, .. } => CaptureKind::Token(kind),
    }
}

fn item_field(item: WalkItem<'_>) -> FieldId {
    match item {
        WalkItem::Node { field, .. } | WalkItem::Token { field, .. } => field,
    }
}

fn match_elem_item(
    elem: &Elem,
    item: WalkItem<'_>,
    state: &mut MatchState<'_>,
) -> Result<bool, QueryError> {
    state.tick()?;
    if let Some(required_field) = elem.field
        && item_field(item) != required_field
    {
        return Ok(false);
    }
    let checkpoint = state.checkpoint();
    let span = item.span();
    let kind = item_kind(item);
    for capture in &elem.captures {
        state.push_capture(capture, span, kind)?;
    }
    let matched = match &elem.atom {
        Atom::Any => true,
        Atom::Text(text) => match item {
            WalkItem::Token { .. } => state.text(span) == Some(text.as_str()),
            WalkItem::Node { .. } => false,
        },
        Atom::Token(pattern) => match item {
            WalkItem::Token { kind, .. } => kind == pattern.kind,
            WalkItem::Node { .. } => false,
        },
        Atom::Node(pattern) => match item {
            WalkItem::Node { node, span, .. } => match_node(pattern, node, span, state)?,
            WalkItem::Token { .. } => false,
        },
        Atom::Alt(alternatives) => {
            let mut matched = false;
            for alternative in alternatives {
                let alt_checkpoint = state.checkpoint();
                if match_elem_item(alternative, item, state)? {
                    matched = true;
                    break;
                }
                state.rollback(alt_checkpoint);
            }
            matched
        }
    };
    if matched {
        Ok(true)
    } else {
        state.rollback(checkpoint);
        Ok(false)
    }
}

fn match_node(
    pattern: &NodePattern,
    node: &GreenNode,
    span: Span,
    state: &mut MatchState<'_>,
) -> Result<bool, QueryError> {
    state.tick()?;
    if let Some(kind) = pattern.kind
        && kind != node.kind
    {
        return Ok(false);
    }
    let checkpoint = state.checkpoint();
    if !match_children(&pattern.children, &node.children, span.start, state)? {
        state.rollback(checkpoint);
        return Ok(false);
    }
    if !evaluate_predicates(&pattern.predicates, state)? {
        state.rollback(checkpoint);
        return Ok(false);
    }
    Ok(true)
}

#[derive(Clone, Copy)]
struct ChildSlice<'a> {
    children: &'a [GreenChild],
    offsets: &'a [u32],
}

struct RepeatSpec<'a> {
    pattern: &'a Elem,
    min: usize,
    max: usize,
}

fn match_children(
    patterns: &[Elem],
    children: &[GreenChild],
    base: u32,
    state: &mut MatchState<'_>,
) -> Result<bool, QueryError> {
    if patterns.is_empty() {
        return Ok(true);
    }
    let mut offsets = Vec::with_capacity(children.len());
    let mut offset = base;
    for child in children {
        offsets.push(offset);
        offset = offset.saturating_add(child.width());
    }
    let context = ChildSlice {
        children,
        offsets: &offsets,
    };
    match_sequence(patterns, 0, context, 0, state)
}

fn match_sequence(
    patterns: &[Elem],
    pattern_index: usize,
    context: ChildSlice<'_>,
    child_start: usize,
    state: &mut MatchState<'_>,
) -> Result<bool, QueryError> {
    if pattern_index == patterns.len() {
        return Ok(true);
    }
    let pattern = &patterns[pattern_index];
    let remaining = context.children.len().saturating_sub(child_start);
    let (min, max) = pattern.quantifier.bounds(remaining);
    let spec = RepeatSpec { pattern, min, max };
    repeat_choices(&spec, context, child_start, state, |state, next_child| {
        match_sequence(patterns, pattern_index + 1, context, next_child, state)
    })
}

fn repeat_choices<F>(
    spec: &RepeatSpec<'_>,
    context: ChildSlice<'_>,
    child_index: usize,
    state: &mut MatchState<'_>,
    mut rest: F,
) -> Result<bool, QueryError>
where
    F: FnMut(&mut MatchState<'_>, usize) -> Result<bool, QueryError>,
{
    fn choose<F>(
        spec: &RepeatSpec<'_>,
        count: usize,
        context: ChildSlice<'_>,
        next_index: usize,
        state: &mut MatchState<'_>,
        rest: &mut F,
    ) -> Result<bool, QueryError>
    where
        F: FnMut(&mut MatchState<'_>, usize) -> Result<bool, QueryError>,
    {
        state.tick()?;
        if count < spec.max {
            for index in next_index..context.children.len() {
                let checkpoint = state.checkpoint();
                let child = &context.children[index];
                let span = Span::new(
                    context.offsets[index],
                    context.offsets[index].saturating_add(child.width()),
                );
                let matched =
                    match_child(spec.pattern, child, span, context.offsets[index], state)?;
                if matched && choose(spec, count + 1, context, index + 1, state, rest)? {
                    return Ok(true);
                }
                state.rollback(checkpoint);
            }
        }
        if count >= spec.min {
            let checkpoint = state.checkpoint();
            if rest(state, next_index)? {
                return Ok(true);
            }
            state.rollback(checkpoint);
        }
        Ok(false)
    }
    choose(spec, 0, context, child_index, state, &mut rest)
}

fn match_child(
    pattern: &Elem,
    child: &GreenChild,
    span: Span,
    _offset: u32,
    state: &mut MatchState<'_>,
) -> Result<bool, QueryError> {
    // Build a synthetic WalkItem view is not possible (borrow/lifetime), so
    // dispatch directly while preserving field/capture semantics.
    state.tick()?;
    let (field, kind) = match child {
        GreenChild::Node { field, node } => (*field, CaptureKind::Node(node.kind)),
        GreenChild::Token(token) => (0, CaptureKind::Token(token.kind)),
    };
    if let Some(required_field) = pattern.field
        && field != required_field
    {
        return Ok(false);
    }
    let checkpoint = state.checkpoint();
    for capture in &pattern.captures {
        state.push_capture(capture, span, kind)?;
    }
    let matched = match &pattern.atom {
        Atom::Any => true,
        Atom::Text(text) => match child {
            GreenChild::Token(_) => state.text(span) == Some(text.as_str()),
            GreenChild::Node { .. } => false,
        },
        Atom::Token(token_pattern) => match child {
            GreenChild::Token(token) => token.kind == token_pattern.kind,
            GreenChild::Node { .. } => false,
        },
        Atom::Node(node_pattern) => match child {
            GreenChild::Node { node, .. } => match_node(node_pattern, node, span, state)?,
            GreenChild::Token(_) => false,
        },
        Atom::Alt(alternatives) => {
            let mut matched = false;
            for alternative in alternatives {
                let alt_checkpoint = state.checkpoint();
                if match_child(alternative, child, span, _offset, state)? {
                    matched = true;
                    break;
                }
                state.rollback(alt_checkpoint);
            }
            matched
        }
    };
    if matched {
        Ok(true)
    } else {
        state.rollback(checkpoint);
        Ok(false)
    }
}
