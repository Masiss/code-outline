//! Direct extraction into the compact active snapshot used by the scale
//! relationship index. Reuses the same declaration builder, lexical analyzer,
//! shared usage resolver and binding-evidence rules as full snapshots, but
//! never materializes wide RelationshipUsage/declaration vertices or retains
//! the token stream after analysis.

use std::collections::BTreeSet;

use super::super::active_snapshot::{
    ActiveBinding, ActiveDeclaration, ActiveSnapshot, ActiveUsage,
};
use super::super::lexical::{Analysis, RawUsage, analyze, tokenize_with_runtime_tokens};
use super::super::types::{
    RelationshipCoverage, RelationshipEvidence, RelationshipLimits, UsageForm,
};
use super::usages::{UsageResolver, UsageSink};
use super::{declarations, finish, lexical_supported};
use crate::application::source_identity::SourceIdentity;
use crate::application::types::ByteRange;

struct CompactUsageSink {
    usages: Vec<ActiveUsage>,
    remote_names: BTreeSet<String>,
}

impl UsageSink for CompactUsageSink {
    fn push_usage(
        &mut self,
        raw: &RawUsage<'_>,
        form: UsageForm,
        enclosing: Option<u32>,
        target: Option<u32>,
        evidence: RelationshipEvidence,
        remote_eligible: bool,
    ) {
        self.usages.push(ActiveUsage::new(
            ByteRange {
                start: raw.start,
                end: raw.end,
            },
            target,
            enclosing,
            form,
            evidence,
            !raw.qualifier.is_empty(),
        ));
        if remote_eligible {
            self.remote_names.insert(raw.name.to_owned());
        }
    }

    fn push_remote_name(&mut self, name: &str) {
        self.remote_names.insert(name.to_owned());
    }
}

fn apply_binding_evidence_compact(
    source: &str,
    bindings: &[super::super::lexical::RawBinding],
    usages: &mut [ActiveUsage],
) {
    let mut by_name: std::collections::HashMap<&str, Vec<(u32, u32)>> =
        std::collections::HashMap::new();
    for binding in bindings {
        let Some(name) = source.get(binding.range.start as usize..binding.range.end as usize)
        else {
            continue;
        };
        let start = binding.range.start.max(binding.scope_range.start);
        by_name
            .entry(name)
            .or_default()
            .push((start, binding.scope_range.end));
    }
    for entries in by_name.values_mut() {
        entries.sort_unstable_by_key(|entry| entry.0);
        let mut max_end = 0u32;
        for entry in entries.iter_mut() {
            max_end = max_end.max(entry.1);
            entry.1 = max_end;
        }
    }
    for usage in usages.iter_mut() {
        if usage.form().is_qualified()
            || matches!(
                usage.evidence(),
                RelationshipEvidence::LocalBinding | RelationshipEvidence::ImportedCandidate
            )
        {
            continue;
        }
        let range = usage.range();
        let Some(name) = source.get(range.start as usize..range.end as usize) else {
            continue;
        };
        let Some(entries) = by_name.get(name) else {
            continue;
        };
        if finish::binding_scope_contains(entries, range.start, range.end) {
            usage.mark_local_binding();
        }
    }
}

/// Extract a compact active snapshot and its sorted distinct remote-eligible
/// usage names without building a full `RelationshipSnapshot`.
#[cfg(test)]
pub(in crate::application::relationship) fn active_snapshot(
    source: &str,
    language: crate::language::Language,
    parsed: &crate::outline::ParseResult,
    limits: RelationshipLimits,
) -> (ActiveSnapshot, Vec<String>) {
    let source_identity = SourceIdentity::from_source(source);
    active_snapshot_with_identity(source, language, parsed, limits, source_identity)
}

#[cfg(test)]
pub(in crate::application::relationship) fn active_snapshot_with_identity(
    source: &str,
    language: crate::language::Language,
    parsed: &crate::outline::ParseResult,
    limits: RelationshipLimits,
    source_identity: SourceIdentity,
) -> (ActiveSnapshot, Vec<String>) {
    active_snapshot_with_identity_and_tokens(
        source,
        language,
        parsed,
        limits,
        source_identity,
        None,
    )
}

