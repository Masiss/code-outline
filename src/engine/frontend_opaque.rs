//! Explicit opaque-region extraction shared by the parse driver and sessions.

use crate::engine::frontend::{OpaqueRegion, OpaqueRegionKind};
use crate::engine::schema::{NodeFlags, TOKEN_ERROR, TokenFlags};
use crate::engine::tree::CoreTree;

/// Collect explicit descriptors for opaque nodes/tokens in source order.
#[must_use]
pub fn collect_opaque_regions(tree: &CoreTree) -> Vec<OpaqueRegion> {
    let mut regions: Vec<OpaqueRegion> = Vec::new();
    for item in tree.walk() {
        match item {
            crate::engine::tree::WalkItem::Node { flags, span, .. }
                if flags.contains(NodeFlags::OPAQUE) =>
            {
                if regions
                    .iter()
                    .any(|region| span.start >= region.span.start && span.end <= region.span.end)
                {
                    continue;
                }
                regions.push(OpaqueRegion {
                    span,
                    kind: OpaqueRegionKind::ProjectionCut,
                    reason: "opaque_projection_region",
                });
            }
            crate::engine::tree::WalkItem::Token {
                flags,
                span,
                kind,
                token,
                ..
            } if flags.contains(TokenFlags::OPAQUE) && token.width > 0 => {
                if regions
                    .iter()
                    .any(|region| span.start >= region.span.start && span.end <= region.span.end)
                {
                    continue;
                }
                regions.push(OpaqueRegion {
                    span,
                    kind: if kind == TOKEN_ERROR {
                        OpaqueRegionKind::ExcludedGap
                    } else {
                        OpaqueRegionKind::OpaqueToken
                    },
                    reason: if kind == TOKEN_ERROR {
                        "excluded_gap"
                    } else {
                        "opaque_token"
                    },
                });
            }
            _ => {}
        }
    }
    regions
}
