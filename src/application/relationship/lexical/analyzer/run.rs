use super::super::super::types::{RelationshipError, RelationshipImportKind};
use super::*;

pub(in crate::application::relationship) fn analyze<'a>(
    source: &'a str,
    language: Language,
    declarations: &[RelationshipDeclaration],
    limits: RelationshipLimits,
    annotate_semantics: bool,
    cancel: Option<&CancelToken>,
) -> Result<Analysis<'a>, RelationshipError> {
    let stream = tokenize(source, language);
    let tokens = &stream.tokens;
    let import_scan = scan_imports(source, language, &stream);
    let mut import_bindings: HashMap<String, ()> = HashMap::new();
    for import in &import_scan.imports {
        if let Some(local) = &import.local_name {
            import_bindings.insert(local.clone(), ());
        }
    }
    let mut imports = Vec::new();
    let mut imports_truncated = false;
    for import in &import_scan.imports {
        if imports.len() >= limits.max_imports_per_file {
            imports_truncated = true;
            break;
        }
        let long_name = import.specifier.len() > limits.max_name_bytes
            || import
                .imported_name
                .as_ref()
                .is_some_and(|name| name.len() > limits.max_name_bytes)
            || import
                .local_name
                .as_ref()
                .is_some_and(|name| name.len() > limits.max_name_bytes);
        if long_name {
            imports_truncated = true;
            continue;
        }
        if import.kind == RelationshipImportKind::SideEffect || import.local_name.is_none() {
            // Still retained as a side-effect/include fact below.
        }
        imports.push(import.clone());
    }
    let mut exports = Vec::new();
    let mut exports_truncated = false;
    for export in &import_scan.exports {
        if exports.len() >= limits.max_exports_per_file {
            exports_truncated = true;
            break;
        }
        let long_name = export.exported_name.len() > limits.max_name_bytes
            || export
                .name
                .as_ref()
                .is_some_and(|name| name.len() > limits.max_name_bytes)
            || export
                .specifier
                .as_ref()
                .is_some_and(|specifier| specifier.len() > limits.max_name_bytes);
        if long_name {
            exports_truncated = true;
            continue;
        }
        exports.push(export.clone());
    }
    let mut skipped = vec![false; tokens.len()];
    for (start, end) in &import_scan.skipped {
        let start = (*start).min(skipped.len());
        let end = (*end).min(skipped.len());
        for slot in &mut skipped[start..end] {
            *slot = true;
        }
    }
    let mut analyzer = Analyzer::new(
        source,
        language,
        tokens,
        declarations,
        skipped,
        import_bindings,
        limits,
        cancel.cloned(),
    );
    if cancel.is_some_and(CancelToken::is_cancelled) {
        return Err(RelationshipError::Cancelled);
    }
    analyzer.run();
    if cancel.is_some_and(CancelToken::is_cancelled) {
        return Err(RelationshipError::Cancelled);
    }
    let mut nested_ranges = std::mem::take(&mut analyzer.nested_ranges);
    nested::collect_closure_ranges(source, language, tokens, declarations, &mut nested_ranges);
    let (returns, return_expressions, returns_truncated) = if annotate_semantics {
        returns::collect_returns(source, language, tokens, declarations, &nested_ranges)
    } else {
        (Vec::new(), Vec::new(), false)
    };
    let mut usages = setup::merge_site_usages(
        source,
        language,
        tokens,
        declarations,
        &imports,
        limits,
        analyzer.usages,
    );
    let mut bindings = analyzer.bindings;
    bindings.sort_by_key(|binding| (binding.range.start, binding.range.end));
    annotations::annotate_bindings(source, language, tokens, &mut bindings);
    let declaration_types =
        annotations::annotate_declarations(source, language, tokens, declarations);
    let variables =
        annotations::collect_variable_facts(source, language, tokens, &bindings, declarations);
    if cancel.is_some_and(CancelToken::is_cancelled) {
        return Err(RelationshipError::Cancelled);
    }
    let (flow, unreachable, assignments, heritage, nullable_accesses, semantics_truncated) =
        if annotate_semantics {
            let (assignments, assignments_truncated) = values::collect_assignments(
                source,
                language,
                tokens,
                &bindings,
                declarations,
                cancel,
            );
            if cancel.is_some_and(CancelToken::is_cancelled) {
                return Err(RelationshipError::Cancelled);
            }
            let control = control::collect_control_flow(source, language, tokens, declarations);
            let (heritage, heritage_truncated) =
                heritage::collect_heritage(source, language, tokens, declarations);
            let (nullable_accesses, nullable_truncated) = nullable::collect_nullable_accesses(
                source,
                language,
                tokens,
                &bindings,
                &variables,
                declarations,
                &usages,
            );
            values::infer_argument_types(
                source,
                tokens,
                &bindings,
                declarations,
                &variables,
                &assignments,
                &mut usages,
            );
            (
                control.flow,
                control.unreachable,
                assignments,
                heritage,
                nullable_accesses,
                returns_truncated
                    || control.truncated
                    || assignments_truncated
                    || heritage_truncated
                    || nullable_truncated,
            )
        } else {
            (
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                returns_truncated,
            )
        };
    Ok(Analysis {
        usages,
        imports,
        exports,
        bindings,
        returns,
        return_expressions,
        declaration_types,
        variables,
        flow,
        unreachable,
        assignments,
        heritage,
        nullable_accesses,
        imports_truncated,
        exports_truncated,
        bindings_truncated: analyzer.bindings_truncated,
        semantics_truncated,
    })
}
