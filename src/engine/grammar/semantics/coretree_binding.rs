//! Minimal bridge between generated grammar tables and the production
//! CoreTree schema. This is deliberately not a grammar IR or compiler layer:
//! it maps terminals, reductions, RHS field positions, and recovery artifacts
//! onto a validated `LanguageSpec` and CoreTree construction behavior.

use crate::engine::grammar::lr::ParseTable;
use crate::engine::grammar::package::AutomaticSemicolonSpec;
use crate::engine::grammar::{Grammar, GrammarMetadata, ProductionId, TerminalId};
use crate::engine::schema::{
    FieldId, LanguageSpec, NodeFlags, NodeKindId, TokenFlags, TokenKindId,
};

/// Mapping for one grammar terminal (EOF is handled by the table runtime).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TerminalBinding {
    pub token_kind: TokenKindId,
    pub flags: TokenFlags,
}

/// Construction behavior for one grammar production reduction.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProductionBehavior {
    /// Do not create a GreenNode; forward the single RHS semantic value
    /// unchanged. This keeps grammar-only alias/list-wrapper productions out
    /// of the production tree unless the schema explicitly requires a node.
    Transparent,
    /// Create a GreenNode with this schema kind. `fields[i]` is the FieldId
    /// attached to the edge for RHS child `i` (0 means no field).
    Node {
        kind: NodeKindId,
        fields: Vec<FieldId>,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProductionBinding {
    pub behavior: ProductionBehavior,
}

/// Bounded insertion recovery for selected terminals at explicit sync points.
/// The grammar binding opts in; generated recovery remains fail-closed elsewhere.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GeneratedRecoveryPolicy {
    pub insertion_terminal: TerminalId,
    pub synchronization_terminals: Vec<TerminalId>,
    /// Report the unexpected synchronization token (matching frontends that
    /// recover by consuming it) instead of exposing only the synthetic insert.
    pub report_sync_token_as_unexpected: bool,
    /// Also try inserting the configured missing terminal at arbitrary error
    /// cells when the insertion shift is viable (bounded by repeated-state
    /// guards and recovery/token budgets).
    pub general_insertion: bool,
}

/// Recovery mapping for error/missing artifacts created by generated parsing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RecoveryBinding {
    pub error_node_kind: NodeKindId,
    pub error_node_flags: NodeFlags,
    pub error_token_kind: TokenKindId,
    pub error_token_flags: TokenFlags,
    pub missing_token_kind: TokenKindId,
    pub missing_token_flags: TokenFlags,
}

/// Versioned mapping between one generated grammar/table and one production
/// LanguageSpec. Binding is intentionally explicit and immutable after build.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GrammarSchemaBinding {
    pub grammar_name: String,
    pub grammar_version: u32,
    pub grammar_digest: u64,
    pub language_id: std::borrow::Cow<'static, str>,
    pub grammar_schema_version: u32,
    pub node_schema_version: u32,
    pub frontend_contract_version: u32,
    pub terminals: Vec<Option<TerminalBinding>>,
    pub productions: Vec<ProductionBinding>,
    /// Node kind expected from a reduction of the grammar start symbol.
    /// Usually this is the language root; item frontends may bind a top-level
    /// declaration kind instead.
    pub entry_kind: NodeKindId,
    /// True for productions whose LHS is the grammar start symbol.
    entry_productions: Vec<bool>,
    /// Per-reduction flags, kept outside GreenNode construction policy.
    production_flags: Vec<NodeFlags>,
    /// Node kinds whose productions are flattened into their parent's child
    /// list during reduction instead of materializing transient wrapper nodes.
    flattened_sequence_kinds: Vec<NodeKindId>,
    pub recovery: RecoveryBinding,
    pub recovery_policy: Option<GeneratedRecoveryPolicy>,
    automatic_semicolon: Option<AutomaticSemicolonSpec>,
}

impl GrammarSchemaBinding {
    /// Automatic-semicolon policy attached to this binding, if any.
    #[must_use]
    pub fn automatic_semicolon(&self) -> Option<&AutomaticSemicolonSpec> {
        self.automatic_semicolon.as_ref()
    }

