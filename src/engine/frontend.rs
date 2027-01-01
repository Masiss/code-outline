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
use crate::engine::source::Edit;
use crate::engine::tree::{
    AmbiguityForest, CoreTree, GreenChild, GreenNode, hoist_node, split_root_leading,
};
use crate::span::Span;
use std::sync::Arc;

mod error;
pub use error::EngineError;

/// A language frontend owns tokenization and recognition for one language.
/// Core services (source, budgets, tree, queries, incremental reuse, registry,
/// verification) are shared and backend-neutral.
pub trait Frontend: Send + Sync {
    fn spec(&self) -> &LanguageSpec;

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

    /// True when the edit preserves the parser's observable token structure
    /// (spans/kinds/flags/mapped terminals), so a clean complete tree can be
    /// reused without parsing or structural re-transformation.
    fn parse_tree_invariant_after_edit(
        &self,
        _old_source: &str,
        _new_source: &str,
        _old_tokens: &[LosslessToken],
        _new_tokens: &[LosslessToken],
        _edit: &Edit,
    ) -> bool {
        false
    }

    /// Attempt to rebuild a transformed top-level item by reparsing only the
    /// edited direct member/container child and splicing unchanged siblings.
    /// Used by generated frontends whose grammar exposes wrapped member entries.
    fn try_reuse_edited_member(
        &self,
        _source: &str,
        _new_tokens: &[LosslessToken],
        _old_node: &Arc<GreenNode>,
        _base: u32,
        _edit: &Edit,
        _budget: &mut ParseBudget,
    ) -> Option<(Arc<GreenNode>, u32)> {
        None
    }

    /// Cheap pre-lex gate for fronts that normally lex in place: return true
    /// only when an out-of-place lex document is needed to verify a possible
    /// parse-invariant token edit.
    fn prefer_out_of_place_lex(
        &self,
        _old_source: &str,
        _old_tokens: &[LosslessToken],
        _edit: &Edit,
        _new_source: &str,
    ) -> bool {
        false
    }

    /// True when reparsing a contiguous top-level region through item parsing
    /// (plus per-item validation/lex diagnostics) regenerates every diagnostic
    /// owned inside that region, so localized reconstruction may drop old
    /// region diagnostics instead of falling back on non-overlapping ones.
    fn localized_region_owns_diagnostics(&self) -> bool {
        false
    }

    /// True when whole-document validation findings are also regenerated by
    /// localized item/lex diagnostics inside the reparsed region, so a
    /// conservative/recovered edit with validation findings may stay local.
    fn localized_region_owns_validation_diagnostics(&self) -> bool {
        false
    }

    /// True when localized reconstruction synthesizes whole-document
    /// validation diagnostics and marks covering items recovered itself.
    fn localized_region_synthesizes_validation_diagnostics(&self) -> bool {
        false
    }

    fn localized_region_allows_validation(&self) -> bool {
        self.localized_region_owns_validation_diagnostics()
            || self.localized_region_synthesizes_validation_diagnostics()
    }

    /// Parse one localized top item with the new source's validation spans so
    /// generated frontends can mirror whole-document validation tree shape.
    fn parse_top_item_for_localized(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        plan: ParsePlan,
        budget: &mut crate::engine::budget::ParseBudget,
        _validation: &[crate::engine::diagnostics::CoreDiagnostic],
    ) -> Result<ItemParse, &'static str> {
        self.parse_top_item(source, tokens, start, plan, budget)
    }

    /// True when localized reconstruction may absorb additional leading items
    /// to move an unsafe prefix reuse boundary to a frontend-safe point.
    fn localized_region_can_trim_prefix_boundary(&self) -> bool {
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
    pub language_id: std::borrow::Cow<'static, str>,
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
pub(crate) use frontend_api::parse_lexed_module_with_state;
pub use frontend_api::{finish_single_node, parse, parse_cancellable};

pub(crate) struct ParseOutcome {
    pub result: CoreParseResult,
}