pub(in crate::application::relationship) fn active_snapshot_with_identity_and_tokens(
    source: &str,
    language: crate::language::Language,
    parsed: &crate::outline::ParseResult,
    limits: RelationshipLimits,
    source_identity: SourceIdentity,
    runtime_tokens: Option<&[crate::engine::lex::LosslessToken]>,
) -> (ActiveSnapshot, Vec<String>) {
    let lexical_usages = lexical_supported(language);
    let stream =
        lexical_usages.then(|| tokenize_with_runtime_tokens(source, language, runtime_tokens));
    let (declarations, declarations_truncated) = declarations::build_declarations(
        source,
        language,
        parsed,
        limits,
        false,
        false,
        true,
        stream.as_ref().map(|stream| stream.view()),
        None,
    )
    .expect("non-cancellable active extraction cannot be cancelled");

    let mut compact_usages = Vec::new();
    let mut remote_names = Vec::new();
    let mut compact_bindings = Vec::new();
    let mut import_ranges = Vec::new();
    let mut export_ranges = Vec::new();
    let mut usages_truncated = false;
    let mut bindings_truncated = false;
    let mut imports_truncated = false;
    let mut exports_truncated = false;
    let mut semantics_truncated = false;

    if lexical_usages {
        let mut sink = CompactUsageSink {
            usages: Vec::new(),
            remote_names: BTreeSet::new(),
        };
        let mut resolver = UsageResolver::new(source, &declarations, false, false);
        let analysis = {
            let mut consumer = |raw: RawUsage<'_>| {
                resolver.resolve(&raw, limits, &mut sink);
            };
            analyze(
                source,
                language,
                stream
                    .as_ref()
                    .expect("lexical_usages implies token stream"),
                &declarations,
                limits,
                false,
                false,
                true,
                None,
                Some(&mut consumer),
            )
            .expect("non-cancellable active extraction cannot be cancelled")
        };
        drop(stream);
        let Analysis {
            imports,
            exports,
            import_ranges: analysis_import_ranges,
            export_ranges: analysis_export_ranges,
            bindings: raw_bindings,
            imports_truncated: import_truncated,
            exports_truncated: export_truncated,
            bindings_truncated: binding_truncated,
            semantics_truncated: semantics_truncated_flag,
            ..
        } = analysis;
        usages_truncated = resolver.usages_truncated();
        compact_usages = sink.usages;
        compact_usages.shrink_to_fit();
        remote_names = sink.remote_names.into_iter().collect();
        imports_truncated = import_truncated;
        exports_truncated = export_truncated;
        semantics_truncated = semantics_truncated_flag;
        debug_assert!(imports.is_empty() && exports.is_empty());
        import_ranges = analysis_import_ranges;
        export_ranges = analysis_export_ranges;
        let mut kept_raw: Vec<super::super::lexical::RawBinding> = Vec::new();
        let mut bindings_truncated_compact = binding_truncated;
        for raw in raw_bindings {
            if kept_raw.len() >= limits.max_bindings_per_file {
                bindings_truncated_compact = true;
                break;
            }
            let Some(name) = source.get(raw.range.start as usize..raw.range.end as usize) else {
                bindings_truncated_compact = true;
                continue;
            };
            if name.len() > limits.max_name_bytes {
                bindings_truncated_compact = true;
                continue;
            }
            kept_raw.push(raw);
        }
        bindings_truncated = bindings_truncated_compact;
        apply_binding_evidence_compact(source, &kept_raw, &mut compact_usages);
        compact_bindings = kept_raw
            .into_iter()
            .map(|raw| ActiveBinding::from_range(raw.range))
            .collect();
    }

    let mut active_declarations = Vec::with_capacity(declarations.len());
    for declaration in declarations {
        active_declarations.push(
            ActiveDeclaration::from_full(source, &declaration)
                .expect("declaration name matches source span"),
        );
    }
    let coverage = RelationshipCoverage {
        lexical_usages,
        declarations_truncated,
        usages_truncated,
        imports_truncated,
        exports_truncated,
        bindings_truncated,
        semantics_truncated,
        parse_uncertain: !parsed.diagnostics.is_empty(),
    };
    let snapshot = ActiveSnapshot::from_columns(
        u32::try_from(source.len()).unwrap_or(u32::MAX),
        source_identity.fingerprint(),
        coverage,
        active_declarations,
        compact_usages,
        compact_bindings,
        import_ranges,
        export_ranges,
    );
    (snapshot, remote_names)
}

#[cfg(test)]
mod tests {
    use super::super::lexical_snapshot;
    use super::*;
    use crate::application::relationship::types::RelationshipLimits;
    use crate::language::Language;
    use crate::parse_outline;

    fn check(source: &str, language: Language, limits: RelationshipLimits) {
        let parsed = parse_outline(source, language).unwrap();
        let full = lexical_snapshot(source, language, &parsed, limits);
        let (compact, remote_names) = active_snapshot(source, language, &parsed, limits);
        assert!(compact.matches_full_lexical(source, &full));
        let mut expected: Vec<String> = full
            .usages
            .iter()
            .filter(|usage| {
                usage.target.is_none()
                    && (!usage.form.is_qualified()
                        || usage.evidence == RelationshipEvidence::ImportedCandidate)
                    && !matches!(
                        usage.evidence,
                        RelationshipEvidence::SyntaxFact
                            | RelationshipEvidence::QualifiedCandidate
                            | RelationshipEvidence::LocalBinding
                    )
            })
            .map(|usage| usage.name.clone())
            .collect();
        expected.sort_unstable();
        expected.dedup();
        assert_eq!(remote_names, expected);
    }

    #[test]
    fn direct_compact_extraction_matches_full_lexical_snapshot() {
        let js = "import { helper, other as alias } from './helper.js';\n\
export class Box {\n  method(value) { return helper(value) + value; }\n}\n\
export function run(parameter) {\n  const local = parameter + 1;\n  let obj = new Box();\n  return obj.method(alias) + local + missing;\n}\n";
        let python = "import helper\nclass Box:\n    def method(self, value):\n        local = value + 1\n        return helper(local)\n\ndef run(parameter):\n    return Box().method(parameter) + missing\n";
        for limits in [
            RelationshipLimits::default(),
            RelationshipLimits {
                max_usages_per_file: 3,
                max_declarations_per_file: 2,
                max_bindings_per_file: 1,
                ..RelationshipLimits::default()
            },
        ] {
            check(js, Language::JavaScript, limits);
            check(python, Language::Python, limits);
        }
    }
}
