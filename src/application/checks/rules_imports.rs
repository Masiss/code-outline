use crate::application::relationship::{
    RelationshipEvidence, RelationshipExportKind, RelationshipImportKind, UsageForm,
};
use crate::application::types::{AppSymbolKind, ByteRange};
use crate::language::Language;

use super::helpers::{
    import_specifier_name, import_symbol, resolved_targets, target_has_export,
    target_has_namespace, target_private_declaration, target_uncertain,
};
use super::typo::{is_builtin_name, nearest_unique};
use super::{CheckEvidence, CheckFinding, CheckKind, CheckState, CheckTarget};

pub(super) fn check_import_rules(
    state: &mut CheckState<'_>,
    resolved_by_import: &[Vec<&CheckTarget<'_>>],
) {
    let path = state.path;
    let language = state.language;
    let snapshot = state.snapshot;
    let targets = state.targets;
    // Import/export and missing-module checks.
    let js_like = matches!(
        language,
        Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte
    );
    for (import, resolved) in snapshot.imports.iter().zip(resolved_by_import) {
        if resolved.is_empty() {
            let relative_module = match language {
                Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte => {
                    import.specifier.starts_with('.') || import.specifier.starts_with('/')
                }
                Language::Python => import.specifier.starts_with('.'),
                Language::C | Language::Cpp => {
                    import.kind == RelationshipImportKind::Include
                        && (import.specifier.starts_with('.') || import.specifier.contains('/'))
                }
                _ => false,
            };
            if relative_module {
                state.push(CheckFinding {
                    kind: CheckKind::MissingModule,
                    name: import.specifier.clone(),
                    range: import.range,
                    related_path: None,
                    related_range: None,
                    suggestion: None,
                    fix: None,
                    evidence: CheckEvidence::ImportFact,
                    uncertain: true,
                });
            }
            continue;
        }
        let any_uncertain = resolved.iter().any(|target| target_uncertain(target));
        if any_uncertain {
            state.coverage_uncertain = true;
            continue;
        }
        let mut missing = false;
        let mut checked = false;
        let python_package_import = language == Language::Python
            && !import.specifier.is_empty()
            && import.specifier.chars().all(|ch| ch == '.');
        if let Some(symbol) = import_symbol(import) {
            if python_package_import {
                continue;
            }
            if import.kind == RelationshipImportKind::Default && !js_like {
                continue;
            }
            checked = true;
            missing = resolved
                .iter()
                .all(|target| !target_has_export(target, symbol));
        } else if import.kind == RelationshipImportKind::WholeModule && language == Language::CSharp
        {
            let namespace = import
                .specifier
                .rsplit('.')
                .next()
                .unwrap_or(&import.specifier);
            let has_namespace_declarations = resolved.iter().any(|target| {
                target
                    .snapshot
                    .declarations
                    .iter()
                    .any(|declaration| declaration.kind == AppSymbolKind::Module)
            });
            if has_namespace_declarations {
                checked = true;
                missing = resolved
                    .iter()
                    .all(|target| !target_has_namespace(target, namespace));
            }
        }
        if checked && missing {
            let related = resolved.first().copied();
            let related_path = related.map(|target| target.path.to_owned());
            let related_range = related.and_then(|target| {
                target
                    .snapshot
                    .declarations
                    .iter()
                    .find(|declaration| declaration.name == import_specifier_name(import))
                    .map(|declaration| declaration.name_range)
                    .or_else(|| target.snapshot.exports.first().map(|export| export.range))
            });
            let suggestion = import_symbol(import).map(str::to_owned);
            state.push(CheckFinding {
                kind: CheckKind::MissingExport,
                name: import_specifier_name(import).to_owned(),
                range: import
                    .name_range
                    .or(import.local_range)
                    .unwrap_or(import.range),
                related_path,
                related_range,
                suggestion,
                fix: None,
                evidence: CheckEvidence::ImportFact,
                uncertain: resolved.len() > 1,
            });
        }
    }

    // Re-export validation: explicit `export { name } from '...'` and
    // `pub use ...` facts carry their source name and specifier.
    let js_like = matches!(
        language,
        Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte
    );
    for export in &snapshot.exports {
        let Some(specifier) = export.specifier.as_deref() else {
            continue;
        };
        if export.kind == RelationshipExportKind::Wildcard && export.name.is_some() {
            continue;
        }
        let resolved = resolved_targets(path, language, specifier, targets);
        if resolved.is_empty() {
            if js_like && (specifier.starts_with('.') || specifier.starts_with('/')) {
                state.push(CheckFinding {
                    kind: CheckKind::MissingModule,
                    name: specifier.to_owned(),
                    range: export.range,
                    related_path: None,
                    related_range: None,
                    suggestion: None,
                    fix: None,
                    evidence: CheckEvidence::ImportFact,
                    uncertain: true,
                });
            }
            continue;
        }
        if resolved.iter().any(|target| target_uncertain(target)) {
            state.coverage_uncertain = true;
            continue;
        }
        let Some(local_name) = export.name.as_deref() else {
            continue;
        };
        if resolved
            .iter()
            .all(|target| !target_has_export(target, local_name))
        {
            let related = resolved.first().copied();
            state.push(CheckFinding {
                kind: CheckKind::MissingExport,
                name: local_name.to_owned(),
                range: export.name_range.unwrap_or(export.range),
                related_path: related.map(|target| target.path.to_owned()),
                related_range: related.and_then(|target| {
                    target_private_declaration(target, local_name).map(|d| d.name_range)
                }),
                suggestion: None,
                fix: None,
                evidence: CheckEvidence::ImportFact,
                uncertain: resolved.len() > 1,
            });
        }
    }

    // C/C++ includes: an unresolved call not provided by any included header
    // is a conservative missing-declaration candidate (macros and implicit
    // declarations are not modeled, so multiple includes stay uncertain).
    if matches!(language, Language::C | Language::Cpp) {
        let include_targets: Vec<&CheckTarget<'_>> =
            resolved_by_import.iter().flatten().copied().collect();
        if !include_targets.is_empty()
            && !include_targets
                .iter()
                .any(|target| target_uncertain(target))
        {
            let mut target_candidates: Vec<(String, Option<String>, ByteRange)> = Vec::new();
            for target in &include_targets {
                for declaration in &target.snapshot.declarations {
                    if !declaration.name.starts_with(['#', '@']) {
                        target_candidates.push((
                            declaration.name.clone(),
                            Some(target.path.to_owned()),
                            declaration.name_range,
                        ));
                    }
                }
            }
            for usage in &snapshot.usages {
                if usage.form != UsageForm::Call
                    || usage.evidence != RelationshipEvidence::Unresolved
                    || is_builtin_name(language, &usage.name)
                    || snapshot
                        .declarations
                        .iter()
                        .any(|declaration| declaration.name == usage.name)
                {
                    continue;
                }
                if include_targets.iter().any(|target| {
                    target_has_export(target, &usage.name)
                        || target
                            .snapshot
                            .declarations
                            .iter()
                            .any(|declaration| declaration.name == usage.name)
                }) {
                    continue;
                }
                let suggestion = nearest_unique(&target_candidates, &usage.name)
                    .map(|index| target_candidates[index].0.clone());
                let first = include_targets[0];
                state.push(CheckFinding {
                    kind: CheckKind::MissingExport,
                    name: usage.name.clone(),
                    range: usage.range,
                    related_path: Some(first.path.to_owned()),
                    related_range: include_targets.iter().find_map(|target| {
                        target_private_declaration(target, &usage.name).map(|d| d.name_range)
                    }),
                    suggestion,
                    fix: None,
                    evidence: CheckEvidence::ImportFact,
                    uncertain: include_targets.len() > 1,
                });
            }
        }
    }

    // Qualified usage checks for namespace/whole-module imports and typo hints.
    let qualified_imports: Vec<&CheckTarget<'_>> = snapshot
        .imports
        .iter()
        .zip(resolved_by_import)
        .filter(|(import, _)| {
            matches!(
                import.kind,
                RelationshipImportKind::Namespace | RelationshipImportKind::WholeModule
            )
        })
        .flat_map(|(_, resolved)| resolved.iter().copied())
        .collect();
    let single_qualified = if snapshot.imports.len() == 1
        && qualified_imports.len() == 1
        && !qualified_imports
            .iter()
            .any(|target| target_uncertain(target))
    {
        Some(qualified_imports[0])
    } else {
        None
    };
    for usage in &snapshot.usages {
        if !usage.form.is_qualified() {
            continue;
        }
        if usage.evidence == RelationshipEvidence::LocalBinding
            || usage.evidence == RelationshipEvidence::SyntaxFact
        {
            continue;
        }
        if matches!(
            language,
            Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte
        ) || language == Language::Go
        {
            if let Some(target) = single_qualified
                && usage.evidence == RelationshipEvidence::ImportedCandidate
                && !target_has_export(target, &usage.name)
                && !is_builtin_name(language, &usage.name)
            {
                let candidates: Vec<(String, Option<String>, ByteRange)> = target
                    .snapshot
                    .declarations
                    .iter()
                    .filter(|declaration| {
                        declaration.exported
                            && matches!(
                                declaration.kind,
                                AppSymbolKind::Function | AppSymbolKind::Class
                            )
                    })
                    .map(|declaration| {
                        (
                            declaration.name.clone(),
                            Some(target.path.to_owned()),
                            declaration.name_range,
                        )
                    })
                    .collect();
                let suggestion = nearest_unique(&candidates, &usage.name)
                    .map(|index| candidates[index].0.clone());
                state.push(CheckFinding {
                    kind: CheckKind::MissingExport,
                    name: usage.name.clone(),
                    range: usage.range,
                    related_path: Some(target.path.to_owned()),
                    related_range: target_private_declaration(target, &usage.name)
                        .map(|declaration| declaration.name_range),
                    suggestion,
                    fix: None,
                    evidence: CheckEvidence::ImportFact,
                    uncertain: false,
                });
            }
        } else if matches!(language, Language::Java | Language::CSharp)
            && snapshot.imports.len() == 1
        {
            // Inherited/overloaded members are not represented, so only emit
            // a high-confidence typo hint near a unique exported member when
            // the file has one resolved import target.
            if let Some(target) = resolved_by_import.first().and_then(|resolved| {
                if resolved.len() == 1 && !target_uncertain(resolved[0]) {
                    Some(resolved[0])
                } else {
                    None
                }
            }) {
                let candidates: Vec<(String, Option<String>, ByteRange)> = target
                    .snapshot
                    .declarations
                    .iter()
                    .filter(|declaration| {
                        declaration.exported
                            && matches!(
                                declaration.kind,
                                AppSymbolKind::Function | AppSymbolKind::Class
                            )
                    })
                    .map(|declaration| {
                        (
                            declaration.name.clone(),
                            Some(target.path.to_owned()),
                            declaration.name_range,
                        )
                    })
                    .collect();
                if let Some(index) = nearest_unique(&candidates, &usage.name) {
                    let (candidate, related_path, related_range) = &candidates[index];
                    state.push(CheckFinding {
                        kind: CheckKind::PossibleTypo,
                        name: usage.name.clone(),
                        range: usage.range,
                        related_path: related_path.clone(),
                        related_range: Some(*related_range),
                        suggestion: Some(candidate.clone()),
                        fix: None,
                        evidence: CheckEvidence::LexicalCandidate,
                        uncertain: false,
                    });
                }
            }
        }
    }
}
