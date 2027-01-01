//! Static Rust emission for resolved language-package metadata.

use super::package::{NODE_FLAGS, ResolvedPackage, TOKEN_FLAGS};

fn node_flags_expr(bits: u16) -> String {
    if bits == 0 {
        return "crate::engine::schema::NodeFlags::NONE".to_owned();
    }
    let mut parts = Vec::new();
    let mut remaining = bits;
    for (name, bit) in NODE_FLAGS {
        if *bit != 0 && (bits & *bit) == *bit {
            parts.push(format!("crate::engine::schema::NodeFlags::{name}"));
            remaining &= !*bit;
        }
    }
    if remaining != 0 {
        parts.push(format!("crate::engine::schema::NodeFlags({remaining})"));
    }
    parts.join(" | ")
}

fn token_flags_expr(bits: u16) -> String {
    if bits == 0 {
        return "crate::engine::schema::TokenFlags::NONE".to_owned();
    }
    let mut parts = Vec::new();
    let mut remaining = bits;
    for (name, bit) in TOKEN_FLAGS {
        if *bit != 0 && (bits & *bit) == *bit {
            parts.push(format!("crate::engine::schema::TokenFlags::{name}"));
            remaining &= !*bit;
        }
    }
    if remaining != 0 {
        parts.push(format!("crate::engine::schema::TokenFlags({remaining})"));
    }
    parts.join(" | ")
}

/// Emit static package metadata constants for inclusion in a generated module.
pub fn emit_package_data(package: &ResolvedPackage) -> String {
    let mut out = String::new();
    out.push_str("    #[rustfmt::skip]\n");
    out.push_str("    pub const PACKAGE: crate::engine::grammar::package::PackageData = crate::engine::grammar::package::PackageData {\n");
    out.push_str(&format!("        id: {:?},\n", package.id));
    out.push_str(&format!("        name: {:?},\n", package.name));
    out.push_str(&format!("        entry_kind: {},\n", package.entry_kind));
    out.push_str("        extra_node_kinds: &[\n");
    for node in &package.extra_node_kinds {
        out.push_str(&format!(
            "            crate::engine::schema::NodeKindSpec {{ id: {}, name: std::borrow::Cow::Borrowed({:?}) }},\n",
            node.id, node.name
        ));
    }
    out.push_str("        ],\n");
    out.push_str("        extra_token_kinds: &[\n");
    for token in &package.extra_token_kinds {
        out.push_str(&format!(
            "            crate::engine::schema::TokenKindSpec {{ id: {}, name: std::borrow::Cow::Borrowed({:?}), is_trivia: {} }},\n",
            token.id, token.name, token.is_trivia
        ));
    }
    out.push_str("        ],\n");
    out.push_str("        unsupported: &[\n");
    for item in &package.unsupported {
        out.push_str(&format!("            {item:?},\n"));
    }
    out.push_str("        ],\n");
    out.push_str("        terminal_specs: &[\n");
    for (kind, flags, texts, special) in &package.terminal_specs {
        let texts_expr = format!(
            "std::borrow::Cow::Borrowed(&[{}])",
            texts
                .iter()
                .map(|text| format!("std::borrow::Cow::Borrowed({text:?})"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        out.push_str(&format!(
            "            crate::engine::grammar::package::TerminalSpec {{ token_kind: {kind}, flags: {}, texts: {texts_expr}, special: {special} }},\n",
            token_flags_expr(*flags)
        ));
    }
    out.push_str("        ],\n");
    out.push_str("        fallbacks: &[\n");
    for (kind, terminal) in &package.fallbacks {
        out.push_str(&format!("            ({kind}, {terminal}),\n"));
    }
    out.push_str("        ],\n");
    out.push_str("        production_kinds: &[\n");
    for chunk in package.production_kinds.chunks(20) {
        out.push_str("            ");
        out.push_str(
            &chunk
                .iter()
                .map(i32::to_string)
                .collect::<Vec<_>>()
                .join(", "),
        );
        out.push_str(",\n");
    }
    out.push_str("        ],\n");
    out.push_str("        production_field_offsets: &[\n");
    for chunk in package.production_field_offsets.chunks(20) {
        out.push_str("            ");
        out.push_str(
            &chunk
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(", "),
        );
        out.push_str(",\n");
    }
    out.push_str("        ],\n");
    out.push_str("        production_fields: &[\n");
    for chunk in package.production_fields.chunks(20) {
        out.push_str("            ");
        out.push_str(
            &chunk
                .iter()
                .map(u16::to_string)
                .collect::<Vec<_>>()
                .join(", "),
        );
        out.push_str(",\n");
    }
    out.push_str("        ],\n");
    out.push_str("        recovery: crate::engine::grammar::package::RecoverySpec {\n");
    out.push_str(&format!(
        "            error_node_kind: {},\n",
        package.error_node_kind
    ));
    out.push_str(&format!(
        "            error_node_flags: {},\n",
        node_flags_expr(package.error_node_flags)
    ));
    out.push_str(&format!(
        "            error_token_kind: {},\n",
        package.error_token_kind
    ));
    out.push_str(&format!(
        "            error_token_flags: {},\n",
        token_flags_expr(package.error_token_flags)
    ));
    out.push_str(&format!(
        "            missing_token_kind: {},\n",
        package.missing_token_kind
    ));
    out.push_str(&format!(
        "            missing_token_flags: {},\n",
        token_flags_expr(package.missing_token_flags)
    ));
    match package.insertion_terminal {
        Some(terminal) => out.push_str(&format!(
            "            insertion_terminal: Some({terminal}),\n"
        )),
        None => out.push_str("            insertion_terminal: None,\n"),
    }
    out.push_str(&format!(
        "            synchronization_terminals: &{:?},\n",
        package.synchronization_terminals
    ));
    out.push_str(&format!(
        "            report_sync_token_as_unexpected: {},\n",
        package.report_sync_token_as_unexpected
    ));
    out.push_str(&format!(
        "            general_insertion: {},\n",
        package.general_insertion
    ));
    out.push_str(&format!(
        "            flattened_sequence_kinds: &{:?},\n",
        package.flattened_sequence_kinds
    ));
    out.push_str("        },\n");
    out.push_str("    };\n");
    out.push_str("    #[rustfmt::skip]\n");
    out.push_str("    pub const AUTOMATIC_SEMICOLON: Option<crate::engine::grammar::package::AutomaticSemicolonSpec> = ");
    if let Some(policy) = &package.automatic_semicolon {
        out.push_str("Some(crate::engine::grammar::package::AutomaticSemicolonSpec {\n");
        out.push_str(&format!("        terminal: {},\n", policy.terminal));
        for (name, terminals) in [
            ("restricted_after", &policy.restricted_after),
            ("forbidden_after", &policy.forbidden_after),
            ("non_terminating_after", &policy.non_terminating_after),
            ("restricted_before", &policy.restricted_before),
            ("forbidden_before", &policy.forbidden_before),
        ] {
            out.push_str(&format!(
                "        {name}: std::borrow::Cow::Borrowed(&[{}]),\n",
                terminals
                    .iter()
                    .map(u16::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        out.push_str("    });\n");
    } else {
        out.push_str("None;\n");
    }
    out
}
