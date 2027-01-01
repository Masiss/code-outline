//! Language-package runtime representation for generated grammar frontends.
//!
//! A language package binds one declarative grammar to a language schema and
//! execution policy: terminal token-kind/literal mappings, per-production
//! semantic behavior, recovery policy, flattened sequence kinds, and package
//! schema extensions. The static data is emitted by `grammar_codegen`; this
//! module owns runtime validation and the immutable terminal lookup map.

use crate::engine::grammar::{Grammar, TerminalId};
use crate::engine::schema::{
    FieldId, NodeFlags, NodeKindId, NodeKindSpec, TokenFlags, TokenKindId, TokenKindSpec,
};
use std::borrow::Cow;
use std::collections::HashMap;

/// Declarative mapping and validation metadata for one grammar terminal.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TerminalSpec {
    /// Lexer token kind this terminal binds to (used for tree validation).
    pub token_kind: TokenKindId,
    /// Required token flags for validation (normally `NONE`).
    pub flags: TokenFlags,
    /// Exact lexemes mapped to this terminal for `token_kind`.
    pub texts: Cow<'static, [Cow<'static, str>]>,
    /// True when a language hook supplies pattern-based mapping instead of
    /// literal/default table lookup.
    pub special: bool,
}

/// Declarative automatic-semicolon policy for a generated grammar.
///
/// `restricted_after` terminals force a terminator before the next line-broken
/// token; `forbidden_after`/`forbidden_before` terminals reject that line break.
/// `non_terminating_after` terminals suppress default insertion when no raw
/// action exists, because the preceding token requires a continuation.
/// `restricted_before` terminals force a terminator when the grammar state can
/// end the preceding expression (for example postfix `++`/`--`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AutomaticSemicolonSpec {
    pub terminal: TerminalId,
    pub restricted_after: Cow<'static, [TerminalId]>,
    pub forbidden_after: Cow<'static, [TerminalId]>,
    pub non_terminating_after: Cow<'static, [TerminalId]>,
    pub restricted_before: Cow<'static, [TerminalId]>,
    pub forbidden_before: Cow<'static, [TerminalId]>,
}

/// Recovery artifact mapping and bounded recovery policy for one package.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RecoverySpec {
    pub error_node_kind: NodeKindId,
    pub error_node_flags: NodeFlags,
    pub error_token_kind: TokenKindId,
    pub error_token_flags: TokenFlags,
    pub missing_token_kind: TokenKindId,
    pub missing_token_flags: TokenFlags,
    pub insertion_terminal: Option<TerminalId>,
    pub synchronization_terminals: &'static [TerminalId],
    pub report_sync_token_as_unexpected: bool,
    pub general_insertion: bool,
    pub flattened_sequence_kinds: &'static [NodeKindId],
}

/// Immutable generated package metadata for one grammar/schema binding.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PackageData {
    pub id: &'static str,
    pub name: &'static str,
    pub entry_kind: NodeKindId,
    pub extra_node_kinds: &'static [NodeKindSpec],
    pub extra_token_kinds: &'static [TokenKindSpec],
    pub unsupported: &'static [&'static str],
    pub terminal_specs: &'static [TerminalSpec],
    pub fallbacks: &'static [(TokenKindId, TerminalId)],
    /// `-1` marks a transparent reduction; otherwise the node kind id.
    pub production_kinds: &'static [i32],
    /// Offsets into [`PackageData::production_fields`], length =
    /// `production_kinds.len() + 1`.
    pub production_field_offsets: &'static [u32],
    pub production_fields: &'static [FieldId],
    pub recovery: RecoverySpec,
}

/// Borrowed terminal metadata for package compilation.
pub(crate) struct TerminalSpecView<'a> {
    pub token_kind: TokenKindId,
    pub flags: TokenFlags,
    pub texts: Vec<&'a str>,
    pub special: bool,
}