    /// Construct and validate a binding. Returns an error string for version,
    /// kind, field, RHS-length, root, or recovery incompatibilities.
    #[allow(clippy::too_many_arguments)]
    pub fn bind(
        grammar: &Grammar,
        table: &ParseTable,
        spec: &LanguageSpec,
        terminals: Vec<Option<TerminalBinding>>,
        productions: Vec<ProductionBinding>,
        recovery: RecoveryBinding,
    ) -> Result<Self, String> {
        Self::bind_entry(
            grammar,
            table,
            spec,
            spec.root_kind,
            terminals,
            productions,
            recovery,
        )
    }

    /// Bind a generated grammar whose start production builds an entry kind
    /// other than the LanguageSpec root (for example, one top-level item).
    #[allow(clippy::too_many_arguments)]
    pub fn bind_entry(
        grammar: &Grammar,
        table: &ParseTable,
        spec: &LanguageSpec,
        entry_kind: NodeKindId,
        terminals: Vec<Option<TerminalBinding>>,
        productions: Vec<ProductionBinding>,
        recovery: RecoveryBinding,
    ) -> Result<Self, String> {
        let production_flags = vec![NodeFlags::NONE; productions.len()];
        Self::bind_entry_with_flags(
            grammar,
            table,
            spec,
            entry_kind,
            terminals,
            productions,
            production_flags,
            recovery,
        )
    }

    /// Variant of `bind_entry` that supplies schema flags for node-producing
    /// reductions. Transparent reductions must have `NodeFlags::NONE`.
    #[allow(clippy::too_many_arguments)]
    pub fn bind_entry_with_flags(
        grammar: &Grammar,
        table: &ParseTable,
        spec: &LanguageSpec,
        entry_kind: NodeKindId,
        terminals: Vec<Option<TerminalBinding>>,
        productions: Vec<ProductionBinding>,
        production_flags: Vec<NodeFlags>,
        recovery: RecoveryBinding,
    ) -> Result<Self, String> {
        let terminal_names: Vec<&str> = grammar.terminals.iter().map(String::as_str).collect();
        let metadata = GrammarMetadata {
            name: &grammar.name,
            version: grammar.version,
            start: grammar.start,
            production_count: grammar.productions.len(),
            grammar_digest: grammar.grammar_digest,
            terminals: &terminal_names,
        };
        Self::bind_entry_with_metadata(
            &metadata,
            table,
            spec,
            entry_kind,
            terminals,
            productions,
            production_flags,
            recovery,
        )
    }

