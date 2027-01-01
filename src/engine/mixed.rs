//! Mixed-language document regions: embedded region descriptors, parse routing
//! to registered frontends through included-range/source-map contracts, and
//! precise mapping of embedded query captures back to original coordinates.

use crate::engine::api::{Engine, ParseRequest};
use crate::engine::budget::{ParseBudget, ParseLimits};
use crate::engine::diagnostics::ParseStatus;
use crate::engine::facts::{DeclarationContext, DeclarationFacts};
use crate::engine::frontend::{CoreParseResult, EngineError, Frontend, ParsePlan, SourceSegment};
use crate::engine::query::{Capture, SyntaxQuery, query};
pub use crate::engine::regions::{DocumentRegion, EmbeddedRegionKind};
use crate::engine::source::{IncludedRange, SourceIdentity, YieldContract};
use crate::span::Span;

/// Result of routing one region to its embedded frontend.
#[derive(Clone, Debug)]
pub struct EmbeddedParse {
    pub region: DocumentRegion,
    pub result: Option<CoreParseResult>,
    pub unsupported: Option<&'static str>,
}

/// Document-level parse plus independently parsed embedded regions.
#[derive(Clone, Debug)]
pub struct MixedDocument {
    pub document: CoreParseResult,
    pub regions: Vec<EmbeddedParse>,
    /// Source identity for the exact document from which all parses were built.
    pub source_identity: SourceIdentity,
}

/// A query capture routed from an embedded parse result into original source
/// coordinates using its source map.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RoutedCapture {
    pub region_index: usize,
    pub language_id: &'static str,
    pub name: String,
    pub span: Span,
    pub original_span: Option<Span>,
}

/// Map a span in concatenated selected/virtual coordinates back to original
/// source coordinates. A span crossing a segment boundary returns `None`
/// because no single original interval represents it.
#[must_use]
pub fn map_selected_span(source_map: &[SourceSegment], span: Span) -> Option<Span> {
    if span.start > span.end {
        return None;
    }
    for segment in source_map {
        let doc = segment.document_span;
        let inside = if span.start == span.end {
            span.start >= doc.start && span.start <= doc.end
        } else {
            span.start >= doc.start && span.end <= doc.end
        };
        if inside {
            let start = segment
                .original_span
                .start
                .saturating_add(span.start.saturating_sub(doc.start));
            let end = segment
                .original_span
                .start
                .saturating_add(span.end.saturating_sub(doc.start));
            return Some(Span::new(start, end));
        }
    }
    None
}

/// Route the document and each embedded region through registered frontends.
/// Region payloads are parsed with the existing included-range/SelectedRanges
/// contract so their source maps remain the single precise mapping authority.
/// Document and embedded parses share the request's work budgets; later regions
/// are marked unsupported after any parse reports resource exhaustion.
pub fn parse_mixed(
    frontend: &dyn Frontend,
    source: &str,
    plan: ParsePlan,
    limits: ParseLimits,
) -> Result<MixedDocument, EngineError> {
    let document = crate::engine::frontend::parse(frontend, source, plan, limits)?;
    let mut used_work = document.work.clone();
    let mut diagnostic_count = u32::try_from(document.diagnostics.len()).unwrap_or(u32::MAX);
    let mut resource_exhausted = matches!(&document.status, ParseStatus::ResourceExceeded(_));
    let mut regions = Vec::new();
    for region in frontend.document_regions(source) {
        let mut unsupported = region.unsupported;
        let mut result = None;
        if resource_exhausted {
            if region.language_id.is_some()
                && region.content_span.start < region.content_span.end
                && unsupported.is_none()
            {
                unsupported = Some("parse_resource_limit_exceeded");
            }
        } else if let Some(language_id) = region.language_id
            && region.content_span.start < region.content_span.end
        {
            let region_limits =
                crate::engine::api::remaining_limits(&limits, &used_work, diagnostic_count);
            if language_id == "css" {
                #[cfg(feature = "grammar-dev")]
                {
                    let selected = &source
                        [region.content_span.start as usize..region.content_span.end as usize];
                    match crate::engine::frontend::parse(
                        crate::engine::frontends::component::style::frontend(),
                        selected,
                        plan,
                        region_limits,
                    ) {
                        Ok(mut parsed) => {
                            parsed.source_map = vec![SourceSegment {
                                document_span: Span::new(0, selected.len() as u32),
                                original_span: region.content_span,
                            }];
                            used_work.merge(&parsed.work);
                            diagnostic_count = diagnostic_count.saturating_add(
                                u32::try_from(parsed.diagnostics.len()).unwrap_or(u32::MAX),
                            );
                            resource_exhausted =
                                matches!(&parsed.status, ParseStatus::ResourceExceeded(_));
                            result = Some(parsed);
                        }
                        Err(_) => unsupported = Some("embedded_frontend_parse_error"),
                    }
                }
                #[cfg(not(feature = "grammar-dev"))]
                {
                    let _ = (plan, limits);
                    unsupported = Some("embedded_frontend_parse_error");
                }
            } else {
                let included = [IncludedRange {
                    span: region.content_span,
                }];
                let request = ParseRequest {
                    language_id,
                    source,
                    plan,
                    limits: region_limits,
                    included_ranges: &included,
                    yield_contract: YieldContract::SelectedRanges,
                };
                match Engine::new().parse(&request) {
                    Ok(parsed) => {
                        used_work.merge(&parsed.work);
                        diagnostic_count = diagnostic_count.saturating_add(
                            u32::try_from(parsed.diagnostics.len()).unwrap_or(u32::MAX),
                        );
                        resource_exhausted =
                            matches!(&parsed.status, ParseStatus::ResourceExceeded(_));
                        result = Some(parsed);
                    }
                    Err(_) => unsupported = Some("embedded_frontend_parse_error"),
                }
            }
        } else if region.kind != EmbeddedRegionKind::Template
            && region.language_id.is_none()
            && unsupported.is_none()
        {
            unsupported = Some("embedded_language_not_qualified");
        }
        regions.push(EmbeddedParse {
            region,
            result,
            unsupported,
        });
    }
    Ok(MixedDocument {
        document,
        regions,
        source_identity: SourceIdentity::from_source(source),
    })
}

