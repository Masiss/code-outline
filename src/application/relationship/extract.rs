//! Bounded relationship snapshot extraction from existing outline declarations
//! and the scope-aware lexical analyzer. No syntax tree or source is retained.
use super::super::types::ByteRange;
use super::lexical::{TokenStream, analyze, tokenize};
use super::types::{
    RelationshipCoverage, RelationshipEvidence, RelationshipLimits, RelationshipSnapshot,
    RelationshipUsage, UsageForm, fnv1a, language_id,
};
use crate::engine::cancel::CancelToken;
use crate::language::Language;
use crate::outline::ParseResult;
mod active;
mod declarations;
mod helpers;
mod usages;
pub(in crate::application::relationship) use declarations::{
    declarations_match_parsed, declarations_match_parsed_after_token_edit,
};
pub(super) use helpers::lexical_supported;
pub(in crate::application::relationship) use helpers::{
    declaration_exported, declaration_member, declaration_visibility,
};
mod api;
mod finish;
mod semantics;
pub(super) use active::active_snapshot_with_identity_and_tokens;
pub(super) use api::{
    lexical_snapshot, remote_name_index, remote_snapshot, snapshot, snapshot_cancellable,
};
#[allow(clippy::too_many_arguments)]
pub(super) fn snapshot_impl(
    source: &str,
    language: Language,
    parsed: &ParseResult,
    limits: RelationshipLimits,
    remote_only: bool,
    names_only: bool,
    annotate_semantics: bool,
    cancel: Option<&CancelToken>,
) -> Result<(RelationshipSnapshot, usize), super::types::RelationshipError> {
    let lexical_usages = lexical_supported(language);
    let stream: Option<TokenStream> = lexical_usages.then(|| tokenize(source, language));
    let (mut declarations, declarations_truncated) = declarations::build_declarations(
        source,
        language,
        parsed,
        limits,
        remote_only,
        names_only,
        stream.as_ref().map(|stream| stream.view()),
        cancel,
    )?;
    let mut usages = Vec::new();
    let mut usages_truncated = false;
    let mut total_usages = 0usize;
    let (
        imports,
        exports,
        mut bindings,
        imports_truncated,
        exports_truncated,
        mut bindings_truncated,
        mut returns,
        mut return_expressions,
        mut declaration_types,
        mut variables,
        mut flow,
        mut unreachable,
        mut assignments,
        mut heritage,
        mut nullable_accesses,
        semantics_truncated,
    ) = if lexical_usages {
        let stream = stream
            .as_ref()
            .expect("lexical_usages implies token stream");
        let analysis = analyze(
            source,
            language,
            stream,
            &declarations,
            limits,
            annotate_semantics,
            names_only,
            false,
            cancel,
            None,
        )?;
        let imports_truncated = analysis.imports_truncated;
        let exports_truncated = analysis.exports_truncated;
        let mut sink = usages::FullUsageSink::new();
        let (truncated, total) = usages::extract_usages(
            source,
            &declarations,
            &analysis.usages,
            limits,
            names_only,
            remote_only,
            &mut sink,
        );
        usages_truncated = truncated;
        total_usages = total;
        usages = sink.usages;
        if names_only {
            let mut names: Vec<String> = sink.unique_remote.into_keys().collect();
            names.sort_unstable();
            usages = names
                .into_iter()
                .map(|name| RelationshipUsage {
                    name,
                    range: ByteRange { start: 0, end: 0 },
                    form: UsageForm::Identifier,
                    enclosing: None,
                    target: None,
                    qualifier: Vec::new(),
                    evidence: RelationshipEvidence::Unresolved,
                    argument_count: None,
                    argument_literals:
                        crate::application::relationship::types::ArgumentLiterals::empty(),
                })
                .collect();
            declarations.clear();
        }
        let (bindings, bindings_truncated) = finish::finalize_bindings(
            source,
            analysis.bindings,
            analysis.bindings_truncated,
            remote_only,
            names_only,
            limits,
        );
        let returns = analysis.returns;
        let return_expressions = analysis.return_expressions;
        let declaration_types = analysis.declaration_types;
        let variables = analysis.variables;
        let flow = analysis.flow;
        let unreachable = analysis.unreachable;
        let assignments = analysis.assignments;
        let heritage = analysis.heritage;
        let semantics_truncated = analysis.semantics_truncated;
        (
            analysis.imports,
            analysis.exports,
            bindings,
            imports_truncated,
            exports_truncated,
            bindings_truncated,
            returns,
            return_expressions,
            declaration_types,
            variables,
            flow,
            unreachable,
            assignments,
            heritage,
            analysis.nullable_accesses,
            semantics_truncated,
        )
    } else {
        (
            Vec::new(),
            Vec::new(),
            Vec::new(),
            false,
            false,
            false,
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            false,
        )
    };
    if names_only {
        finish::clear_name_only(
            &mut bindings,
            &mut bindings_truncated,
            &mut returns,
            &mut return_expressions,
            &mut declaration_types,
            &mut variables,
            &mut flow,
            &mut unreachable,
            &mut assignments,
            &mut heritage,
            &mut nullable_accesses,
        );
    }
    if cancel.is_some_and(CancelToken::is_cancelled) {
        return Err(super::types::RelationshipError::Cancelled);
    }
    let semantics = if !remote_only && !names_only {
        finish::apply_binding_evidence(source, &bindings, &mut usages);
        if annotate_semantics {
            semantics::build_semantics(
                source,
                language,
                &declarations,
                semantics::SemanticFacts {
                    returns,
                    declaration_types,
                    variables,
                    flow,
                    unreachable,
                    assignments,
                    return_expressions,
                    heritage,
                    nullable_accesses,
                },
            )
        } else {
            None
        }
    } else {
        None
    };
    Ok((
        RelationshipSnapshot {
            language_id: language_id(language),
            source_bytes: u32::try_from(source.len()).unwrap_or(u32::MAX),
            source_fingerprint: fnv1a(source),
            declarations,
            usages,
            imports,
            exports,
            bindings,
            semantics,
            coverage: RelationshipCoverage {
                lexical_usages,
                declarations_truncated,
                usages_truncated,
                imports_truncated,
                exports_truncated,
                bindings_truncated,
                semantics_truncated,
                parse_uncertain: parsed.is_coverage_uncertain()
                    || crate::engine::regions::unsupported_region_reason(language, source)
                        .is_some(),
            },
        },
        total_usages,
    ))
}

