//! Language-package manifest parser used by grammar code generation.

use crate::engine::schema::{NodeFlags, NodeKindId, TokenFlags, TokenKindId};

pub(crate) const NODE_FLAGS: &[(&str, u16)] = &[
    ("NONE", 0),
    ("ERROR", NodeFlags::ERROR.0),
    ("RECOVERED", NodeFlags::RECOVERED.0),
    ("OPAQUE", NodeFlags::OPAQUE.0),
    ("TOP_ITEM", NodeFlags::TOP_ITEM.0),
    ("CONTEXT_SENSITIVE", NodeFlags::CONTEXT_SENSITIVE.0),
    ("PARTIAL", NodeFlags::PARTIAL.0),
];

pub(crate) const TOKEN_FLAGS: &[(&str, u16)] = &[
    ("NONE", 0),
    ("LINE_BREAK_BEFORE", TokenFlags::LINE_BREAK_BEFORE.0),
    ("TRIVIA", TokenFlags::TRIVIA.0),
    ("SYNTHETIC", TokenFlags::SYNTHETIC.0),
    ("ERROR", TokenFlags::ERROR.0),
    ("MISSING", TokenFlags::MISSING.0),
    ("OPAQUE", TokenFlags::OPAQUE.0),
    ("IGNORABLE", TokenFlags::IGNORABLE.0),
    ("DOC", TokenFlags::DOC.0),
];

#[derive(Clone, Debug)]
pub(super) struct ManifestTerminal {
    pub(super) name: String,
    pub(super) token_kind: String,
    pub(super) flags: u16,
    pub(super) texts: Vec<String>,
    pub(super) special: bool,
}

#[derive(Clone, Debug)]
pub(super) struct Manifest {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) unsupported: Vec<String>,
    pub(super) automatic_semicolon: Option<String>,
    pub(super) asi_restricted_after: Vec<String>,
    pub(super) asi_forbidden_after: Vec<String>,
    pub(super) asi_non_terminating_after: Vec<String>,
    pub(super) asi_restricted_before: Vec<String>,
    pub(super) asi_forbidden_before: Vec<String>,
    pub(super) entry_kind: String,
    pub(super) error_node_kind: String,
    pub(super) error_node_flags: u16,
    pub(super) error_token_kind: String,
    pub(super) error_token_flags: u16,
    pub(super) missing_token_kind: String,
    pub(super) missing_token_flags: u16,
    pub(super) extra_nodes: Vec<(NodeKindId, String)>,
    pub(super) extra_tokens: Vec<(TokenKindId, String, bool)>,
    pub(super) terminals: Vec<ManifestTerminal>,
    pub(super) fallbacks: Vec<(String, String)>,
    pub(super) recovery_insertion: Option<String>,
    pub(super) recovery_sync: Vec<String>,
    pub(super) report_sync: bool,
    pub(super) general_insertion: bool,
    pub(super) flattened: Vec<String>,
}

fn parse_flags(text: &str, table: &[(&str, u16)], context: &str, errors: &mut Vec<String>) -> u16 {
    if text.is_empty() {
        errors.push(format!("{context}: empty flags"));
        return 0;
    }
    let mut bits = 0u16;
    for part in text.split('|') {
        match table.iter().find(|(name, _)| *name == part) {
            Some((_, bit)) => bits |= *bit,
            None => errors.push(format!("{context}: unknown flag '{part}'")),
        }
    }
    bits
}