    /// Bind from allocation-free generated grammar metadata.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn bind_entry_with_metadata(
        grammar: &GrammarMetadata<'_>,
        table: &ParseTable,
        spec: &LanguageSpec,
        entry_kind: NodeKindId,
        terminals: Vec<Option<TerminalBinding>>,
        productions: Vec<ProductionBinding>,
        production_flags: Vec<NodeFlags>,
        recovery: RecoveryBinding,
    ) -> Result<Self, String> {
        if grammar.name != table.grammar_name
            || grammar.version != table.grammar_version
            || grammar.grammar_digest != table.grammar_digest
        {
            return Err("grammar and parse table provenance mismatch".to_owned());
        }
        if spec.grammar_schema_version == 0 {
            return Err("language spec has no grammar_schema_version".to_owned());
        }
        if spec.grammar_schema_version != grammar.version {
            return Err(format!(
                "grammar version {} != language spec grammar_schema_version {}",
                grammar.version, spec.grammar_schema_version
            ));
        }
        if spec.node_schema_version == 0 || spec.frontend_contract_version == 0 {
            return Err("language spec versions must be non-zero".to_owned());
        }
        if spec.node_name(spec.root_kind).is_none()
            || spec.node_name(spec.error_kind).is_none()
            || spec.node_name(entry_kind).is_none()
        {
            return Err("language spec root/entry/error node kinds are not declared".to_owned());
        }
        if spec.token_name(recovery.error_token_kind).is_none()
            || spec.token_name(recovery.missing_token_kind).is_none()
            || spec.node_name(recovery.error_node_kind).is_none()
        {
            return Err("recovery mapping references undeclared schema kinds".to_owned());
        }
        if !recovery.error_node_flags.contains(NodeFlags::ERROR) {
            return Err("recovery error node flags must include ERROR".to_owned());
        }
        if !recovery.error_token_flags.contains(TokenFlags::ERROR) {
            return Err("recovery error token flags must include ERROR".to_owned());
        }
        if !recovery.missing_token_flags.contains(TokenFlags::MISSING) {
            return Err("missing token flags must include MISSING".to_owned());
        }
        let expected_terminals = grammar.terminals.len();
        if terminals.len() != expected_terminals {
            return Err(format!(
                "terminal binding count {} != grammar terminal count {expected_terminals}",
                terminals.len()
            ));
        }
        if table.terminal_count as usize != expected_terminals + 1 {
            return Err(format!(
                "table terminal count {} != grammar terminals + EOF {}",
                table.terminal_count,
                expected_terminals + 1
            ));
        }
        for (terminal, binding) in terminals.iter().enumerate() {
            let Some(binding) = binding else {
                return Err(format!(
                    "terminal {terminal} '{}' has no binding",
                    grammar.terminals[terminal]
                ));
            };
            if spec.token_name(binding.token_kind).is_none() {
                return Err(format!(
                    "terminal {terminal} maps to undeclared token kind {}",
                    binding.token_kind
                ));
            }
            let spec_trivia = spec.is_trivia_token(binding.token_kind);
            if spec_trivia != binding.flags.contains(TokenFlags::TRIVIA) {
                return Err(format!(
                    "terminal {terminal} trivia flag disagrees with schema token kind {}",
                    binding.token_kind
                ));
            }
        }
        if productions.len() != table.production_rhs_len.len()
            || productions.len() != table.production_lhs.len()
        {
            return Err(format!(
                "production binding count {} != table production count {}",
                productions.len(),
                table.production_rhs_len.len()
            ));
        }
        if production_flags.len() != productions.len() {
            return Err(format!(
                "production flag count {} != production count {}",
                production_flags.len(),
                productions.len()
            ));
        }
        let mut start_has_binding = false;
        for (production, binding) in productions.iter().enumerate() {
            let rhs_len = table.production_rhs_len[production] as usize;
            let lhs = table.production_lhs[production];
            match &binding.behavior {
                ProductionBehavior::Transparent => {
                    if !production_flags[production].is_empty() {
                        return Err(format!(
                            "transparent production {production} cannot carry node flags"
                        ));
                    }
                    if rhs_len != 1 {
                        return Err(format!(
                            "production {production} transparent behavior requires rhs_len 1, got {rhs_len}"
                        ));
                    }
                }
                ProductionBehavior::Node { kind, fields } => {
                    if spec.node_name(*kind).is_none() {
                        return Err(format!(
                            "production {production} references undeclared node kind {kind}"
                        ));
                    }
                    if fields.len() != rhs_len {
                        return Err(format!(
                            "production {production} field map length {} != rhs_len {rhs_len}",
                            fields.len()
                        ));
                    }
                    for &field in fields {
                        if field != 0 && spec.field_name(field).is_none() {
                            return Err(format!(
                                "production {production} references undeclared field {field}"
                            ));
                        }
                    }
                    if lhs == grammar.start {
                        start_has_binding = true;
                        if *kind != entry_kind {
                            return Err(format!(
                                "start production {production} creates kind {kind}, expected entry kind {entry_kind}"
                            ));
                        }
                    }
                }
            }
            if lhs == grammar.start && matches!(binding.behavior, ProductionBehavior::Transparent) {
                return Err(format!(
                    "start production {production} cannot be transparent"
                ));
            }
        }
        if !start_has_binding {
            return Err("grammar has no node-producing start production binding".to_owned());
        }
        Ok(Self {
            grammar_name: grammar.name.to_owned(),
            grammar_version: grammar.version,
            grammar_digest: grammar.grammar_digest,
            language_id: spec.id.clone(),
            grammar_schema_version: spec.grammar_schema_version,
            node_schema_version: spec.node_schema_version,
            frontend_contract_version: spec.frontend_contract_version,
            terminals,
            entry_kind,
            entry_productions: table
                .production_lhs
                .iter()
                .map(|&lhs| lhs == grammar.start)
                .collect(),
            production_flags,
            flattened_sequence_kinds: Vec::new(),
            productions,
            recovery,
            recovery_policy: None,
            automatic_semicolon: None,
        })
    }

    #[must_use]
    #[inline]
    pub fn terminal(&self, terminal: TerminalId) -> Option<TerminalBinding> {
        self.terminals.get(terminal as usize).copied().flatten()
    }

    #[must_use]
    #[inline]
    pub fn production(&self, production: ProductionId) -> Option<&ProductionBinding> {
        self.productions.get(production as usize)
    }

    #[must_use]
    #[inline]
    pub(super) fn is_transparent_production(&self, production: ProductionId) -> bool {
        self.productions
            .get(production as usize)
            .is_some_and(|binding| matches!(binding.behavior, ProductionBehavior::Transparent))
    }

    #[must_use]
    #[inline]
    pub fn production_flags(&self, production: ProductionId) -> NodeFlags {
        self.production_flags
            .get(production as usize)
            .copied()
            .unwrap_or(NodeFlags::NONE)
    }

    /// Opt into flattened sequence accumulation for productions whose binding
    /// kind is one of `kinds`. The final tree shape is identical to
    /// materializing the wrapper node and flattening it afterwards.
    #[must_use]
    pub fn with_flattened_sequence_kinds(mut self, kinds: &[NodeKindId]) -> Self {
        self.flattened_sequence_kinds = kinds.to_vec();
        self
    }

    #[must_use]
    #[inline]
    pub(super) fn is_flattened_sequence(&self, kind: NodeKindId) -> bool {
        self.flattened_sequence_kinds.contains(&kind)
    }

    #[must_use]
    pub(super) fn is_entry_production(&self, production: ProductionId) -> bool {
        self.entry_productions
            .get(production as usize)
            .copied()
            .unwrap_or(false)
    }

    /// Check that a parse table still matches this binding's grammar provenance.
    /// Whether `lookahead` is a configured sync token that should be reported
    /// as an unexpected token instead of only the synthetic insertion.
    #[must_use]
    pub(super) fn reports_sync_token_as_unexpected(&self, lookahead: TerminalId) -> bool {
        self.recovery_policy.as_ref().is_some_and(|policy| {
            policy.synchronization_terminals.contains(&lookahead)
                && policy.report_sync_token_as_unexpected
        })
    }

    /// Recovery insertion decision for an error cell: returns the configured
    /// insertion terminal and whether the lookahead is a synchronization token.
    #[must_use]
    #[inline]
    pub(super) fn recovery_insertion_for_error(
        &self,
        lookahead: TerminalId,
    ) -> Option<(TerminalId, bool)> {
        let policy = self.recovery_policy.as_ref()?;
        if policy.synchronization_terminals.contains(&lookahead) {
            Some((policy.insertion_terminal, true))
        } else if policy.general_insertion {
            Some((policy.insertion_terminal, false))
        } else {
            None
        }
    }

    pub fn with_automatic_semicolon(
        mut self,
        policy: Option<AutomaticSemicolonSpec>,
    ) -> Result<Self, String> {
        if let Some(policy) = &policy {
            let declared = |terminal: TerminalId| self.terminal(terminal).is_some();
            if !declared(policy.terminal)
                || policy
                    .restricted_after
                    .iter()
                    .chain(policy.forbidden_after.iter())
                    .chain(policy.non_terminating_after.iter())
                    .chain(policy.restricted_before.iter())
                    .chain(policy.forbidden_before.iter())
                    .any(|terminal| !declared(*terminal))
            {
                return Err("automatic-semicolon policy references an unbound terminal".to_owned());
            }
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
                return Err(
                    "automatic-semicolon terminator cannot be classified as a boundary".to_owned(),
                );
            }
            if policy
                .restricted_after
                .iter()
                .any(|terminal| policy.forbidden_after.contains(terminal))
                || policy
                    .non_terminating_after
                    .iter()
                    .any(|terminal| policy.restricted_after.contains(terminal))
                || policy
                    .restricted_before
                    .iter()
                    .any(|terminal| policy.forbidden_before.contains(terminal))
            {
                return Err(
                    "automatic-semicolon terminal cannot be both restricted and forbidden"
                        .to_owned(),
                );
            }
        }
        self.automatic_semicolon = policy;
        Ok(self)
    }

    pub fn with_recovery_policy(mut self, policy: GeneratedRecoveryPolicy) -> Result<Self, String> {
        if self.terminal(policy.insertion_terminal).is_none() {
            return Err("recovery insertion terminal is not bound".to_owned());
        }
        if policy.synchronization_terminals.is_empty()
            || policy
                .synchronization_terminals
                .iter()
                .any(|terminal| self.terminal(*terminal).is_none())
        {
            return Err("recovery synchronization terminals are invalid".to_owned());
        }
        self.recovery_policy = Some(policy);
        Ok(self)
    }

    #[must_use]
    pub fn compatible_with(&self, table: &ParseTable) -> bool {
        self.grammar_name == table.grammar_name
            && self.grammar_version == table.grammar_version
            && self.grammar_digest == table.grammar_digest
            && self.productions.len() == table.production_rhs_len.len()
            && self.productions.len() == table.production_lhs.len()
            && self.entry_productions.len() == self.productions.len()
            && self.production_flags.len() == self.productions.len()
            && self.terminals.len() + 1 == table.terminal_count as usize
    }
}

