//! Parse and resolve declarative language-package manifests into generated
//! static metadata for `grammar_codegen`.
//!
//! A manifest owns language knowledge that is not part of the CFG itself:
//! schema extensions, terminal token-kind/literal bindings, recovery policy,
//! flattened wrapper kinds, and package identity. Production semantic
//! bindings live inline on grammar alternatives (`%node(...)` etc.).

use crate::engine::grammar::{Grammar, ProductionAnnotation, TerminalId};
use crate::engine::schema::{
    FIRST_CUSTOM_TOKEN, FieldId, LanguageSpec, NodeKindId, NodeKindSpec, TokenFlags, TokenKindId,
    TokenKindSpec,
};

mod manifest;
use manifest::{ManifestTerminal, parse_manifest};
pub(crate) use manifest::{NODE_FLAGS, TOKEN_FLAGS};

/// Resolved parser-state ASI policy ready for static Rust emission.
#[derive(Clone, Debug)]
pub struct ResolvedAutomaticSemicolonSpec {
    pub terminal: TerminalId,
    pub restricted_after: Vec<TerminalId>,
    pub forbidden_after: Vec<TerminalId>,
    pub non_terminating_after: Vec<TerminalId>,
    pub restricted_before: Vec<TerminalId>,
    pub forbidden_before: Vec<TerminalId>,
}

/// Resolved package metadata ready for static Rust emission.
#[derive(Clone, Debug)]
pub struct ResolvedPackage {
    pub id: String,
    pub name: String,
    pub unsupported: Vec<String>,
    pub automatic_semicolon: Option<ResolvedAutomaticSemicolonSpec>,
    pub entry_kind: NodeKindId,
    pub extra_node_kinds: Vec<NodeKindSpec>,
    pub extra_token_kinds: Vec<TokenKindSpec>,
    pub terminal_specs: Vec<(TokenKindId, u16, Vec<String>, bool)>,
    pub fallbacks: Vec<(TokenKindId, TerminalId)>,
    pub production_kinds: Vec<i32>,
    pub production_field_offsets: Vec<u32>,
    pub production_fields: Vec<FieldId>,
    pub error_node_kind: NodeKindId,
    pub error_node_flags: u16,
    pub error_token_kind: TokenKindId,
    pub error_token_flags: u16,
    pub missing_token_kind: TokenKindId,
    pub missing_token_flags: u16,
    pub insertion_terminal: Option<TerminalId>,
    pub synchronization_terminals: Vec<TerminalId>,
    pub report_sync_token_as_unexpected: bool,
    pub general_insertion: bool,
    pub flattened_sequence_kinds: Vec<NodeKindId>,
}

fn production_annotation(
    annotation: &Option<ProductionAnnotation>,
    production: &crate::engine::grammar::Production,
    grammar: &Grammar,
    node_ids: &std::collections::HashMap<String, NodeKindId>,
    field_ids: &std::collections::HashMap<String, FieldId>,
    errors: &mut Vec<String>,
) -> Option<(i32, Vec<FieldId>)> {
    let Some(annotation) = annotation else {
        errors.push(format!(
            "grammar: production {} ({:?}) is missing a semantic annotation",
            production.id, production.rhs
        ));
        return None;
    };
    let resolve_node = |name: &str, errors: &mut Vec<String>| -> Option<NodeKindId> {
        match node_ids.get(name) {
            Some(&id) => Some(id),
            None => {
                errors.push(format!(
                    "grammar: production {} references unknown node kind '{name}'",
                    production.id
                ));
                None
            }
        }
    };
    let resolve_fields =
        |names: &[Option<String>], errors: &mut Vec<String>| -> Option<Vec<FieldId>> {
            if names.len() != production.rhs.len() {
                errors.push(format!(
                    "grammar: production {} declares {} fields for {} rhs symbols",
                    production.id,
                    names.len(),
                    production.rhs.len()
                ));
                return None;
            }
            let mut fields = Vec::with_capacity(names.len());
            for name in names {
                match name {
                    None => fields.push(0),
                    Some(name) => match field_ids.get(name) {
                        Some(&id) => fields.push(id),
                        None => {
                            errors.push(format!(
                                "grammar: production {} references unknown field '{name}'",
                                production.id
                            ));
                            return None;
                        }
                    },
                }
            }
            Some(fields)
        };
    match annotation {
        ProductionAnnotation::Transparent => Some((-1, Vec::new())),
        ProductionAnnotation::TransparentOr(name) => {
            let kind = resolve_node(name, errors)?;
            if production.rhs.len() == 1 {
                Some((-1, Vec::new()))
            } else {
                Some((i32::from(kind), vec![0; production.rhs.len()]))
            }
        }
        ProductionAnnotation::Node { kind, fields } => {
            let node = resolve_node(kind, errors)?;
            let fields = match fields {
                None => vec![0; production.rhs.len()],
                Some(list) => resolve_fields(list, errors)?,
            };
            let _ = grammar;
            Some((i32::from(node), fields))
        }
    }
}

