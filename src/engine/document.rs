//! Shared document execution orchestration.
//!
//! The module driver owns item/session execution and calls [`try_fast_document`]
//! for an optional whole-document plan. Generated grammar frontends implement
//! [`GeneratedDocumentLanguage`] and route both full-syntax and projected plans
//! through one orchestration path here, keeping clean/recovered/prefix decisions,
//! accounting, and projection lifecycle in one owner.

use crate::engine::budget::ParseBudget;
use crate::engine::diagnostics::ParseStatus;
use crate::engine::lex::LosslessToken;
use crate::engine::parse_plan::DocumentParse;
use crate::engine::schema::NodeFlags;
use crate::engine::tree::{GreenChild, GreenNode};
use std::sync::Arc;

/// Try an optional frontend whole-document parser on a speculative budget.
/// Failure (unsupported, resource limit, dirty/partial source, or structural
/// mismatch) returns `None` without mutating the caller's budget, so the
/// normal top-item driver produces byte-for-byte identical fallback results.
pub(crate) fn try_fast_document<F>(
    parse_document: F,
    tokens: &[LosslessToken],
    eligible: bool,
    budget: &mut ParseBudget,
) -> Option<DocumentParse>
where
    F: FnOnce(&mut ParseBudget) -> Option<Result<DocumentParse, &'static str>>,
{
    if !eligible || tokens.is_empty() {
        return None;
    }
    let mut speculative = budget.clone();
    let mut document = parse_document(&mut speculative)?.ok()?;
    if let Some(resume) = document.resume_token {
        if resume == 0
            || resume >= tokens.len()
            || !matches!(
                document.status,
                ParseStatus::Complete | ParseStatus::Recovered
            )
            || (document.status == ParseStatus::Complete && !document.diagnostics.is_empty())
            || !document.ambiguity_forests.is_empty()
            || document.children.is_empty()
        {
            return None;
        }
        let width = document.children.iter().try_fold(0u32, |sum, child| {
            let child_width = match child {
                GreenChild::Token(token) => token.width,
                GreenChild::Node { node, .. } => node.width,
            };
            sum.checked_add(child_width)
        })?;
        if width != tokens[resume].span.start {
            return None;
        }
    }
    for child in &mut document.children {
        if let GreenChild::Node { node, .. } = child {
            *node = mark_top_item(Arc::clone(node));
        }
    }
    *budget = speculative;
    Some(document)
}

pub(crate) fn mark_top_item(mut node: Arc<GreenNode>) -> Arc<GreenNode> {
    if node.is_top_item() {
        return node;
    }
    if let Some(inner) = Arc::get_mut(&mut node) {
        inner.flags |= NodeFlags::TOP_ITEM;
        return node;
    }
    let flags = node.flags | NodeFlags::TOP_ITEM;
    Arc::new(GreenNode::new(
        node.kind,
        node.width,
        flags,
        node.children.clone(),
    ))
}

pub(crate) fn apply_item_status_flags(
    mut node: Arc<GreenNode>,
    status: ParseStatus,
) -> Arc<GreenNode> {
    let added = match status {
        ParseStatus::Complete => NodeFlags::NONE,
        ParseStatus::Recovered => NodeFlags::RECOVERED,
        ParseStatus::Partial(_) | ParseStatus::Cancelled | ParseStatus::ResourceExceeded(_) => {
            NodeFlags::PARTIAL | NodeFlags::RECOVERED
        }
        ParseStatus::Unsupported(_) => NodeFlags::PARTIAL,
    };
    if added.is_empty() || (node.flags | added) == node.flags {
        return node;
    }
    if let Some(inner) = Arc::get_mut(&mut node) {
        inner.flags |= added;
        return node;
    }
    let flags = node.flags | added;
    Arc::new(GreenNode::new(
        node.kind,
        node.width,
        flags,
        node.children.clone(),
    ))
}

#[cfg(feature = "grammar-dev")]
mod generated;
#[cfg(feature = "grammar-dev")]
mod generated_validation;

#[cfg(feature = "grammar-dev")]
pub use generated::parse_generated_document;
#[cfg(feature = "grammar-dev")]
pub(crate) use generated::{
    GeneratedDocumentContext, GeneratedDocumentLanguage, parse_generated_document_with,
};
