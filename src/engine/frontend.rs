//! Backend-neutral language frontend contract and module parsing driver.

use crate::engine::budget::{ParseBudget, ParseLimits, WorkCounters};
use crate::engine::cancel::CancelToken;
use crate::engine::diagnostics::{
    CoreDiagnostic, DiagnosticKind, ParseStatus, normalize_diagnostics,
};
use crate::engine::document::{apply_item_status_flags, mark_top_item};
use crate::engine::facts::DeclarationLowering;
use crate::engine::lex::{BufferedLexer, LexedSource, LosslessToken};
use crate::engine::lex_incremental::{IncrementalLex, LexDocument, PrefixPreservingLex};
pub use crate::engine::parse_plan::{DocumentParse, ItemParse, ParsePlan};
pub use crate::engine::reuse::{ReuseCandidate, ReuseCandidates, ReuseDescriptor, ReuseUnitKind};
use crate::engine::schema::{LanguageSpec, NodeFlags, NodeKindId, TOKEN_ERROR, TokenFlags};
use crate::engine::tree::{
    AmbiguityForest, CoreTree, GreenChild, GreenNode, hoist_node, split_root_leading,
};
use crate::span::Span;
use std::fmt;
use std::sync::Arc;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EngineError {
    UnknownLanguage(String),
    UnsupportedPlan(&'static str),
    SourceTooLarge,
    InvalidSource(crate::engine::source::SourceError),
    InvalidTokenStream(String),
    InvalidEdit(crate::engine::source::SourceError),
    InvalidQuery(String),
    UnsupportedRequest(&'static str),
    Invariant(String),
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownLanguage(id) => write!(f, "unknown language frontend: {id}"),
            Self::UnsupportedPlan(plan) => write!(f, "unsupported parse plan: {plan}"),
            Self::SourceTooLarge => f.write_str("source exceeds the 4 GiB byte range"),
            Self::InvalidSource(error) => write!(f, "invalid source: {error}"),
            Self::InvalidTokenStream(error) => write!(f, "invalid token stream: {error}"),
            Self::InvalidEdit(error) => write!(f, "invalid edit: {error}"),
            Self::InvalidQuery(error) => write!(f, "invalid query: {error}"),
            Self::UnsupportedRequest(reason) => write!(f, "unsupported request: {reason}"),
            Self::Invariant(error) => write!(f, "engine invariant: {error}"),
        }
    }
}

impl std::error::Error for EngineError {}

impl From<crate::engine::source::SourceError> for EngineError {
    fn from(error: crate::engine::source::SourceError) -> Self {
        Self::InvalidSource(error)
    }
}

/// A language frontend owns tokenization and recognition for one language.
/// Core services (source, budgets, tree, queries, incremental reuse, registry,
/// verification) are shared and backend-neutral.
pub trait Frontend: Send + Sync {
    fn spec(&self) -> &'static LanguageSpec;

    /// Lossless tokenization covering the entire source.
    fn tokenize(&self, source: &str) -> LexedSource;

    /// Parse one top-level item starting at `start` (a non-trivia token index).
    /// `next_token` is the raw token index where parsing stopped, normally at
    /// trailing trivia or the next item's first token.
    fn parse_top_item(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        plan: ParsePlan,
        budget: &mut ParseBudget,
    ) -> Result<ItemParse, &'static str>;

