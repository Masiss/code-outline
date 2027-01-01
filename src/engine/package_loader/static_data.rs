//! Convert resolved package data and parse tables into owned runtime artifacts.

use std::borrow::Cow;

use crate::engine::grammar::TerminalId;
use crate::engine::grammar::codegen::{ResolvedAutomaticSemicolonSpec, ResolvedPackage};
use crate::engine::grammar::package::{
    AutomaticSemicolonSpec, PackageView, RecoveryView, TerminalSpecView,
};
use crate::engine::schema::{
    FieldId, NodeFlags, NodeKindId, NodeKindSpec, TokenFlags, TokenKindId, TokenKindSpec,
};

fn leak_slice<T>(values: Vec<T>) -> &'static [T] {
    Box::leak(values.into_boxed_slice())
}

struct OwnedTerminalSpec {
    token_kind: TokenKindId,
    flags: TokenFlags,
    texts: Vec<String>,
    special: bool,
}

pub(super) struct OwnedPackageData {
    id: String,
    name: String,
    entry_kind: NodeKindId,
    extra_node_kinds: Vec<NodeKindSpec>,
    extra_token_kinds: Vec<TokenKindSpec>,
    unsupported: Vec<String>,
    terminal_specs: Vec<OwnedTerminalSpec>,
    fallbacks: Vec<(TokenKindId, TerminalId)>,
    production_kinds: Vec<i32>,
    production_field_offsets: Vec<u32>,
    production_fields: Vec<FieldId>,
    error_node_kind: NodeKindId,
    error_node_flags: NodeFlags,
    error_token_kind: TokenKindId,
    error_token_flags: TokenFlags,
    missing_token_kind: TokenKindId,
    missing_token_flags: TokenFlags,
    insertion_terminal: Option<TerminalId>,
    synchronization_terminals: Vec<TerminalId>,
    report_sync_token_as_unexpected: bool,
    general_insertion: bool,
    flattened_sequence_kinds: Vec<NodeKindId>,
}

impl PackageView for OwnedPackageData {
    fn id(&self) -> Cow<'static, str> {
        Cow::Owned(self.id.clone())
    }

    fn name(&self) -> Cow<'static, str> {
        Cow::Owned(self.name.clone())
    }

    fn entry_kind(&self) -> NodeKindId {
        self.entry_kind
    }

    fn extra_node_kinds(&self) -> &[NodeKindSpec] {
        &self.extra_node_kinds
    }

    fn extra_token_kinds(&self) -> &[TokenKindSpec] {
        &self.extra_token_kinds
    }

    fn unsupported(&self) -> Vec<Cow<'static, str>> {
        self.unsupported
            .iter()
            .map(|value| Cow::Owned(value.clone()))
            .collect()
    }

    fn terminal_specs(&self) -> Vec<TerminalSpecView<'_>> {
        self.terminal_specs
            .iter()
            .map(|spec| TerminalSpecView {
                token_kind: spec.token_kind,
                flags: spec.flags,
                texts: spec.texts.iter().map(String::as_str).collect(),
                special: spec.special,
            })
            .collect()
    }

    fn fallbacks(&self) -> &[(TokenKindId, TerminalId)] {
        &self.fallbacks
    }

    fn production_kinds(&self) -> &[i32] {
        &self.production_kinds
    }

    fn production_field_offsets(&self) -> &[u32] {
        &self.production_field_offsets
    }

    fn production_fields(&self) -> &[FieldId] {
        &self.production_fields
    }

    fn recovery(&self) -> RecoveryView<'_> {
        RecoveryView {
            error_node_kind: self.error_node_kind,
            error_node_flags: self.error_node_flags,
            error_token_kind: self.error_token_kind,
            error_token_flags: self.error_token_flags,
            missing_token_kind: self.missing_token_kind,
            missing_token_flags: self.missing_token_flags,
            insertion_terminal: self.insertion_terminal,
            synchronization_terminals: &self.synchronization_terminals,
            report_sync_token_as_unexpected: self.report_sync_token_as_unexpected,
            general_insertion: self.general_insertion,
            flattened_sequence_kinds: &self.flattened_sequence_kinds,
        }
    }
}

pub(super) fn package_data(
    resolved: ResolvedPackage,
) -> (OwnedPackageData, Option<AutomaticSemicolonSpec>) {
    let automatic_semicolon = resolved.automatic_semicolon.map(leak_automatic_semicolon);
    let package = OwnedPackageData {
        id: resolved.id,
        name: resolved.name,
        entry_kind: resolved.entry_kind,
        extra_node_kinds: resolved.extra_node_kinds,
        extra_token_kinds: resolved.extra_token_kinds,
        unsupported: resolved.unsupported,
        terminal_specs: resolved
            .terminal_specs
            .into_iter()
            .map(|(token_kind, flags, texts, special)| OwnedTerminalSpec {
                token_kind,
                flags: TokenFlags(flags),
                texts,
                special,
            })
            .collect(),
        fallbacks: resolved.fallbacks,
        production_kinds: resolved.production_kinds,
        production_field_offsets: resolved.production_field_offsets,
        production_fields: resolved.production_fields,
        error_node_kind: resolved.error_node_kind,
        error_node_flags: NodeFlags(resolved.error_node_flags),
        error_token_kind: resolved.error_token_kind,
        error_token_flags: TokenFlags(resolved.error_token_flags),
        missing_token_kind: resolved.missing_token_kind,
        missing_token_flags: TokenFlags(resolved.missing_token_flags),
        insertion_terminal: resolved.insertion_terminal,
        synchronization_terminals: resolved.synchronization_terminals,
        report_sync_token_as_unexpected: resolved.report_sync_token_as_unexpected,
        general_insertion: resolved.general_insertion,
        flattened_sequence_kinds: resolved.flattened_sequence_kinds,
    };
    (package, automatic_semicolon)
}

fn leak_automatic_semicolon(spec: ResolvedAutomaticSemicolonSpec) -> AutomaticSemicolonSpec {
    AutomaticSemicolonSpec {
        terminal: spec.terminal,
        restricted_after: leak_slice(spec.restricted_after),
        forbidden_after: leak_slice(spec.forbidden_after),
        non_terminating_after: leak_slice(spec.non_terminating_after),
        restricted_before: leak_slice(spec.restricted_before),
        forbidden_before: leak_slice(spec.forbidden_before),
    }
}
