//! Phase 12 core engine foundation: source, lexical protocol, schema,
//! diagnostics, budgets, events, persistent tree, queries, frontends,
//! registry, and incremental sessions.

pub mod budget;
pub mod cancel;
pub mod diagnostics;
mod document;
pub mod events;
pub mod facts;
pub mod frontend;
mod frontend_opaque;
pub mod frontends;
#[cfg(feature = "grammar-dev")]
pub mod grammar;
#[cfg(feature = "grammar-dev")]
pub mod package_loader;

#[cfg(feature = "grammar-dev")]
pub mod e1_tooling;
#[doc(hidden)]
pub mod js_lex;
pub mod lex;
pub mod lex_incremental;
pub mod mixed;
pub mod parse_plan;
pub mod parser_cursor;
pub mod parser_support;
pub mod projection;
pub mod query;
pub mod query_text;
pub mod regions;
pub mod registry;
pub mod reuse;
pub mod schema;
pub mod session;
pub mod session_state;
pub mod source;
pub mod tree;

pub mod api {
    use crate::engine::budget::ParseLimits;
    use crate::engine::diagnostics::{ParseStatus, normalize_diagnostics};
    use crate::engine::facts::{SyntaxFact, extract_syntax_facts};
    use crate::engine::frontend::{
        CoreParseResult, EngineError, Frontend, OpaqueRegion, OpaqueRegionKind, ParsePlan,
        SourceSegment, parse,
    };
    use crate::engine::registry::{find, list_ids};
    use crate::engine::schema::TokenFlags;
    use crate::engine::schema::{NodeFlags, TOKEN_ERROR};
    use crate::engine::session::IncrementalSession;
    use crate::engine::source::{IncludedRange, YieldContract, validate_included_ranges};
    use crate::engine::tree::{CoreTree, GreenChild, GreenNode, GreenToken};
    use std::sync::Arc;