#[cfg(test)]
mod lexical_tier_tests {
    use super::api::lexical_snapshot;
    use super::api::snapshot;
    use crate::application::relationship::delta::delta_between;
    use crate::application::relationship::types::RelationshipLimits;
    use crate::language::Language;
    use crate::outline::ParseResult;
    use crate::parse_outline;

    fn parsed(source: &str) -> ParseResult {
        parse_outline(source, Language::JavaScript).expect("outline")
    }

    #[test]
    fn lexical_snapshot_matches_full_snapshot_without_semantic_tables() {
        let before = "import { helper } from './helper.js';\nexport function add(a, b) {\n  const total = a + b;\n  return helper(total);\n}\nexport const value = add(1, 2);\n";
        let after = "import { helper } from './helper.js';\nexport function sum(a, b) {\n  const total = a + b;\n  return helper(total);\n}\nexport const value = add(1, 2);\n";
        let before_parsed = parsed(before);
        let after_parsed = parsed(after);
        let limits = RelationshipLimits::default();
        let full_before = snapshot(before, Language::JavaScript, &before_parsed, limits);
        let full_after = snapshot(after, Language::JavaScript, &after_parsed, limits);
        let lexical_before = lexical_snapshot(before, Language::JavaScript, &before_parsed, limits);
        let lexical_after = lexical_snapshot(after, Language::JavaScript, &after_parsed, limits);
        for (full, lexical) in [
            (&full_before, &lexical_before),
            (&full_after, &lexical_after),
        ] {
            assert_eq!(lexical.language_id, full.language_id);
            assert_eq!(lexical.source_bytes, full.source_bytes);
            assert_eq!(lexical.source_fingerprint, full.source_fingerprint);
            assert_eq!(lexical.declarations, full.declarations);
            assert_eq!(lexical.imports, full.imports);
            assert_eq!(lexical.exports, full.exports);
            assert_eq!(lexical.coverage, full.coverage);
            assert_eq!(lexical.usages.len(), full.usages.len());
            for (lexical_usage, full_usage) in lexical.usages.iter().zip(&full.usages) {
                assert_eq!(lexical_usage.name, full_usage.name);
                assert_eq!(lexical_usage.range, full_usage.range);
                assert_eq!(lexical_usage.form, full_usage.form);
                assert_eq!(lexical_usage.enclosing, full_usage.enclosing);
                assert_eq!(lexical_usage.target, full_usage.target);
                assert_eq!(lexical_usage.qualifier, full_usage.qualifier);
                assert_eq!(lexical_usage.evidence, full_usage.evidence);
                assert_eq!(lexical_usage.argument_count, full_usage.argument_count);
            }
            assert!(lexical.semantics.is_none());
        }
        let full_delta = delta_between(&full_before, &full_after, limits);
        let lexical_delta = delta_between(&lexical_before, &lexical_after, limits);
        assert_eq!(lexical_delta, full_delta);
    }
}