    /// Summary-session variant of `parse_top_item`; frontends may omit
    /// tree-only child storage while preserving diagnostics/facts metadata.
    fn parse_top_item_summary(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        plan: ParsePlan,
        budget: &mut ParseBudget,
    ) -> Result<ItemParse, &'static str> {
        self.parse_top_item(source, tokens, start, plan, budget)
    }

    /// Optional whole-document parser. Returning `None` asks the shared
    /// module driver to use the canonical per-top-item path. Frontends that
    /// implement this must return a complete, clean, lossless module-root
    /// child sequence in source order; any dirty or partial parse must return
    /// `None` so recovery stays on the canonical item driver.
    fn parse_document(
        &self,
        _source: &str,
        _tokens: &[LosslessToken],
        _plan: ParsePlan,
        _budget: &mut ParseBudget,
    ) -> Option<Result<DocumentParse, &'static str>> {
        None
    }

    fn supports_plan(&self, plan: ParsePlan) -> bool {
        match plan {
            ParsePlan::FullSyntax => self.spec().capabilities.full_syntax,
            ParsePlan::Surface => self.spec().capabilities.surface_syntax,
            ParsePlan::Outline => self.spec().capabilities.outline_projection,
        }
    }

    /// True when `parse_top_item`/`parse_top_item_with_reuse` return trees
    /// whose nested nodes are already trivia-normalized and only the item root
    /// may retain direct leading trivia. The module driver can then hoist just
    /// the root prefix instead of recursively rebuilding the item tree.
    fn item_trees_are_trivia_normalized(&self) -> bool {
        false
    }

    /// True for zero-width layout boundary tokens that may appear between
    /// top-level items after prefix recovery (for example indentation
    /// close tokens) and are safe to hoist into the module root like trivia.
    fn is_item_boundary_layout_token(&self, _token: LosslessToken) -> bool {
        false
    }

    /// Optional language-owned declaration-fact lowering for clean items.
    fn declaration_lowering(&self) -> Option<&'static dyn DeclarationLowering> {
        None
    }

    /// True only for built-in frontends whose constructors and recovery paths
    /// guarantee lossless, schema-valid trees without driver post-validation.
    /// External/custom frontends leave this `false` and receive full invariant
    /// validation at the module-driver trust boundary; debug builds always
    /// perform full validation as a development guard.
    fn guarantees_tree_invariants(&self) -> bool {
        false
    }

    /// Whether a parse plan can materialize opaque token/node regions.
    /// Frontends whose grammar/lexer cannot emit opaque nodes for a plan may
    /// skip the post-parse opaque-region walk; the default remains true.
    fn may_produce_opaque_regions(&self, _plan: ParsePlan) -> bool {
        true
    }

    /// Token-aware refinement of `may_produce_opaque_regions`: frontends whose
    /// full-syntax parser can only expose opaque regions through opaque lexer
    /// tokens can certify their absence from the token range alone.
    fn may_produce_opaque_regions_with_tokens(
        &self,
        plan: ParsePlan,
        _tokens: &[LosslessToken],
    ) -> bool {
        self.may_produce_opaque_regions(plan)
    }

    /// Optional richer plan entry point. Defaults to full syntax.
    fn supports_queries(&self) -> bool {
        self.spec().capabilities.queries
    }

    /// Restartable lossless lexer over this frontend's canonical token stream.
    /// Checkpoints preserve the exact remaining token sequence.
    fn restartable_lexer(&self, source: &str) -> BufferedLexer {
        let lexed = self.tokenize(source);
        BufferedLexer::new(lexed.tokens, source.len())
    }

    /// Full lossless tokenization with per-token lexical state checkpoints.
    /// Frontends that do not opt in return a document without checkpoints and
    /// incremental lexing falls back to a fresh full tokenization.
    fn tokenize_document(&self, source: &str) -> LexDocument {
        LexDocument::without_checkpoints(self.tokenize(source))
    }

    /// Incrementally relex `new_source` from old checkpoints with
    /// relex-to-convergence and tail reuse. Default returns an explicit
    /// fallback reason so callers perform a fresh full tokenization.
    fn lex_incremental(
        &self,
        _old_source: &str,
        _old: &LexDocument,
        _edit: &crate::engine::source::Edit,
        _new_source: &str,
    ) -> Result<IncrementalLex, &'static str> {
        Err("frontend_lexer_not_incremental")
    }

    /// Attempt prefix-preserving in-place lexing; `None` uses the generic path.
    fn lex_prefix_in_place(
        &self,
        _old_source: &str,
        _old: &mut LexDocument,
        _edit: &crate::engine::source::Edit,
        _new_source: &str,
    ) -> Result<Option<PrefixPreservingLex>, &'static str> {
        Ok(None)
    }

    /// Optional in-place length-changing lex splice. Returns `Ok(None)` when
    /// the frontend has no in-place implementation; `Err` forces a fresh
    /// tokenization fallback. On `Ok(Some(_))`, `old` holds the new document.
    fn lex_incremental_in_place(
        &self,
        _old_source: &str,
        _old: &mut LexDocument,
        _edit: &crate::engine::source::Edit,
        _new_source: &str,
    ) -> Result<Option<crate::engine::lex_incremental::IncrementalLexInPlace>, &'static str> {
        Ok(None)
    }

    /// Document-level mixed-language regions (templates, embedded scripts,
    /// styles) in source order. Document frontends override this to expose
    /// embedded payload ranges for routing through the shared source-map path.
    fn document_regions(&self, _source: &str) -> Vec<crate::engine::regions::DocumentRegion> {
        Vec::new()
    }

    /// Optional session-owned incremental parser state. Returning `None`
    /// keeps the stateless top-item path. Layout is deliberately opaque.
    fn open_session_state(
        &self,
    ) -> Option<Box<dyn crate::engine::session_state::SessionParseState>> {
        None
    }

    /// Frontend-owned whole-document validation diagnostics that depend on
    /// source text beyond token kind/span identity (e.g. preprocessor
    /// conditionals or generated missing-operand checks). Session reuse must
    /// run this on the new source/tokens and fall back to canonical document
    /// parsing when non-empty so fresh/session diagnostics/tree flags agree.
    fn document_validation_diagnostics(
        &self,
        _source: &str,
        _tokens: &[LosslessToken],
    ) -> Vec<CoreDiagnostic> {
        Vec::new()
    }

    /// Incremental validation fast path: return true when the new revision
    /// has document validation findings. Frontends with local validation rules
    /// may avoid rescanning the whole document after a clean/complete edit;
    /// the default conservatively recomputes full validation diagnostics.
    #[allow(clippy::too_many_arguments)]
    fn document_validation_has_findings_after_edit(
        &self,
        source: &str,
        new_tokens: &[LosslessToken],
        _old_tokens: Option<&[LosslessToken]>,
        _segments: &[crate::engine::lex_incremental::ReusedTokenSegment],
        _edit: &crate::engine::source::Edit,
        _previous_clean_complete: bool,
        _lexed_diagnostics_empty: bool,
    ) -> bool {
        !self
            .document_validation_diagnostics(source, new_tokens)
            .is_empty()
    }

    /// True when reparsing a contiguous top-level region through item parsing
    /// (plus per-item validation/lex diagnostics) regenerates every diagnostic
    /// owned inside that region, so localized reconstruction may drop old
    /// region diagnostics instead of falling back on non-overlapping ones.
    fn localized_region_owns_diagnostics(&self) -> bool {
        false
    }

    /// Parse one top-level item while allowing a frontend to consume validated
    /// interior statement candidates from `reuse` at statement boundaries.
    /// Default ignores reuse and calls `parse_top_item`.
    fn parse_top_item_with_reuse<'a>(
        &self,
        source: &'a str,
        tokens: &'a [LosslessToken],
        start: usize,
        plan: ParsePlan,
        budget: &mut ParseBudget,
        reuse: &'a mut ReuseCandidates,
    ) -> Result<ItemParse, &'static str> {
        let _ = reuse;
        self.parse_top_item(source, tokens, start, plan, budget)
    }

    /// Node kinds whose direct node children form a reusable statement list
    /// (block/suite containers). Empty by default so only frontends that
    /// implement matching statement-list reuse hooks opt in.
    fn reuse_statement_parent_kinds(&self) -> &'static [NodeKindId] {
        &[]
    }

    /// Conservative boundary check for incremental top-level item reuse:
    /// return true only when the next non-trivia token after `after_raw`
    /// cannot extend or be consumed by the candidate item. Defaults to false
    /// so new frontends must opt in explicitly.
    fn reuse_boundary_safe(
        &self,
        _source: &str,
        _tokens: &[LosslessToken],
        _after_raw: usize,
        _node: &GreenNode,
    ) -> bool {
        false
    }
}