/// Validate that a binding is compatible with both a parse table and the
/// target language schema/contract versions.
pub(super) fn validate_entry_binding(
    table: &ParseTable,
    binding: &GrammarSchemaBinding,
    spec: &LanguageSpec,
) -> Result<(), &'static str> {
    if !binding.compatible_with(table)
        || binding.language_id != spec.id
        || binding.grammar_schema_version != spec.grammar_schema_version
        || binding.node_schema_version != spec.node_schema_version
        || binding.frontend_contract_version != spec.frontend_contract_version
        || spec.node_name(binding.entry_kind).is_none()
    {
        return Err("grammar_binding_mismatch");
    }
    if spec.node_name(binding.recovery.error_node_kind).is_none()
        || spec.token_name(binding.recovery.error_token_kind).is_none()
        || !binding.recovery.error_node_flags.contains(NodeFlags::ERROR)
        || !binding
            .recovery
            .error_token_flags
            .contains(TokenFlags::ERROR)
    {
        return Err("grammar_recovery_binding_mismatch");
    }
    Ok(())
}

/// A grammar/table/schema bundle whose compatibility was validated once at a
/// trust boundary or immutable artifact construction point. Internal execution
/// paths receive this context instead of re-running compatibility checks for
/// every item/document.
#[derive(Clone, Copy)]
pub(crate) struct ValidatedEntry<'a> {
    pub(crate) table: &'a ParseTable,
    pub(crate) binding: &'a GrammarSchemaBinding,
    pub(crate) spec: &'a LanguageSpec,
}

impl<'a> ValidatedEntry<'a> {
    pub(crate) fn validate(
        table: &'a ParseTable,
        binding: &'a GrammarSchemaBinding,
        spec: &'a LanguageSpec,
    ) -> Result<Self, &'static str> {
        validate_entry_binding(table, binding, spec)?;
        Ok(Self {
            table,
            binding,
            spec,
        })
    }

    /// Construct from immutable artifacts that were validated when built.
    /// Callers must own that lifetime guarantee; public entry points use
    /// [`Self::validate`] instead.
    pub(crate) fn trusted(
        table: &'a ParseTable,
        binding: &'a GrammarSchemaBinding,
        spec: &'a LanguageSpec,
    ) -> Self {
        Self {
            table,
            binding,
            spec,
        }
    }
}