/// Borrowed recovery policy for package compilation.
pub(crate) struct RecoveryView<'a> {
    pub error_node_kind: NodeKindId,
    pub error_node_flags: NodeFlags,
    pub error_token_kind: TokenKindId,
    pub error_token_flags: TokenFlags,
    pub missing_token_kind: TokenKindId,
    pub missing_token_flags: TokenFlags,
    pub insertion_terminal: Option<TerminalId>,
    pub synchronization_terminals: &'a [TerminalId],
    pub report_sync_token_as_unexpected: bool,
    pub general_insertion: bool,
    pub flattened_sequence_kinds: &'a [NodeKindId],
}

/// Package metadata view used by generated artifact construction. Built-in
/// generated packages expose borrowed static slices; runtime-loaded packages
/// expose owned data that is reclaimed with the package registry.
pub(crate) trait PackageView {
    fn id(&self) -> Cow<'static, str>;
    fn name(&self) -> Cow<'static, str>;
    fn entry_kind(&self) -> NodeKindId;
    fn extra_node_kinds(&self) -> &[NodeKindSpec];
    fn extra_token_kinds(&self) -> &[TokenKindSpec];
    fn unsupported(&self) -> Vec<Cow<'static, str>>;
    fn terminal_specs(&self) -> Vec<TerminalSpecView<'_>>;
    fn fallbacks(&self) -> &[(TokenKindId, TerminalId)];
    fn production_kinds(&self) -> &[i32];
    fn production_field_offsets(&self) -> &[u32];
    fn production_fields(&self) -> &[FieldId];
    fn recovery(&self) -> RecoveryView<'_>;
}

impl PackageView for PackageData {
    fn id(&self) -> Cow<'static, str> {
        Cow::Borrowed(self.id)
    }
    fn name(&self) -> Cow<'static, str> {
        Cow::Borrowed(self.name)
    }
    fn entry_kind(&self) -> NodeKindId {
        self.entry_kind
    }
    fn extra_node_kinds(&self) -> &[NodeKindSpec] {
        self.extra_node_kinds
    }
    fn extra_token_kinds(&self) -> &[TokenKindSpec] {
        self.extra_token_kinds
    }
    fn unsupported(&self) -> Vec<Cow<'static, str>> {
        self.unsupported
            .iter()
            .map(|value| Cow::Borrowed(*value))
            .collect()
    }
    fn terminal_specs(&self) -> Vec<TerminalSpecView<'_>> {
        self.terminal_specs
            .iter()
            .map(|spec| TerminalSpecView {
                token_kind: spec.token_kind,
                flags: spec.flags,
                texts: spec.texts.iter().map(AsRef::as_ref).collect(),
                special: spec.special,
            })
            .collect()
    }
    fn fallbacks(&self) -> &[(TokenKindId, TerminalId)] {
        self.fallbacks
    }
    fn production_kinds(&self) -> &[i32] {
        self.production_kinds
    }
    fn production_field_offsets(&self) -> &[u32] {
        self.production_field_offsets
    }
    fn production_fields(&self) -> &[FieldId] {
        self.production_fields
    }
    fn recovery(&self) -> RecoveryView<'_> {
        RecoveryView {
            error_node_kind: self.recovery.error_node_kind,
            error_node_flags: self.recovery.error_node_flags,
            error_token_kind: self.recovery.error_token_kind,
            error_token_flags: self.recovery.error_token_flags,
            missing_token_kind: self.recovery.missing_token_kind,
            missing_token_flags: self.recovery.missing_token_flags,
            insertion_terminal: self.recovery.insertion_terminal,
            synchronization_terminals: self.recovery.synchronization_terminals,
            report_sync_token_as_unexpected: self.recovery.report_sync_token_as_unexpected,
            general_insertion: self.recovery.general_insertion,
            flattened_sequence_kinds: self.recovery.flattened_sequence_kinds,
        }
    }
}

/// Immutable terminal lookup tables built once per package.
#[derive(Clone, Debug)]
pub struct TerminalMap {
    exact: Vec<HashMap<String, TerminalId>>,
    by_kind: Vec<Option<TerminalId>>,
    fallback: Vec<Option<TerminalId>>,
}