/// Why a source region is represented without a full syntax subtree.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OpaqueRegionKind {
    /// Declared selective projection cut (for example a skipped body).
    ProjectionCut,
    /// Excluded gap bytes in a physical/virtual document yield.
    ExcludedGap,
    /// Environment token retained as one opaque leaf (template/JSX/string).
    OpaqueToken,
}

/// Explicit descriptor for every opaque source region in a result. A flag on a
/// node/token alone is insufficient for consumers to know why syntax is
/// absent; descriptors are source-ordered and non-overlapping.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OpaqueRegion {
    pub span: Span,
    pub kind: OpaqueRegionKind,
    pub reason: &'static str,
}

/// Explicit mapping from a yielded document coordinate interval to the
/// original source coordinate interval. Concatenated included ranges map each
/// contiguous segment; normal/physical documents map identity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SourceSegment {
    pub document_span: Span,
    pub original_span: Span,
}

impl SourceSegment {
    #[must_use]
    pub const fn identity(length: u32) -> Self {
        Self {
            document_span: Span::new(0, length),
            original_span: Span::new(0, length),
        }
    }
}

/// Core parse result for new APIs. Legacy `ParseResult` is never retrofitted.
#[derive(Clone, Debug)]
pub struct CoreParseResult {
    pub language_id: &'static str,
    pub plan: ParsePlan,
    pub tree: CoreTree,
    pub diagnostics: Vec<CoreDiagnostic>,
    pub ambiguity_forests: Vec<AmbiguityForest>,
    pub opaque_regions: Vec<OpaqueRegion>,
    pub source_map: Vec<SourceSegment>,
    pub status: ParseStatus,
    pub work: WorkCounters,
}