/// Parse, validate, and resolve a language manifest against grammar,
/// production annotations, and the language's base schema.
pub fn resolve_package(
    manifest_source: &str,
    grammar: &Grammar,
    annotations: &[Option<ProductionAnnotation>],
    base_spec: &LanguageSpec,
) -> Result<ResolvedPackage, Vec<String>> {
    let manifest = parse_manifest(manifest_source)?;
    let mut errors = Vec::new();
    if annotations.len() != grammar.productions.len() {
        errors.push(format!(
            "grammar: annotation count {} does not match production count {}",
            annotations.len(),
            grammar.productions.len()
        ));
    }
    let mut node_ids: std::collections::HashMap<String, NodeKindId> = base_spec
        .node_kinds
        .iter()
        .map(|spec| (spec.name.to_owned(), spec.id))
        .collect();
    let mut extra_node_kinds = Vec::new();
    for (id, name) in &manifest.extra_nodes {
        if *id == 0 {
            errors.push("manifest: extra-node id 0 is reserved".to_owned());
            continue;
        }
        if node_ids.contains_key(name)
            || base_spec.node_kinds.iter().any(|spec| spec.id == *id)
            || extra_node_kinds
                .iter()
                .any(|spec: &NodeKindSpec| spec.id == *id)
        {
            errors.push(format!(
                "manifest: extra-node {id} {name} duplicates a schema node id or name"
            ));
            continue;
        }
        node_ids.insert(name.clone(), *id);
        extra_node_kinds.push(NodeKindSpec {
            id: *id,
            name: Box::leak(name.clone().into_boxed_str()),
        });
    }
    let field_ids: std::collections::HashMap<String, FieldId> = base_spec
        .fields
        .iter()
        .map(|spec| (spec.name.to_owned(), spec.id))
        .collect();
    let mut token_ids: std::collections::HashMap<String, TokenKindId> = base_spec
        .token_kinds
        .iter()
        .map(|spec| (spec.name.to_owned(), spec.id))
        .collect();
    let mut extra_token_kinds = Vec::new();
    for (id, name, trivia) in &manifest.extra_tokens {
        if *id < FIRST_CUSTOM_TOKEN {
            errors.push(format!(
                "manifest: extra-token {id} uses reserved token id below {FIRST_CUSTOM_TOKEN}"
            ));
            continue;
        }
        if token_ids.contains_key(name)
            || base_spec.token_kinds.iter().any(|spec| spec.id == *id)
            || extra_token_kinds
                .iter()
                .any(|spec: &TokenKindSpec| spec.id == *id)
        {
            errors.push(format!(
                "manifest: extra-token {id} {name} duplicates a schema token id or name"
            ));
            continue;
        }
        token_ids.insert(name.clone(), *id);
        extra_token_kinds.push(TokenKindSpec {
            id: *id,
            name: Box::leak(name.clone().into_boxed_str()),
            is_trivia: *trivia,
        });
    }
    let resolve_node = |name: &str, errors: &mut Vec<String>| -> NodeKindId {
        match node_ids.get(name) {
            Some(&id) => id,
            None => {
                errors.push(format!("manifest: unknown node kind '{name}'"));
                0
            }
        }
    };
    let resolve_token = |name: &str, errors: &mut Vec<String>| -> TokenKindId {
        match token_ids.get(name) {
            Some(&id) => id,
            None => {
                errors.push(format!("manifest: unknown token kind '{name}'"));
                0
            }
        }
    };
    let entry_kind = resolve_node(&manifest.entry_kind, &mut errors);
    let error_node_kind = resolve_node(&manifest.error_node_kind, &mut errors);
    let error_token_kind = resolve_token(&manifest.error_token_kind, &mut errors);
    let missing_token_kind = resolve_token(&manifest.missing_token_kind, &mut errors);

    let terminal_index: std::collections::HashMap<&str, usize> = grammar
        .terminals
        .iter()
        .enumerate()
        .map(|(index, name)| (name.as_str(), index))
        .collect();
    let mut by_terminal: Vec<Option<&ManifestTerminal>> = vec![None; grammar.terminals.len()];
    for terminal in &manifest.terminals {
        match terminal_index.get(terminal.name.as_str()) {
            Some(&index) => {
                if by_terminal[index].is_some() {
                    errors.push(format!("manifest: duplicate terminal '{}'", terminal.name));
                } else {
                    by_terminal[index] = Some(terminal);
                }
            }
            None => errors.push(format!(
                "manifest: terminal '{}' is not declared by grammar",
                terminal.name
            )),
        }
    }
    let mut terminal_specs = Vec::with_capacity(grammar.terminals.len());
    for (index, terminal) in by_terminal.iter().enumerate() {
        let Some(terminal) = terminal else {
            errors.push(format!(
                "manifest: grammar terminal '{}' has no package binding",
                grammar.terminals[index]
            ));
            continue;
        };
        let token_kind = resolve_token(&terminal.token_kind, &mut errors);
        if terminal.special && !terminal.texts.is_empty() {
            errors.push(format!(
                "manifest: terminal '{}' is special and cannot declare text literals",
                terminal.name
            ));
        }
        terminal_specs.push((
            token_kind,
            terminal.flags,
            terminal.texts.clone(),
            terminal.special,
        ));
    }
    if terminal_specs.len() == grammar.terminals.len() {
        let specs: Vec<crate::engine::grammar::package::TerminalSpec> = terminal_specs
            .iter()
            .map(
                |(kind, flags, texts, special)| crate::engine::grammar::package::TerminalSpec {
                    token_kind: *kind,
                    flags: TokenFlags(*flags),
                    texts: Box::leak(
                        texts
                            .iter()
                            .map(|text| &*Box::leak(text.clone().into_boxed_str()))
                            .collect::<Vec<_>>()
                            .into_boxed_slice(),
                    ),
                    special: *special,
                },
            )
            .collect();
        let specs = Box::leak(specs.into_boxed_slice());
        let mut fallback_pairs = Vec::with_capacity(manifest.fallbacks.len());
        for (token_name, terminal_name) in &manifest.fallbacks {
            let kind = resolve_token(token_name, &mut errors);
            match terminal_index.get(terminal_name.as_str()) {
                Some(&terminal) => fallback_pairs.push((kind, terminal as TerminalId)),
                None => errors.push(format!(
                    "manifest: fallback terminal '{terminal_name}' is not declared by grammar"
                )),
            }
        }
        let fallbacks = Box::leak(fallback_pairs.into_boxed_slice());
        if let Err(error) =
            crate::engine::grammar::package::TerminalMap::build(grammar, specs, fallbacks)
        {
            errors.push(error);
        }
    }
    // Every syntax (non-trivia) token kind visible to the runtime must have a
    // package binding: either an explicit terminal literal/token binding or a
    // fallback. Without this, a lexer change can silently leave a token kind
    // unmappable until a real parse fails with a partial tree.
    {
        let mut bound: Vec<TokenKindId> =
            terminal_specs.iter().map(|(kind, _, _, _)| *kind).collect();
        for (token_name, _) in &manifest.fallbacks {
            if let Some(&kind) = token_ids.get(token_name.as_str()) {
                bound.push(kind);
            }
        }
        let schema_tokens = base_spec
            .token_kinds
            .iter()
            .map(|spec| (spec.id, spec.name, spec.is_trivia))
            .chain(
                extra_token_kinds
                    .iter()
                    .map(|spec| (spec.id, spec.name, spec.is_trivia)),
            );
        for (kind, name, is_trivia) in schema_tokens {
            if is_trivia || kind < FIRST_CUSTOM_TOKEN {
                continue;
            }
            if !bound.contains(&kind) {
                errors.push(format!(
                    "manifest: syntax token kind '{name}' has no terminal binding or fallback"
                ));
            }
        }
    }
    let mut fallbacks = Vec::new();
    for (token_name, terminal_name) in &manifest.fallbacks {
        let kind = resolve_token(token_name, &mut errors);
        if let Some(&index) = terminal_index.get(terminal_name.as_str()) {
            if !fallbacks
                .iter()
                .any(|(existing_kind, _): &(TokenKindId, TerminalId)| *existing_kind == kind)
            {
                fallbacks.push((kind, index as TerminalId));
            } else {
                errors.push(format!(
                    "manifest: duplicate fallback for token kind '{token_name}'"
                ));
            }
        } else {
            errors.push(format!(
                "manifest: fallback terminal '{terminal_name}' is not declared by grammar"
            ));
        }
    }
    let resolve_terminal = |name: &str, errors: &mut Vec<String>| -> Option<TerminalId> {
        match terminal_index.get(name) {
            Some(&index) => Some(index as TerminalId),
            None => {
                errors.push(format!(
                    "manifest: recovery terminal '{name}' is not declared by grammar"
                ));
                None
            }
        }
    };
    let insertion_terminal = manifest
        .recovery_insertion
        .as_deref()
        .and_then(|name| resolve_terminal(name, &mut errors));
    let resolve_asi_terminal = |name: &str, errors: &mut Vec<String>| -> Option<TerminalId> {
        match terminal_index.get(name) {
            Some(&index) => Some(index as TerminalId),
            None => {
                errors.push(format!(
                    "manifest: automatic-semicolon terminal '{name}' is not declared by grammar"
                ));
                None
            }
        }
    };
    let automatic_semicolon = manifest
        .automatic_semicolon
        .as_deref()
        .and_then(|name| resolve_asi_terminal(name, &mut errors))
        .map(|terminal| {
            let resolve_list = |names: &[String], errors: &mut Vec<String>| {
                let mut resolved = Vec::new();
                for name in names {
                    if let Some(id) = resolve_asi_terminal(name, errors) {
                        if resolved.contains(&id) {
                            errors.push(format!(
                                "manifest: duplicate automatic-semicolon terminal '{name}'"
                            ));
                        } else {
                            resolved.push(id);
                        }
                    }
                }
                resolved
            };
            ResolvedAutomaticSemicolonSpec {
                terminal,
                restricted_after: resolve_list(&manifest.asi_restricted_after, &mut errors),
                forbidden_after: resolve_list(&manifest.asi_forbidden_after, &mut errors),
                non_terminating_after: resolve_list(
                    &manifest.asi_non_terminating_after,
                    &mut errors,
                ),
                restricted_before: resolve_list(&manifest.asi_restricted_before, &mut errors),
                forbidden_before: resolve_list(&manifest.asi_forbidden_before, &mut errors),
            }
        });
    if let Some(policy) = &automatic_semicolon {
        if [
            &policy.restricted_after,
            &policy.forbidden_after,
            &policy.non_terminating_after,
            &policy.restricted_before,
            &policy.forbidden_before,
        ]
        .into_iter()
        .any(|terminals| terminals.contains(&policy.terminal))
        {
            errors.push(
                "manifest: automatic-semicolon terminator cannot be classified as a boundary"
                    .to_owned(),
            );
        }
        for (left_name, left, right_name, right) in [
            (
                "restricted-after",
                &policy.restricted_after,
                "forbidden-after",
                &policy.forbidden_after,
            ),
            (
                "restricted-before",
                &policy.restricted_before,
                "forbidden-before",
                &policy.forbidden_before,
            ),
        ] {
            if left.iter().any(|terminal| right.contains(terminal)) {
                errors.push(format!(
                    "manifest: automatic-semicolon terminal is both {left_name} and {right_name}"
                ));
            }
        }
        if policy
            .non_terminating_after
            .iter()
            .any(|terminal| policy.restricted_after.contains(terminal))
        {
            errors.push(
                "manifest: automatic-semicolon terminal cannot be restricted-after and non-terminating"
                    .to_owned(),
            );
        }
    }
    let mut synchronization_terminals = Vec::new();
    for name in &manifest.recovery_sync {
        if let Some(terminal) = resolve_terminal(name, &mut errors)
            && !synchronization_terminals.contains(&terminal)
        {
            synchronization_terminals.push(terminal);
        }
    }
    if insertion_terminal.is_some() && synchronization_terminals.is_empty() {
        errors.push("manifest: recovery insertion requires at least one sync terminal".to_owned());
    }
    if insertion_terminal.is_none()
        && (!manifest.recovery_sync.is_empty()
            || manifest.report_sync
            || manifest.general_insertion)
    {
        errors.push("manifest: recovery options require an insertion terminal".to_owned());
    }
    let flattened_sequence_kinds: Vec<NodeKindId> = manifest
        .flattened
        .iter()
        .map(|name| resolve_node(name, &mut errors))
        .collect();

    let mut production_kinds = Vec::with_capacity(grammar.productions.len());
    let mut production_field_offsets = vec![0u32];
    let mut production_fields = Vec::new();
    for (index, production) in grammar.productions.iter().enumerate() {
        let annotation = annotations.get(index).cloned().unwrap_or(None);
        if let Some((kind, fields)) = production_annotation(
            &annotation,
            production,
            grammar,
            &node_ids,
            &field_ids,
            &mut errors,
        ) {
            production_kinds.push(kind);
            production_fields.extend(fields);
            production_field_offsets
                .push(u32::try_from(production_fields.len()).unwrap_or(u32::MAX));
        } else {
            production_kinds.push(-1);
            production_field_offsets
                .push(u32::try_from(production_fields.len()).unwrap_or(u32::MAX));
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    Ok(ResolvedPackage {
        id: manifest.id,
        name: manifest.name,
        unsupported: manifest.unsupported,
        automatic_semicolon,
        entry_kind,
        extra_node_kinds,
        extra_token_kinds,
        terminal_specs,
        fallbacks,
        production_kinds,
        production_field_offsets,
        production_fields,
        error_node_kind,
        error_node_flags: manifest.error_node_flags,
        error_token_kind,
        error_token_flags: manifest.error_token_flags,
        missing_token_kind,
        missing_token_flags: manifest.missing_token_flags,
        insertion_terminal,
        synchronization_terminals,
        report_sync_token_as_unexpected: manifest.report_sync,
        general_insertion: manifest.general_insertion,
        flattened_sequence_kinds,
    })
}