impl MixedDocument {
    /// Lower declaration facts from the owned document tree while reusing
    /// matching embedded region parses from this same request.
    ///
    /// The source identity must match the parse request that built this
    /// document. The budget is seeded with the document and region parse work,
    /// then reused regions add no duplicate parse work; a mismatched language,
    /// plan, content span, clean-tree requirement or exhausted limit returns
    /// `None`. No cache survives this call.
    #[must_use]
    pub fn declaration_facts(
        &self,
        frontend: &dyn Frontend,
        source: &str,
        limits: ParseLimits,
    ) -> Option<DeclarationFacts> {
        if self.source_identity != SourceIdentity::from_source(source)
            || self.document.language_id != frontend.spec().id
            || self.document.plan != ParsePlan::FullSyntax
            || self.document.status != ParseStatus::Complete
            || !self.document.diagnostics.is_empty()
            || !self.document.ambiguity_forests.is_empty()
            || !self.document.opaque_regions.is_empty()
        {
            return None;
        }
        let mut budget = ParseBudget::new(limits, source.len());
        let mut prior = self.document.work.clone();
        for embedded in &self.regions {
            if let Some(result) = embedded.result.as_ref() {
                prior.merge(&result.work);
            }
        }
        if !budget.merge_work(&prior) {
            return None;
        }
        let context = DeclarationContext::from_embedded_regions(&self.regions);
        let facts = crate::engine::facts::declaration_facts_from_tree_with_budget_and_context(
            frontend,
            source,
            &self.document.tree,
            &mut budget,
            Some(&context),
        )?;
        Some(DeclarationFacts {
            facts,
            work: budget.counters(),
        })
    }

    /// Execute a structural query against regions routed to `language_id`,
    /// mapping every capture back to original source coordinates.
    #[must_use]
    pub fn query_embedded(&self, syntax: &SyntaxQuery, language_id: &str) -> Vec<RoutedCapture> {
        let mut routed = Vec::new();
        for (region_index, embedded) in self.regions.iter().enumerate() {
            let Some(result) = &embedded.result else {
                continue;
            };
            let Some(region_language) = embedded.region.language_id else {
                continue;
            };
            if region_language != language_id {
                continue;
            }
            for capture in query(&result.tree, syntax) {
                let original_span = map_selected_span(&result.source_map, capture.span);
                routed.push(RoutedCapture {
                    region_index,
                    language_id: region_language,
                    name: capture.name,
                    span: capture.span,
                    original_span,
                });
            }
        }
        routed
    }

    /// Execute a query against the document-level tree.
    #[must_use]
    pub fn query_document(&self, syntax: &SyntaxQuery) -> Vec<Capture> {
        query(&self.document.tree, syntax)
    }
}