pub use crate::engine::frontend_opaque::collect_opaque_regions;

mod frontend_api;
pub use frontend_api::{finish_single_node, parse, parse_cancellable};

pub(crate) struct ParseOutcome {
    pub result: CoreParseResult,
}

fn remaining_width(tokens: &[LosslessToken], from: usize) -> u32 {
    tokens.get(from..).map_or(0, |slice| {
        slice
            .iter()
            .fold(0u32, |sum, token| sum.saturating_add(token.width()))
    })
}

fn consumed_width(tokens: &[LosslessToken], up_to: usize) -> u32 {
    // The lossless token stream is contiguous and validated before parsing;
    // the cumulative width at a token boundary is therefore the previous
    // token's end offset. Keep this O(1) so module drivers do not rescan the
    // whole token prefix per top-level item.
    let up_to = up_to.min(tokens.len());
    if up_to == 0 {
        0
    } else {
        tokens[up_to - 1].span.end
    }
}

/// Parse a module from a prepared lossless token stream, reusing validated
/// top-level and interior statement candidates from a previous tree. Full
/// parse is the same driver with an empty candidate map, so incremental
/// results remain structurally identical to a fresh full parse.
pub(crate) fn parse_lexed_module(
    frontend: &dyn Frontend,
    source: &str,
    plan: ParsePlan,
    limits: ParseLimits,
    lexed: &LexedSource,
    bytes_lexed: u64,
    candidates: &mut ReuseCandidates,
) -> Result<ParseOutcome, EngineError> {
    parse_lexed_module_with_state(
        frontend,
        source,
        plan,
        limits,
        lexed,
        bytes_lexed,
        candidates,
        None,
        None,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn parse_lexed_module_with_state(
    frontend: &dyn Frontend,
    source: &str,
    plan: ParsePlan,
    limits: ParseLimits,
    lexed: &LexedSource,
    bytes_lexed: u64,
    candidates: &mut ReuseCandidates,
    mut state: Option<&mut (dyn crate::engine::session_state::SessionParseState + '_)>,
    cancel: Option<CancelToken>,
    structural_cache: Option<
        std::sync::Arc<std::sync::Mutex<crate::engine::budget::StructuralBlockCache>>,
    >,
) -> Result<ParseOutcome, EngineError> {
    let _event_buffer_scope = crate::engine::events::EventBufferPoolGuard::new();
    let spec = frontend.spec();
    if !frontend.supports_plan(plan) {
        return Err(EngineError::UnsupportedPlan(plan.name()));
    }
    if source.len() > u32::MAX as usize || source.len() as u64 > limits.max_source_bytes {
        return Err(EngineError::SourceTooLarge);
    }
    let mut budget = ParseBudget::new_with_cancel(limits, source.len(), cancel);
    if let Some(cache) = structural_cache {
        budget.set_structural_block_cache(cache);
    }
    budget.inspect(source.len() as u64);
    budget.record_lex_bytes(bytes_lexed);

    let mut diagnostics = Vec::new();
    let mut ambiguity_forests = Vec::new();
    for diag in &lexed.diagnostics {
        if !budget.recovery_attempt() {
            break;
        }
        if budget.diagnostic_slot() {
            diagnostics.push(*diag);
        }
    }

    let tokens = &lexed.tokens;
    let mut root_children: Vec<GreenChild> = Vec::new();
    let mut index = 0usize;
    let mut status = if lexed.diagnostics.is_empty() {
        ParseStatus::Complete
    } else {
        ParseStatus::Recovered
    };

    let fast_document = crate::engine::document::try_fast_document(
        |speculative| frontend.parse_document(source, tokens, plan, speculative),
        tokens,
        state.is_none() && candidates.is_empty() && lexed.diagnostics.is_empty(),
        &mut budget,
    );
    if let Some(document) = fast_document {
        root_children = document.children;
        diagnostics.extend(document.diagnostics);
        ambiguity_forests = document.ambiguity_forests;
        status = status.combine(document.status);
        index = document.resume_token.unwrap_or(tokens.len());
    }
    while index < tokens.len() {
        // Emit leading/trailing trivia at module level.
        while index < tokens.len()
            && (tokens[index].is_trivia() || frontend.is_item_boundary_layout_token(tokens[index]))
        {
            if !budget.token(0) {
                break;
            }
            let token = tokens[index];
            budget.record_reparsed_bytes(u64::from(token.width()));
            root_children.push(GreenChild::Token(crate::engine::tree::GreenToken::new(
                token.kind,
                token.width(),
                token.flags,
            )));
            index += 1;
        }
        if budget.is_halted() {
            status = status.combine(budget.status());
            break;
        }
        if index >= tokens.len() {
            break;
        }

        // Try a validated top-level reuse candidate at this raw token index.
        if let Some(candidate) = candidates.take(ReuseUnitKind::TopItem, index) {
            let descriptor = candidate.descriptor;
            if descriptor.new_token_start == index
                && descriptor.token_count > 0
                && descriptor.token_count <= tokens.len().saturating_sub(index)
            {
                budget.record_reuse(
                    1,
                    u64::from(candidate.node.width),
                    descriptor.token_count as u64,
                );
                root_children.push(GreenChild::Node {
                    field: 0,
                    node: candidate.node,
                });
                index += descriptor.token_count;
                continue;
            }
        }

        // Parse one fresh top-level item.
        let item_start = index;
        let reused_bytes_before = budget.reused_bytes();
        let reused_tokens_before = budget.reused_tokens();
        let item = if let Some(state) = state.as_deref_mut() {
            state.parse_top_item(source, tokens, index, plan, &mut budget, candidates)
        } else {
            frontend.parse_top_item_with_reuse(source, tokens, index, plan, &mut budget, candidates)
        };
        match item {
            Ok(parsed) => {
                let next = parsed.next_token;
                if next <= item_start || next > tokens.len() {
                    // Defensive progress guard: cover one token as an error item.
                    let token = tokens[item_start];
                    let span = token.span;
                    let err_node = Arc::new(GreenNode::new(
                        spec.error_kind,
                        token.width(),
                        NodeFlags::ERROR | NodeFlags::TOP_ITEM,
                        vec![GreenChild::Token(crate::engine::tree::GreenToken::new(
                            token.kind,
                            token.width(),
                            token.flags,
                        ))]
                        .into_boxed_slice(),
                    ));
                    root_children.push(GreenChild::Node {
                        field: 0,
                        node: err_node,
                    });
                    if budget.diagnostic_slot() {
                        diagnostics.push(CoreDiagnostic::new(DiagnosticKind::Recovery, span));
                    }
                    budget.mark_recovered();
                    status = status.combine(ParseStatus::Recovered);
                    budget.record_reparsed_tokens(1);
                    index = item_start + 1;
                    continue;
                }
                let item_tokens = (next - item_start) as u64;
                let interior_reused_tokens =
                    budget.reused_tokens().saturating_sub(reused_tokens_before);
                budget.record_reparsed_tokens(item_tokens.saturating_sub(interior_reused_tokens));
                let item_bytes = u64::from(
                    consumed_width(tokens, next).saturating_sub(consumed_width(tokens, item_start)),
                );
                let interior_reused = budget.reused_bytes().saturating_sub(reused_bytes_before);
                budget.record_reparsed_bytes(item_bytes.saturating_sub(interior_reused));
                let (prefix, normalized) = if frontend.item_trees_are_trivia_normalized() {
                    split_root_leading(&parsed.node)
                } else {
                    hoist_node(&parsed.node)
                };
                let node = apply_item_status_flags(mark_top_item(normalized), parsed.status);
                if node.width != consumed_width(tokens, next) - consumed_width(tokens, item_start) {
                    // Parser failed to account for all tokens it advanced over.
                    let width = consumed_width(tokens, next)
                        .saturating_sub(consumed_width(tokens, item_start));
                    let span = Span::new(
                        tokens[item_start].span.start,
                        tokens[item_start].span.start.saturating_add(width),
                    );
                    // Preserve source coverage even if parser node width drifted.
                    let children: Vec<GreenChild> = tokens[item_start..next]
                        .iter()
                        .map(|token| {
                            GreenChild::Token(crate::engine::tree::GreenToken::new(
                                token.kind,
                                token.width(),
                                token.flags,
                            ))
                        })
                        .collect();
                    let fixed = Arc::new(GreenNode::new(
                        spec.error_kind,
                        width,
                        NodeFlags::ERROR | NodeFlags::TOP_ITEM | NodeFlags::PARTIAL,
                        children.into_boxed_slice(),
                    ));
                    root_children.push(GreenChild::Node {
                        field: 0,
                        node: fixed,
                    });
                    if budget.diagnostic_slot() {
                        diagnostics.push(CoreDiagnostic::new(DiagnosticKind::Recovery, span));
                    }
                    for diag in parsed.diagnostics {
                        if budget.diagnostic_slot() {
                            diagnostics.push(diag);
                        }
                    }
                    status = status.combine(ParseStatus::Partial("item_width_mismatch"));
                } else {
                    for forest in parsed.ambiguity_forests {
                        forest
                            .validate(source, spec)
                            .map_err(EngineError::Invariant)?;
                        ambiguity_forests.push(forest);
                    }
                    prefix.extend_into(&mut root_children);
                    root_children.push(GreenChild::Node { field: 0, node });
                    for diag in parsed.diagnostics {
                        if budget.diagnostic_slot() {
                            diagnostics.push(diag);
                        }
                    }
                }
                status = status.combine(parsed.status);
                index = next;
                if budget.is_halted()
                    || matches!(
                        status,
                        ParseStatus::ResourceExceeded(_) | ParseStatus::Cancelled
                    )
                {
                    break;
                }
            }
            Err(reason) => {
                if budget.is_halted()
                    || matches!(
                        budget.status(),
                        ParseStatus::ResourceExceeded(_)
                            | ParseStatus::Partial(_)
                            | ParseStatus::Cancelled
                    )
                {
                    status = status.combine(budget.status());
                } else {
                    status = status.combine(ParseStatus::Partial(reason));
                }
                break;
            }
        }
    }

    // Cover any remaining tokens with one error leaf (lossless remainder).
    if index < tokens.len() {
        let width = remaining_width(tokens, index);
        let start = tokens.get(index).map_or_else(
            || u32::try_from(source.len()).unwrap_or(u32::MAX),
            |t| t.span.start,
        );
        let mut flags = TokenFlags::ERROR;
        if width == 0 {
            flags |= TokenFlags::SYNTHETIC;
        }
        root_children.push(GreenChild::Token(crate::engine::tree::GreenToken::new(
            TOKEN_ERROR,
            width,
            flags,
        )));
        if budget.diagnostic_slot() {
            diagnostics.push(CoreDiagnostic::new(
                DiagnosticKind::Recovery,
                Span::new(start, start.saturating_add(width)),
            ));
        }
        status = status.combine(ParseStatus::Partial("remaining_tokens_covered"));
    }

    normalize_diagnostics(&mut diagnostics, limits.max_diagnostics as usize);
    let root_width = root_children
        .iter()
        .fold(0u32, |sum, child| sum.saturating_add(child.width()));
    let mut root_flags = NodeFlags::NONE;
    match status {
        ParseStatus::Complete => {}
        ParseStatus::Recovered => root_flags |= NodeFlags::RECOVERED,
        ParseStatus::Partial(_) => root_flags |= NodeFlags::PARTIAL,
        ParseStatus::Cancelled => root_flags |= NodeFlags::PARTIAL,
        ParseStatus::ResourceExceeded(_) => root_flags |= NodeFlags::PARTIAL | NodeFlags::ERROR,
        ParseStatus::Unsupported(_) => root_flags |= NodeFlags::PARTIAL,
    }
    let root = Arc::new(GreenNode::new(
        spec.root_kind,
        root_width,
        root_flags,
        root_children.into_boxed_slice(),
    ));
    let tree = CoreTree::new(root);
    let mut opaque_raw: Vec<crate::engine::tree::TreeOpaqueRegion> = Vec::new();
    if cfg!(debug_assertions) || !frontend.guarantees_tree_invariants() {
        match tree.validate_parse_invariants(source, spec, &mut opaque_raw) {
            Err(crate::engine::tree::ParseTreeValidationError::Lossless(error)) => {
                debug_assert!(!error.is_empty(), "lossless fallback needs a reason");
                // Emergency lossless fallback: one error leaf covering the source.
                let width = u32::try_from(source.len()).unwrap_or(u32::MAX);
                let error_root = Arc::new(GreenNode::new(
                    spec.root_kind,
                    width,
                    NodeFlags::PARTIAL | NodeFlags::ERROR,
                    vec![GreenChild::Token(crate::engine::tree::GreenToken::new(
                        TOKEN_ERROR,
                        width,
                        TokenFlags::ERROR,
                    ))]
                    .into_boxed_slice(),
                ));
                status = status.combine(ParseStatus::Partial("lossless_fallback"));
                diagnostics.push(CoreDiagnostic::new(
                    DiagnosticKind::Recovery,
                    Span::new(0, width),
                ));
                normalize_diagnostics(&mut diagnostics, limits.max_diagnostics as usize);
                return Ok(ParseOutcome {
                    result: CoreParseResult {
                        language_id: spec.id,
                        plan,
                        tree: CoreTree::new(error_root),
                        diagnostics,
                        ambiguity_forests: Vec::new(),
                        opaque_regions: Vec::new(),
                        source_map: vec![SourceSegment::identity(width)],
                        status,
                        work: budget.counters(),
                    },
                });
            }
            Err(crate::engine::tree::ParseTreeValidationError::Schema(error)) => {
                return Err(EngineError::Invariant(error));
            }
            Ok(()) => {}
        }
    } else if frontend.may_produce_opaque_regions_with_tokens(plan, tokens) {
        tree.collect_opaque_regions_only(&mut opaque_raw);
    }
    let opaque_regions = opaque_raw
        .into_iter()
        .map(|region| OpaqueRegion {
            span: region.span,
            kind: match region.kind {
                crate::engine::tree::TreeOpaqueKind::ProjectionCut => {
                    OpaqueRegionKind::ProjectionCut
                }
                crate::engine::tree::TreeOpaqueKind::OpaqueToken => OpaqueRegionKind::OpaqueToken,
                crate::engine::tree::TreeOpaqueKind::ExcludedGap => OpaqueRegionKind::ExcludedGap,
            },
            reason: match region.kind {
                crate::engine::tree::TreeOpaqueKind::ProjectionCut => "opaque_projection_region",
                crate::engine::tree::TreeOpaqueKind::OpaqueToken => "opaque_token",
                crate::engine::tree::TreeOpaqueKind::ExcludedGap => "excluded_gap",
            },
        })
        .collect::<Vec<OpaqueRegion>>();
    if matches!(plan, ParsePlan::FullSyntax)
        && opaque_regions
            .iter()
            .any(|region| region.kind == OpaqueRegionKind::OpaqueToken)
    {
        status = status.combine(ParseStatus::Partial("opaque_unsupported_syntax"));
    }
    Ok(ParseOutcome {
        result: CoreParseResult {
            language_id: spec.id,
            plan,
            tree,
            diagnostics,
            ambiguity_forests,
            opaque_regions,
            source_map: vec![SourceSegment::identity(root_width)],
            status,
            work: budget.counters(),
        },
    })
}
