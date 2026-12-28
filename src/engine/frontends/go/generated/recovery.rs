//! Generated Go failed-item recovery shared by fresh and session paths.

use super::*;

pub(super) fn finalize_with_recovery(
    plan: ParsePlan,
    source: &str,
    raw: &[LosslessToken],
    budget: &mut ParseBudget,
    outcome: BoundEntryOutcome,
) -> Result<BoundEntryOutcome, &'static str> {
    let artifacts = artifacts();
    let mut outcome = finalize_item(plan, outcome)?;
    if plan == ParsePlan::FullSyntax
        && outcome.status != ParseStatus::Complete
        && outcome.node.kind == artifacts.binding.recovery.error_node_kind
        && let Some(closes) =
            crate::engine::frontends::shared::recovery_tokens::unmatched_closing_tokens(
                artifacts,
                source,
                raw,
                |text| GoLexer::tokenize(text),
            )
            .map_err(|()| "go_generated_recovery_mapping")?
        && let Ok(mut mapped) = map_tokens_with(source, raw)
    {
        mapped.extend(closes);
        let closed = parse_bound_entry_fused_validated_with_resolver(
            artifacts.validated_entry(),
            source,
            &mapped,
            budget,
            &artifacts.fused,
            Some(&GO_CONVERSION_PREFERENCE),
        )?;
        let width = raw
            .iter()
            .try_fold(0u32, |sum, token| sum.checked_add(token.width()));
        if width == Some(closed.node.width)
            && closed.node.kind != artifacts.binding.recovery.error_node_kind
            && closed.ambiguity.is_none()
            && !matches!(
                closed.status,
                ParseStatus::Partial(_) | ParseStatus::Cancelled | ParseStatus::ResourceExceeded(_)
            )
        {
            outcome = finalize_item(plan, closed)?;
            if outcome.status == ParseStatus::Complete {
                outcome.status = ParseStatus::Recovered;
                outcome.diagnostics.push(CoreDiagnostic::new(
                    DiagnosticKind::MissingToken,
                    Span::new(
                        raw.last().map_or(0, |token| token.span.end),
                        raw.last().map_or(0, |token| token.span.end),
                    ),
                ));
            }
        }
    }
    if plan == ParsePlan::FullSyntax {
        apply_failed_function_kind(artifacts, source, raw, &mut outcome);
    }
    Ok(outcome)
}

fn apply_failed_function_kind(
    artifacts: &'static GeneratedArtifacts,
    source: &str,
    raw: &[LosslessToken],
    outcome: &mut BoundEntryOutcome,
) {
    if outcome.status == ParseStatus::Complete
        || outcome.node.kind != artifacts.binding.recovery.error_node_kind
    {
        return;
    }
    let mut syntax = raw
        .iter()
        .filter(|token| !token.is_trivia())
        .map(|token| token.text(source));
    if syntax.next() != Some("func") {
        return;
    }
    let kind = if syntax.next() == Some("(") {
        artifacts.node_kind("method_declaration")
    } else {
        artifacts.node_kind("function_declaration")
    };
    let flags = outcome.node.flags | NodeFlags::RECOVERED;
    outcome.node = Arc::new(GreenNode::new(
        kind,
        outcome.node.width,
        flags,
        outcome.node.children.clone(),
    ));
}