    /// A single parse request. Empty `included_ranges` parses the whole source
    /// (`PhysicalSource` only). Non-empty ranges are validated and executed
    /// according to `yield_contract`: physical/virtual documents retain excluded
    /// gaps as explicit opaque leaves, while `SelectedRanges` returns coordinates
    /// over the concatenated selected source via `source_map`.
    #[derive(Clone, Copy, Debug)]
    pub struct ParseRequest<'a> {
        pub language_id: &'a str,
        pub source: &'a str,
        pub plan: ParsePlan,
        pub limits: ParseLimits,
        pub included_ranges: &'a [IncludedRange],
        pub yield_contract: YieldContract,
    }

    impl Default for ParseRequest<'_> {
        fn default() -> Self {
            Self {
                language_id: "",
                source: "",
                plan: ParsePlan::FullSyntax,
                limits: ParseLimits::default(),
                included_ranges: &[],
                yield_contract: YieldContract::PhysicalSource,
            }
        }
    }

    #[derive(Clone, Copy, Debug, Default)]
    pub struct Engine;

    impl Engine {
        #[must_use]
        pub const fn new() -> Self {
            Self
        }

        #[must_use]
        pub fn language_ids(&self) -> Vec<&'static str> {
            list_ids()
        }

        #[must_use]
        pub fn frontend(&self, language_id: &str) -> Option<&'static dyn Frontend> {
            find(language_id)
        }

        pub fn parse(&self, request: &ParseRequest<'_>) -> Result<CoreParseResult, EngineError> {
            let frontend = self
                .frontend(request.language_id)
                .ok_or_else(|| EngineError::UnknownLanguage(request.language_id.to_owned()))?;
            if !request.included_ranges.is_empty() {
                validate_included_ranges(request.source, request.included_ranges)
                    .map_err(EngineError::InvalidSource)?;
            }
            if request.included_ranges.is_empty() {
                if request.yield_contract != YieldContract::PhysicalSource {
                    return Err(EngineError::UnsupportedRequest(
                        "yield contract without included ranges is unsupported",
                    ));
                }
                return parse(frontend, request.source, request.plan, request.limits);
            }
            let whole_range = request.included_ranges.len() == 1
                && request.included_ranges[0].span.start == 0
                && request.included_ranges[0].span.end as usize == request.source.len();
            match request.yield_contract {
                YieldContract::PhysicalSource | YieldContract::VirtualDocument if whole_range => {
                    parse(frontend, request.source, request.plan, request.limits)
                }
                YieldContract::PhysicalSource | YieldContract::VirtualDocument => {
                    self.parse_physical_ranges(frontend, request)
                }
                YieldContract::SelectedRanges => {
                    let mut selected = String::new();
                    let mut source_map = Vec::with_capacity(request.included_ranges.len());
                    let mut document_offset = 0u32;
                    for range in request.included_ranges {
                        let length = range.span.end - range.span.start;
                        selected.push_str(
                            &request.source[range.span.start as usize..range.span.end as usize],
                        );
                        source_map.push(SourceSegment {
                            document_span: crate::span::Span::new(
                                document_offset,
                                document_offset + length,
                            ),
                            original_span: range.span,
                        });
                        document_offset += length;
                    }
                    let mut result = parse(frontend, &selected, request.plan, request.limits)?;
                    result.source_map = source_map;
                    Ok(result)
                }
            }
        }

        pub fn open_session(
            &self,
            language_id: &'static str,
            plan: ParsePlan,
            source: impl Into<String>,
            limits: ParseLimits,
        ) -> Result<IncrementalSession<'static>, EngineError> {
            let frontend = find(language_id)
                .ok_or_else(|| EngineError::UnknownLanguage(language_id.to_owned()))?;
            IncrementalSession::open(frontend, plan, source, limits)
        }

        pub fn open_diagnostic_session(
            &self,
            language_id: &'static str,
            plan: ParsePlan,
            source: impl Into<String>,
            limits: ParseLimits,
        ) -> Result<crate::engine::session::DiagnosticSession<'static>, EngineError> {
            let frontend = find(language_id)
                .ok_or_else(|| EngineError::UnknownLanguage(language_id.to_owned()))?;
            crate::engine::session::DiagnosticSession::open(frontend, plan, source, limits)
        }

        pub fn open_session_shared(
            &self,
            language_id: &'static str,
            plan: ParsePlan,
            source: std::sync::Arc<str>,
            limits: ParseLimits,
        ) -> Result<IncrementalSession<'static>, EngineError> {
            let frontend = find(language_id)
                .ok_or_else(|| EngineError::UnknownLanguage(language_id.to_owned()))?;
            IncrementalSession::open_shared(frontend, plan, source, limits)
        }

        pub fn open_diagnostic_session_shared(
            &self,
            language_id: &'static str,
            plan: ParsePlan,
            source: std::sync::Arc<str>,
            limits: ParseLimits,
        ) -> Result<crate::engine::session::DiagnosticSession<'static>, EngineError> {
            let frontend = find(language_id)
                .ok_or_else(|| EngineError::UnknownLanguage(language_id.to_owned()))?;
            crate::engine::session::DiagnosticSession::open_shared(frontend, plan, source, limits)
        }

        /// Open a shared-source diagnostic session that also captures
        /// frontend-owned declaration facts while parsing clean items.
        pub fn open_diagnostic_session_shared_collecting_declarations(
            &self,
            language_id: &'static str,
            plan: ParsePlan,
            source: std::sync::Arc<str>,
            limits: ParseLimits,
        ) -> Result<crate::engine::session::DiagnosticSession<'static>, EngineError> {
            let frontend = find(language_id)
                .ok_or_else(|| EngineError::UnknownLanguage(language_id.to_owned()))?;
            crate::engine::session::DiagnosticSession::open_shared_collecting_declarations(
                frontend, plan, source, limits,
            )
        }

        pub fn open_diagnostic_session_shared_collecting_declarations_with_lex(
            &self,
            language_id: &'static str,
            plan: ParsePlan,
            source: std::sync::Arc<str>,
            limits: ParseLimits,
            lex: std::sync::Arc<crate::engine::lex_incremental::LexDocument>,
        ) -> Result<crate::engine::session::DiagnosticSession<'static>, EngineError> {
            let frontend = find(language_id)
                .ok_or_else(|| EngineError::UnknownLanguage(language_id.to_owned()))?;
            crate::engine::session::DiagnosticSession::open_shared_collecting_declarations_with_lex(
                frontend, plan, source, limits, lex,
            )
        }

        fn parse_physical_ranges(
            &self,
            frontend: &'static dyn Frontend,
            request: &ParseRequest<'_>,
        ) -> Result<CoreParseResult, EngineError> {
            let spec = frontend.spec();
            let mut diagnostics = Vec::new();
            let mut opaque_regions: Vec<OpaqueRegion> = Vec::new();
            let mut status = ParseStatus::Complete;
            let mut work = crate::engine::budget::WorkCounters::default();
            let mut children: Vec<GreenChild> = Vec::new();
            let mut cursor = 0u32;
            let mut remaining = request.limits;
            for range in request.included_ranges {
                let gap = range.span.start.saturating_sub(cursor);
                if gap > 0 {
                    children.push(GreenChild::Token(GreenToken::new(
                        TOKEN_ERROR,
                        gap,
                        TokenFlags::OPAQUE,
                    )));
                    opaque_regions.push(OpaqueRegion {
                        span: crate::span::Span::new(cursor, range.span.start),
                        kind: OpaqueRegionKind::ExcludedGap,
                        reason: "excluded_gap",
                    });
                }
                let slice = &request.source[range.span.start as usize..range.span.end as usize];
                let parsed = parse(frontend, slice, request.plan, remaining)?;
                for mut diagnostic in parsed.diagnostics {
                    diagnostic.span = crate::span::Span::new(
                        diagnostic.span.start.saturating_add(range.span.start),
                        diagnostic.span.end.saturating_add(range.span.start),
                    );
                    diagnostics.push(diagnostic);
                }
                for descriptor in parsed.opaque_regions {
                    opaque_regions.push(OpaqueRegion {
                        span: crate::span::Span::new(
                            descriptor.span.start.saturating_add(range.span.start),
                            descriptor.span.end.saturating_add(range.span.start),
                        ),
                        ..descriptor
                    });
                }
                status = status.combine(parsed.status);
                work.merge(&parsed.work);
                remaining = remaining_limits(
                    &request.limits,
                    &work,
                    u32::try_from(diagnostics.len()).unwrap_or(u32::MAX),
                );
                if work.steps > request.limits.max_steps {
                    status = status.combine(ParseStatus::ResourceExceeded("max_steps"));
                } else if work.tokens > request.limits.max_tokens {
                    status = status.combine(ParseStatus::ResourceExceeded("max_tokens"));
                } else if work.nodes > request.limits.max_nodes {
                    status = status.combine(ParseStatus::ResourceExceeded("max_nodes"));
                } else if u64::from(work.max_depth) > u64::from(request.limits.max_depth) {
                    status = status.combine(ParseStatus::ResourceExceeded("max_depth"));
                }
                for child in parsed.tree.root.children.iter() {
                    children.push(child.clone());
                }
                cursor = range.span.end;
                if matches!(status, ParseStatus::ResourceExceeded(_)) {
                    break;
                }
            }
            let trailing = (request.source.len() as u32).saturating_sub(cursor);
            if trailing > 0 {
                children.push(GreenChild::Token(GreenToken::new(
                    TOKEN_ERROR,
                    trailing,
                    TokenFlags::OPAQUE,
                )));
                opaque_regions.push(OpaqueRegion {
                    span: crate::span::Span::new(cursor, cursor.saturating_add(trailing)),
                    kind: OpaqueRegionKind::ExcludedGap,
                    reason: "trailing_excluded_gap",
                });
            }
            opaque_regions.sort_by_key(|region| (region.span.start, region.span.end));
            normalize_diagnostics(&mut diagnostics, request.limits.max_diagnostics as usize);
            let mut root_flags = NodeFlags::NONE;
            match status {
                ParseStatus::Complete => {}
                ParseStatus::Recovered => root_flags |= NodeFlags::RECOVERED,
                ParseStatus::Partial(_) | ParseStatus::Cancelled => {
                    root_flags |= NodeFlags::PARTIAL;
                }
                ParseStatus::ResourceExceeded(_) => {
                    root_flags |= NodeFlags::PARTIAL | NodeFlags::ERROR;
                }
                ParseStatus::Unsupported(_) => root_flags |= NodeFlags::PARTIAL,
            }
            let width = children
                .iter()
                .fold(0u32, |sum, child| sum.saturating_add(child.width()));
            let root = Arc::new(GreenNode::new(
                spec.root_kind,
                width,
                root_flags,
                children.into_boxed_slice(),
            ));
            let tree = CoreTree::new(root);
            tree.validate_lossless(request.source)
                .map_err(EngineError::Invariant)?;
            tree.validate_schema(spec).map_err(EngineError::Invariant)?;
            work.input_bytes = request.source.len() as u64;
            Ok(CoreParseResult {
                language_id: spec.id.clone(),
                plan: request.plan,
                tree,
                diagnostics,
                ambiguity_forests: Vec::new(),
                opaque_regions,
                source_map: vec![SourceSegment::identity(width)],
                status,
                work,
            })
        }

        #[must_use]
        pub fn syntax_facts(
            &self,
            language_id: &str,
            source: &str,
            result: &CoreParseResult,
        ) -> Vec<SyntaxFact> {
            self.frontend(language_id)
                .map_or_else(Vec::new, |frontend| {
                    extract_syntax_facts(frontend.spec(), source, &result.tree)
                })
        }
    }

    pub(crate) fn remaining_limits(
        limits: &ParseLimits,
        work: &crate::engine::budget::WorkCounters,
        diagnostics: u32,
    ) -> ParseLimits {
        let mut remaining = *limits;
        remaining.max_steps = limits.max_steps.saturating_sub(work.steps);
        remaining.max_tokens = limits.max_tokens.saturating_sub(work.tokens);
        remaining.max_nodes = limits.max_nodes.saturating_sub(work.nodes);
        remaining.max_inspected_bytes = limits
            .max_inspected_bytes
            .saturating_sub(work.inspected_bytes);
        remaining.max_recovery_attempts = limits
            .max_recovery_attempts
            .saturating_sub(u32::try_from(work.recovery_attempts).unwrap_or(u32::MAX));
        remaining.max_diagnostics = limits.max_diagnostics.saturating_sub(diagnostics);
        remaining
    }
}
