use super::super::super::decl_ref::DeclarationRef;
use super::super::super::types::{RelationshipError, RelationshipImportKind};
use super::*;

#[allow(clippy::too_many_arguments)]
pub(in crate::application::relationship) fn analyze<'a, 'c, D: DeclarationRef>(
    source: &'a str,
    language: Language,
    stream: &TokenStream,
    declarations: &[D],
    limits: RelationshipLimits,
    annotate_semantics: bool,
    names_only: bool,
    compact_ranges: bool,
    cancel: Option<&CancelToken>,
    usage_consumer: Option<&'c mut dyn FnMut(RawUsage<'a>)>,
) -> Result<Analysis<'a>, RelationshipError> {
    let tokens = stream.view();
    let import_scan = scan_imports(source, language, stream);
    let mut import_bindings: HashMap<String, ()> = HashMap::new();
    for import in &import_scan.imports {
        if let Some(local) = &import.local_name {
            import_bindings.insert(local.clone(), ());
        }
    }
    let mut imports = Vec::new();
    let mut import_ranges = Vec::new();
    let mut site_name_ranges = Vec::new();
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
        if compact_ranges {
            import_ranges.push(import.range);
        } else {
            imports.push(import.clone());
        }
        if let Some(range) = import.name_range {
            site_name_ranges.push(range);
        }
    }
    let mut exports = Vec::new();
    let mut export_ranges = Vec::new();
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
        if compact_ranges {
            export_ranges.push(export.range);
        } else {
            exports.push(export.clone());
        }
    }
    let mut skipped = vec![false; tokens.len()];
    for (start, end) in &import_scan.skipped {
        let start = (*start).min(skipped.len());
        let end = (*end).min(skipped.len());
        for slot in &mut skipped[start..end] {
            *slot = true;
        }
    }
    let site_usages = setup::site_usages(source, &site_name_ranges, limits);
    let usage_capacity = if usage_consumer.is_some() {
        0
    } else {
        tokens
            .iter()
            .zip(&skipped)
            .filter(|(token, skipped)| {
                !**skipped
                    && token.kind == super::super::token::TokenKind::Ident
                    && !is_keyword(language, token.text(source))
            })
            .count()
            + site_usages.len()
    };
    let mut analyzer = Analyzer::new(
        source,
        language,
        tokens,
        declarations,
        skipped,
        import_bindings,
        limits,
        !names_only,
        usage_capacity,
        cancel.cloned(),
        usage_consumer,
    );
    analyzer.prepare_site_usages(site_usages);
    if cancel.is_some_and(CancelToken::is_cancelled) {
        return Err(RelationshipError::Cancelled);
    }
    analyzer.run();
    analyzer.drain_site_usages();
    if cancel.is_some_and(CancelToken::is_cancelled) {
        return Err(RelationshipError::Cancelled);
    }
    let mut nested_ranges = std::mem::take(&mut analyzer.nested_ranges);
    let full_declarations = D::full_declarations(declarations);
    let (returns, return_expressions, returns_truncated) = if annotate_semantics {
        let declarations = full_declarations.expect("semantic analysis requires full declarations");
        nested::collect_closure_ranges(source, language, tokens, declarations, &mut nested_ranges);
        returns::collect_returns(source, language, tokens, declarations, &nested_ranges)
    } else {
        (Vec::new(), Vec::new(), false)
    };
    let mut usages = analyzer.usages;
    let mut bindings = analyzer.bindings;
    bindings.sort_by_key(|binding| (binding.range.start, binding.range.end));
    // Compact remote name/index and remote snapshot extraction discard binding
    // annotations, declaration types and variable facts; computing them only
    // for full snapshots avoids duplicate semantic work on scale indexing.
    let (declaration_types, variables) = if annotate_semantics {
        let declarations = full_declarations.expect("semantic analysis requires full declarations");
        annotations::annotate_bindings(source, language, tokens, &mut bindings);
        (
            annotations::annotate_declarations(source, language, tokens, declarations),
            annotations::collect_variable_facts(source, language, tokens, &bindings, declarations),
        )
    } else {
        (Vec::new(), Vec::new())
    };
    if cancel.is_some_and(CancelToken::is_cancelled) {
        return Err(RelationshipError::Cancelled);
    }
    let (flow, unreachable, assignments, heritage, nullable_accesses, semantics_truncated) =
        if annotate_semantics {
            let declarations =
                full_declarations.expect("semantic analysis requires full declarations");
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
        import_ranges,
        export_ranges,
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