pub(super) fn parse_manifest(source: &str) -> Result<Manifest, Vec<String>> {
    let mut errors = Vec::new();
    let mut id = None;
    let mut name = None;
    let mut unsupported = Vec::new();
    let mut automatic_semicolon = None;
    let mut asi_restricted_after = Vec::new();
    let mut asi_forbidden_after = Vec::new();
    let mut asi_non_terminating_after = Vec::new();
    let mut asi_restricted_before = Vec::new();
    let mut asi_forbidden_before = Vec::new();
    let mut entry_kind = None;
    let mut error_node_kind = None;
    let mut error_node_flags = 0u16;
    let mut error_token_kind = None;
    let mut error_token_flags = 0u16;
    let mut missing_token_kind = None;
    let mut missing_token_flags = 0u16;
    let mut extra_nodes = Vec::new();
    let mut extra_tokens = Vec::new();
    let mut terminals: Vec<ManifestTerminal> = Vec::new();
    let mut fallbacks = Vec::new();
    let mut recovery_insertion = None;
    let mut recovery_sync = Vec::new();
    let mut report_sync = false;
    let mut general_insertion = false;
    let mut flattened = Vec::new();

    for (line_index, raw) in source.lines().enumerate() {
        let line_no = line_index + 1;
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(keyword) = parts.next() else {
            continue;
        };
        let rest: Vec<&str> = parts.collect();
        let require_rest = |errors: &mut Vec<String>, expected: usize| -> Option<Vec<&str>> {
            if rest.len() < expected {
                errors.push(format!(
                    "manifest line {line_no}: '{keyword}' expects at least {expected} arguments"
                ));
                None
            } else {
                Some(rest.clone())
            }
        };
        match keyword {
            "package-id" => {
                if let Some(args) = require_rest(&mut errors, 1)
                    && id.replace(args[0].to_owned()).is_some()
                {
                    errors.push(format!("manifest line {line_no}: duplicate package-id"));
                }
            }
            "package-name" => {
                let value = rest.join(" ");
                let value = value.trim_matches('"').to_owned();
                if value.is_empty() {
                    errors.push(format!("manifest line {line_no}: empty package-name"));
                } else if name.replace(value).is_some() {
                    errors.push(format!("manifest line {line_no}: duplicate package-name"));
                }
            }
            "unsupported" => {
                if let Some(args) = require_rest(&mut errors, 1) {
                    let value = args.join(" ");
                    unsupported.push(value.trim_matches('"').to_owned());
                }
            }
            "automatic-semicolon" => {
                if rest.len() != 1 {
                    errors.push(format!(
                        "manifest line {line_no}: 'automatic-semicolon' expects exactly one terminal"
                    ));
                } else if automatic_semicolon.replace(rest[0].to_owned()).is_some() {
                    errors.push(format!(
                        "manifest line {line_no}: duplicate automatic-semicolon declaration"
                    ));
                }
            }
            "automatic-semicolon-restricted-after"
            | "automatic-semicolon-forbidden-after"
            | "automatic-semicolon-non-terminating-after"
            | "automatic-semicolon-restricted-before"
            | "automatic-semicolon-forbidden-before" => {
                if let Some(args) = require_rest(&mut errors, 1) {
                    let destination = match keyword {
                        "automatic-semicolon-restricted-after" => &mut asi_restricted_after,
                        "automatic-semicolon-forbidden-after" => &mut asi_forbidden_after,
                        "automatic-semicolon-non-terminating-after" => {
                            &mut asi_non_terminating_after
                        }
                        "automatic-semicolon-restricted-before" => &mut asi_restricted_before,
                        _ => &mut asi_forbidden_before,
                    };
                    destination.extend(args.iter().map(|name| (*name).to_owned()));
                }
            }
            "entry" => {
                if let Some(args) = require_rest(&mut errors, 1) {
                    entry_kind = Some(args[0].to_owned());
                }
            }
            "error-node" => {
                if let Some(args) = require_rest(&mut errors, 1) {
                    error_node_kind = Some(args[0].to_owned());
                }
            }
            "error-node-flags" => {
                if let Some(args) = require_rest(&mut errors, 1) {
                    error_node_flags = parse_flags(
                        args[0],
                        NODE_FLAGS,
                        &format!("manifest line {line_no}"),
                        &mut errors,
                    );
                }
            }
            "error-token" => {
                if let Some(args) = require_rest(&mut errors, 1) {
                    error_token_kind = Some(args[0].to_owned());
                }
            }
            "error-token-flags" => {
                if let Some(args) = require_rest(&mut errors, 1) {
                    error_token_flags = parse_flags(
                        args[0],
                        TOKEN_FLAGS,
                        &format!("manifest line {line_no}"),
                        &mut errors,
                    );
                }
            }
            "missing-token" => {
                if let Some(args) = require_rest(&mut errors, 1) {
                    missing_token_kind = Some(args[0].to_owned());
                }
            }
            "missing-token-flags" => {
                if let Some(args) = require_rest(&mut errors, 1) {
                    missing_token_flags = parse_flags(
                        args[0],
                        TOKEN_FLAGS,
                        &format!("manifest line {line_no}"),
                        &mut errors,
                    );
                }
            }
            "extra-node" => {
                if let Some(args) = require_rest(&mut errors, 2)
                    && let Ok(id) = args[0].parse::<u16>()
                {
                    extra_nodes.push((id, args[1].to_owned()));
                } else if rest.len() >= 2 {
                    errors.push(format!("manifest line {line_no}: invalid extra-node id"));
                }
            }
            "extra-token" => {
                if let Some(args) = require_rest(&mut errors, 3)
                    && let Ok(id) = args[0].parse::<u16>()
                {
                    let trivia = match args[2] {
                        "trivia" => true,
                        "syntax" => false,
                        other => {
                            errors.push(format!(
                                "manifest line {line_no}: unknown token class '{other}'"
                            ));
                            continue;
                        }
                    };
                    extra_tokens.push((id, args[1].to_owned(), trivia));
                } else if rest.len() >= 3 {
                    errors.push(format!("manifest line {line_no}: invalid extra-token id"));
                }
            }
            "terminal" => {
                if let Some(args) = require_rest(&mut errors, 3) {
                    let terminal_name = args[0].to_owned();
                    if args[1] != "kind" {
                        errors.push(format!(
                            "manifest line {line_no}: terminal expects 'kind <token>'"
                        ));
                        continue;
                    }
                    let token_kind = args[2].to_owned();
                    let mut flags = 0u16;
                    let mut texts = Vec::new();
                    let mut special = false;
                    let mut index = 3;
                    while index < args.len() {
                        match args[index] {
                            "flags" => {
                                index += 1;
                                if index >= args.len() {
                                    errors.push(format!(
                                        "manifest line {line_no}: missing flags value"
                                    ));
                                    break;
                                }
                                flags = parse_flags(
                                    args[index],
                                    TOKEN_FLAGS,
                                    &format!("manifest line {line_no}"),
                                    &mut errors,
                                );
                                index += 1;
                            }
                            "text" => {
                                index += 1;
                                if index >= args.len() {
                                    errors.push(format!(
                                        "manifest line {line_no}: missing terminal text"
                                    ));
                                    break;
                                }
                                while index < args.len() {
                                    texts.push(args[index].to_owned());
                                    index += 1;
                                }
                            }
                            "special" => {
                                special = true;
                                index += 1;
                            }
                            other => {
                                errors.push(format!(
                                    "manifest line {line_no}: unknown terminal attribute '{other}'"
                                ));
                                index += 1;
                            }
                        }
                    }
                    if terminals
                        .iter()
                        .any(|terminal| terminal.name == terminal_name)
                    {
                        errors.push(format!(
                            "manifest line {line_no}: duplicate terminal '{terminal_name}'"
                        ));
                    } else {
                        terminals.push(ManifestTerminal {
                            name: terminal_name,
                            token_kind,
                            flags,
                            texts,
                            special,
                        });
                    }
                }
            }
            "fallback" => {
                if let Some(args) = require_rest(&mut errors, 2) {
                    fallbacks.push((args[0].to_owned(), args[1].to_owned()));
                }
            }
            "recovery" => {
                if let Some(args) = require_rest(&mut errors, 2) {
                    match args[0] {
                        "insertion" => recovery_insertion = Some(args[1].to_owned()),
                        "sync" => {
                            recovery_sync.extend(args[1..].iter().map(|name| (*name).to_owned()));
                        }
                        "report-sync" => {
                            report_sync = match args[1] {
                                "true" => true,
                                "false" => false,
                                other => {
                                    errors.push(format!(
                                        "manifest line {line_no}: invalid boolean '{other}'"
                                    ));
                                    false
                                }
                            };
                        }
                        "general-insertion" => {
                            general_insertion = match args[1] {
                                "true" => true,
                                "false" => false,
                                other => {
                                    errors.push(format!(
                                        "manifest line {line_no}: invalid boolean '{other}'"
                                    ));
                                    false
                                }
                            };
                        }
                        other => errors.push(format!(
                            "manifest line {line_no}: unknown recovery key '{other}'"
                        )),
                    }
                }
            }
            "flattened" => {
                if let Some(args) = require_rest(&mut errors, 1) {
                    flattened.extend(args.iter().map(|name| (*name).to_owned()));
                }
            }
            other => errors.push(format!(
                "manifest line {line_no}: unknown declaration '{other}'"
            )),
        }
    }

    if automatic_semicolon.is_none()
        && (!asi_restricted_after.is_empty()
            || !asi_forbidden_after.is_empty()
            || !asi_non_terminating_after.is_empty()
            || !asi_restricted_before.is_empty()
            || !asi_forbidden_before.is_empty())
    {
        errors.push(
            "manifest: automatic-semicolon boundary metadata requires automatic-semicolon"
                .to_owned(),
        );
    }
    let manifest = Manifest {
        id: id.unwrap_or_default(),
        name: name.unwrap_or_default(),
        unsupported,
        automatic_semicolon,
        asi_restricted_after,
        asi_forbidden_after,
        asi_non_terminating_after,
        asi_restricted_before,
        asi_forbidden_before,
        entry_kind: entry_kind.unwrap_or_default(),
        error_node_kind: error_node_kind.unwrap_or_default(),
        error_node_flags,
        error_token_kind: error_token_kind.unwrap_or_default(),
        error_token_flags,
        missing_token_kind: missing_token_kind.unwrap_or_default(),
        missing_token_flags,
        extra_nodes,
        extra_tokens,
        terminals,
        fallbacks,
        recovery_insertion,
        recovery_sync,
        report_sync,
        general_insertion,
        flattened,
    };
    if manifest.id.is_empty() {
        errors.push("manifest: missing package-id".to_owned());
    }
    if manifest.name.is_empty() {
        errors.push("manifest: missing package-name".to_owned());
    }
    if manifest.entry_kind.is_empty() {
        errors.push("manifest: missing entry".to_owned());
    }
    if manifest.error_node_kind.is_empty() {
        errors.push("manifest: missing error-node".to_owned());
    }
    if manifest.error_token_kind.is_empty() {
        errors.push("manifest: missing error-token".to_owned());
    }
    if manifest.missing_token_kind.is_empty() {
        errors.push("manifest: missing missing-token".to_owned());
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    Ok(manifest)
}