impl TerminalMap {
    /// Build and validate the lookup tables against grammar terminal order.
    pub fn build(
        grammar: &Grammar,
        specs: &[TerminalSpec],
        fallbacks: &[(TokenKindId, TerminalId)],
    ) -> Result<Self, String> {
        let terminal_names: Vec<&str> = grammar.terminals.iter().map(String::as_str).collect();
        Self::build_names(&terminal_names, specs, fallbacks)
    }

    /// Build from static terminal names without constructing the grammar IR.
    pub(crate) fn build_names(
        terminal_names: &[&str],
        specs: &[TerminalSpec],
        fallbacks: &[(TokenKindId, TerminalId)],
    ) -> Result<Self, String> {
        let views: Vec<TerminalSpecView<'_>> = specs
            .iter()
            .map(|spec| TerminalSpecView {
                token_kind: spec.token_kind,
                flags: spec.flags,
                texts: spec.texts.iter().map(AsRef::as_ref).collect(),
                special: spec.special,
            })
            .collect();
        Self::build_views(terminal_names, &views, fallbacks)
    }

    /// Build from owned/borrowed package terminal metadata views.
    pub(crate) fn build_views(
        terminal_names: &[&str],
        specs: &[TerminalSpecView<'_>],
        fallbacks: &[(TokenKindId, TerminalId)],
    ) -> Result<Self, String> {
        if specs.len() != terminal_names.len() {
            return Err(format!(
                "terminal spec count {} does not match grammar terminal count {}",
                specs.len(),
                terminal_names.len()
            ));
        }
        let mut max_kind = 0usize;
        for spec in specs {
            max_kind = max_kind.max(spec.token_kind as usize);
        }
        for &(kind, _) in fallbacks {
            max_kind = max_kind.max(kind as usize);
        }
        let mut exact: Vec<HashMap<String, TerminalId>> =
            (0..=max_kind).map(|_| HashMap::new()).collect();
        let mut by_kind: Vec<Option<TerminalId>> = vec![None; max_kind + 1];
        for (index, spec) in specs.iter().enumerate() {
            let terminal = u16::try_from(index).map_err(|_| "terminal id overflow")?;
            let kind = spec.token_kind as usize;
            if spec.special {
                if !spec.texts.is_empty() {
                    return Err(format!(
                        "terminal {} is special but also declares literal texts",
                        terminal_names[index]
                    ));
                }
                continue;
            }
            if spec.texts.is_empty() {
                if by_kind[kind].replace(terminal).is_some() {
                    return Err(format!(
                        "token kind {} has multiple default terminals",
                        spec.token_kind
                    ));
                }
                continue;
            }
            for text in &spec.texts {
                if exact[kind].insert((*text).to_owned(), terminal).is_some() {
                    return Err(format!(
                        "duplicate terminal literal {text:?} for token kind {}",
                        spec.token_kind
                    ));
                }
            }
        }
        let mut fallback: Vec<Option<TerminalId>> = vec![None; max_kind + 1];
        for &(kind, terminal) in fallbacks {
            if terminal as usize >= terminal_names.len() {
                return Err(format!("fallback terminal id {terminal} out of range"));
            }
            if fallback[kind as usize].replace(terminal).is_some() {
                return Err(format!("duplicate fallback mapping for token kind {kind}"));
            }
        }
        Ok(Self {
            exact,
            by_kind,
            fallback,
        })
    }

    /// Map one token kind + source text through the declarative table.
    #[must_use]
    pub fn lookup(&self, token_kind: TokenKindId, text: &str) -> Option<TerminalId> {
        let kind = token_kind as usize;
        if let Some(exact) = self.exact.get(kind)
            && let Some(&terminal) = exact.get(text)
        {
            return Some(terminal);
        }
        self.by_kind.get(kind).copied().flatten()
    }

    /// Fallback terminal used when a syntax token has an error-recovered
    /// mapping. Callers set `TokenFlags::ERROR` on the token.
    #[must_use]
    pub fn fallback(&self, token_kind: TokenKindId) -> Option<TerminalId> {
        self.fallback.get(token_kind as usize).copied().flatten()
    }
}
