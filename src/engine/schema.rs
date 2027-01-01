//! Versioned language specification: syntax schema, capabilities, projection
//! cut contracts, and validation for the Phase 12 core engine.

use std::borrow::Cow;
use std::fmt;

pub type NodeKindId = u16;
pub type FieldId = u16;
pub type TokenKindId = u16;

pub const TOKEN_EOF: TokenKindId = 0;
pub const TOKEN_ERROR: TokenKindId = 1;
pub const TOKEN_MISSING: TokenKindId = 2;
pub const FIRST_CUSTOM_TOKEN: TokenKindId = 16;

/// Flags attached to syntax nodes in the persistent green tree.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct NodeFlags(pub u16);

impl NodeFlags {
    pub const NONE: Self = Self(0);
    pub const ERROR: Self = Self(1);
    pub const RECOVERED: Self = Self(2);
    pub const OPAQUE: Self = Self(4);
    pub const TOP_ITEM: Self = Self(8);
    pub const CONTEXT_SENSITIVE: Self = Self(16);
    pub const PARTIAL: Self = Self(32);

    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[must_use]
    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

impl std::ops::BitOr for NodeFlags {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl std::ops::BitOrAssign for NodeFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

/// Flags attached to leaf tokens in the persistent green tree.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct TokenFlags(pub u16);

impl TokenFlags {
    pub const NONE: Self = Self(0);
    pub const LINE_BREAK_BEFORE: Self = Self(1);
    pub const TRIVIA: Self = Self(2);
    pub const SYNTHETIC: Self = Self(4);
    pub const ERROR: Self = Self(8);
    pub const MISSING: Self = Self(16);
    pub const OPAQUE: Self = Self(32);
    pub const IGNORABLE: Self = Self(64);
    pub const DOC: Self = Self(128);

    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[must_use]
    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

impl std::ops::BitOr for TokenFlags {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl std::ops::BitOrAssign for TokenFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NodeKindSpec {
    pub id: NodeKindId,
    pub name: Cow<'static, str>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FieldSpec {
    pub id: FieldId,
    pub name: Cow<'static, str>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TokenKindSpec {
    pub id: TokenKindId,
    pub name: Cow<'static, str>,
    pub is_trivia: bool,
}

/// Projection cut classes required by `CORE-CONTRACTS` C3. A projection cut is
/// an explicit contract, never an implicit body/initializer skip.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectionCutKind {
    Recognize,
    Summarize,
    DescendSelective,
    SkipCertified,
    Defer,
    Unsupported,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectionCutSpec {
    /// Stable language-local cut identifier (production/occurrence).
    pub id: Cow<'static, str>,
    pub kind: ProjectionCutKind,
    /// Observable classification/summary values required from this cut.
    pub observable_summary: Cow<'static, str>,
    /// Required entry lexical/parser context.
    pub entry_context: Cow<'static, str>,
    /// Required exit lexical/parser context or boundary expectation.
    pub exit_context: Cow<'static, str>,
    /// Behavior on malformed/uncertain input (widen/fallback/unsupported).
    pub failure_behavior: Cow<'static, str>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Capabilities {
    pub full_syntax: bool,
    pub surface_syntax: bool,
    pub incremental: bool,
    pub queries: bool,
    pub recovery: bool,
    /// Compiled outline projection is distinct from the legacy streaming
    /// outline path; it requires explicit cut contracts and qualification.
    pub outline_projection: bool,
    pub facts_projection: bool,
}

/// Static, versioned language specification. Generated/local artifacts and
/// manifests reference these versions and identifiers.
#[derive(Clone, Debug)]
pub struct LanguageSpec {
    pub id: Cow<'static, str>,
    pub name: Cow<'static, str>,
    pub schema_version: u32,
    /// Grammar/recognition artifact version (0 when not grammar-derived).
    pub grammar_schema_version: u32,
    pub node_schema_version: u32,
    /// Projection-cut contract version (0 when outline projection is not
    /// claimed).
    pub outline_projection_version: u32,
    /// Syntax-facts schema version (0 when no facts projection is declared).
    pub facts_schema_version: u32,
    pub frontend_contract_version: u32,
    pub root_kind: NodeKindId,
    pub error_kind: NodeKindId,
    pub node_kinds: Cow<'static, [NodeKindSpec]>,
    pub fields: Cow<'static, [FieldSpec]>,
    pub token_kinds: Cow<'static, [TokenKindSpec]>,
    pub projection_cuts: Cow<'static, [ProjectionCutSpec]>,
    pub capabilities: Capabilities,
    pub unsupported: Cow<'static, [Cow<'static, str>]>,
}

impl LanguageSpec {
    #[must_use]
    pub fn node_name(&self, id: NodeKindId) -> Option<&str> {
        if let Some(index) = id.checked_sub(1)
            && let Some(kind) = self.node_kinds.get(index as usize)
            && kind.id == id
        {
            return Some(kind.name.as_ref());
        }
        self.node_kinds
            .iter()
            .find(|kind| kind.id == id)
            .map(|kind| kind.name.as_ref())
    }

    #[must_use]
    pub fn field_name(&self, id: FieldId) -> Option<&str> {
        if id == 0 {
            return Some("");
        }
        if let Some(index) = id.checked_sub(1)
            && let Some(field) = self.fields.get(index as usize)
            && field.id == id
        {
            return Some(field.name.as_ref());
        }
        self.fields
            .iter()
            .find(|field| field.id == id)
            .map(|field| field.name.as_ref())
    }

    #[must_use]
    pub fn token_name(&self, id: TokenKindId) -> Option<&str> {
        if let Ok(index) = self.token_kinds.binary_search_by_key(&id, |token| token.id) {
            return Some(self.token_kinds[index].name.as_ref());
        }
        self.token_kinds
            .iter()
            .find(|token| token.id == id)
            .map(|token| token.name.as_ref())
    }

    #[must_use]
    pub fn is_trivia_token(&self, id: TokenKindId) -> bool {
        if let Ok(index) = self.token_kinds.binary_search_by_key(&id, |token| token.id) {
            return self.token_kinds[index].is_trivia;
        }
        self.token_kinds
            .iter()
            .find(|token| token.id == id)
            .is_some_and(|token| token.is_trivia)
    }
}

/// Schema/grammar validation report.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SpecValidation {
    pub errors: Vec<String>,
}

impl SpecValidation {
    #[must_use]
    pub fn is_ok(&self) -> bool {
        self.errors.is_empty()
    }

    pub fn into_result(self) -> Result<(), Vec<String>> {
        if self.errors.is_empty() {
            Ok(())
        } else {
            Err(self.errors)
        }
    }
}

impl fmt::Display for SpecValidation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, error) in self.errors.iter().enumerate() {
            if index > 0 {
                f.write_str("; ")?;
            }
            f.write_str(error)?;
        }
        Ok(())
    }
}

/// Validate node/field/token ids, capabilities, and projection-cut contracts.
#[must_use]
pub fn validate_spec(spec: &LanguageSpec) -> SpecValidation {
    let mut errors = Vec::new();
    if spec.id.is_empty() {
        errors.push("language id must not be empty".to_owned());
    }
    if spec.name.is_empty() {
        errors.push("language name must not be empty".to_owned());
    }
    if spec.schema_version == 0 {
        errors.push("schema_version must be non-zero".to_owned());
    }
    if spec.frontend_contract_version == 0 {
        errors.push("frontend_contract_version must be non-zero".to_owned());
    }
    if spec.grammar_schema_version == 0 {
        errors.push("grammar_schema_version must be non-zero".to_owned());
    }
    if spec.node_schema_version == 0 {
        errors.push("node_schema_version must be non-zero".to_owned());
    }
    if spec.capabilities.outline_projection && spec.outline_projection_version == 0 {
        errors.push("outline_projection requires outline_projection_version".to_owned());
    }
    if spec.capabilities.facts_projection && spec.facts_schema_version == 0 {
        errors.push("facts_projection requires facts_schema_version".to_owned());
    }
    if spec.node_kinds.is_empty() {
        errors.push("node_kinds must not be empty".to_owned());
    }
    if spec.token_kinds.is_empty() {
        errors.push("token_kinds must not be empty".to_owned());
    }
    if !spec.node_kinds.iter().any(|kind| kind.id == spec.root_kind) {
        errors.push("root_kind is not declared in node_kinds".to_owned());
    }
    if !spec
        .node_kinds
        .iter()
        .any(|kind| kind.id == spec.error_kind)
    {
        errors.push("error_kind is not declared in node_kinds".to_owned());
    }
    if spec.root_kind == spec.error_kind {
        errors.push("root_kind and error_kind must differ".to_owned());
    }
    for (index, kind) in spec.node_kinds.iter().enumerate() {
        if kind.id == 0 {
            errors.push("node kind id 0 is reserved".to_owned());
        }
        if kind.name.is_empty() {
            errors.push("node kind name must not be empty".to_owned());
        }
        for duplicate in &spec.node_kinds[index + 1..] {
            if duplicate.id == kind.id {
                errors.push(format!("duplicate node kind id {}", kind.id));
            }
            if duplicate.name == kind.name {
                errors.push(format!("duplicate node kind name {}", kind.name));
            }
        }
    }
    for (index, field) in spec.fields.iter().enumerate() {
        if field.id == 0 {
            errors.push("field id 0 is reserved for no field".to_owned());
        }
        if field.name.is_empty() {
            errors.push("field name must not be empty".to_owned());
        }
        for duplicate in &spec.fields[index + 1..] {
            if duplicate.id == field.id {
                errors.push(format!("duplicate field id {}", field.id));
            }
            if duplicate.name == field.name {
                errors.push(format!("duplicate field name {}", field.name));
            }
        }
    }
    for (index, token) in spec.token_kinds.iter().enumerate() {
        if token.id < FIRST_CUSTOM_TOKEN && token.id != TOKEN_EOF {
            errors.push(format!(
                "token kind {} collides with reserved ids",
                token.id
            ));
        }
        if token.name.is_empty() {
            errors.push("token kind name must not be empty".to_owned());
        }
        for duplicate in &spec.token_kinds[index + 1..] {
            if duplicate.id == token.id {
                errors.push(format!("duplicate token kind id {}", token.id));
            }
            if duplicate.name == token.name {
                errors.push(format!("duplicate token kind name {}", token.name));
            }
        }
    }
    if spec.capabilities.outline_projection && spec.projection_cuts.is_empty() {
        errors.push("outline_projection capability requires projection cut contracts".to_owned());
    }
    if spec.capabilities.incremental && !spec.capabilities.full_syntax {
        errors.push("incremental capability requires full_syntax".to_owned());
    }
    for (index, cut) in spec.projection_cuts.iter().enumerate() {
        if cut.id.is_empty() {
            errors.push("projection cut id must not be empty".to_owned());
        }
        if cut.entry_context.is_empty() {
            errors.push(format!("projection cut {} missing entry_context", cut.id));
        }
        if cut.exit_context.is_empty() {
            errors.push(format!("projection cut {} missing exit_context", cut.id));
        }
        if cut.failure_behavior.is_empty() {
            errors.push(format!(
                "projection cut {} missing failure_behavior",
                cut.id
            ));
        }
        if matches!(
            cut.kind,
            ProjectionCutKind::Summarize
                | ProjectionCutKind::SkipCertified
                | ProjectionCutKind::DescendSelective
        ) && cut.observable_summary.is_empty()
        {
            errors.push(format!(
                "projection cut {} requires observable_summary for {:?}",
                cut.id, cut.kind
            ));
        }
        for duplicate in &spec.projection_cuts[index + 1..] {
            if duplicate.id == cut.id {
                errors.push(format!("duplicate projection cut id {}", cut.id));
            }
        }
    }
    SpecValidation { errors }
}

#[cfg(test)]
mod tests {
    use super::*;

    static NODES: [NodeKindSpec; 2] = [
        NodeKindSpec {
            id: 1,
            name: std::borrow::Cow::Borrowed("Root"),
        },
        NodeKindSpec {
            id: 2,
            name: std::borrow::Cow::Borrowed("Error"),
        },
    ];
    static FIELDS: [FieldSpec; 1] = [FieldSpec {
        id: 1,
        name: std::borrow::Cow::Borrowed("name"),
    }];
    static TOKENS: [TokenKindSpec; 1] = [TokenKindSpec {
        id: 16,
        name: std::borrow::Cow::Borrowed("Ident"),
        is_trivia: false,
    }];

    fn spec(cuts: &'static [ProjectionCutSpec]) -> LanguageSpec {
        LanguageSpec {
            id: std::borrow::Cow::Borrowed("toy"),
            name: std::borrow::Cow::Borrowed("Toy"),
            schema_version: 1,
            grammar_schema_version: 1,
            node_schema_version: 1,
            outline_projection_version: 1,
            facts_schema_version: 0,
            frontend_contract_version: 1,
            root_kind: 1,
            error_kind: 2,
            node_kinds: std::borrow::Cow::Borrowed(&NODES),
            fields: std::borrow::Cow::Borrowed(&FIELDS),
            token_kinds: std::borrow::Cow::Borrowed(&TOKENS),
            projection_cuts: std::borrow::Cow::Borrowed(cuts),
            capabilities: Capabilities {
                full_syntax: true,
                ..Capabilities::default()
            },
            unsupported: std::borrow::Cow::Borrowed(&[]),
        }
    }

    #[test]
    fn valid_spec_passes() {
        assert!(validate_spec(&spec(&[])).is_ok());
    }

    #[test]
    fn duplicate_ids_and_invalid_roots_fail() {
        static DUP: [NodeKindSpec; 3] = [
            NodeKindSpec {
                id: 1,
                name: std::borrow::Cow::Borrowed("Root"),
            },
            NodeKindSpec {
                id: 1,
                name: std::borrow::Cow::Borrowed("Root"),
            },
            NodeKindSpec {
                id: 2,
                name: std::borrow::Cow::Borrowed("Error"),
            },
        ];
        let mut bad = spec(&[]);
        bad.node_kinds = std::borrow::Cow::Borrowed(&DUP);
        let report = validate_spec(&bad);
        assert!(!report.is_ok());
        assert!(
            report
                .errors
                .iter()
                .any(|e| e.contains("duplicate node kind id"))
        );
        let mut wrong_root = spec(&[]);
        wrong_root.root_kind = 99;
        assert!(!validate_spec(&wrong_root).is_ok());
    }

    #[test]
    fn projection_cut_contracts_are_validated() {
        static BAD: [ProjectionCutSpec; 1] = [ProjectionCutSpec {
            id: std::borrow::Cow::Borrowed("initializer"),
            kind: ProjectionCutKind::Summarize,
            observable_summary: std::borrow::Cow::Borrowed(""),
            entry_context: std::borrow::Cow::Borrowed(""),
            exit_context: std::borrow::Cow::Borrowed("boundary"),
            failure_behavior: std::borrow::Cow::Borrowed("widen"),
        }];
        let mut s = spec(&BAD);
        s.capabilities.outline_projection = true;
        let report = validate_spec(&s);
        assert!(!report.is_ok());
        assert!(report.errors.iter().any(|e| e.contains("entry_context")));
        assert!(
            report
                .errors
                .iter()
                .any(|e| e.contains("observable_summary"))
        );
        static GOOD: [ProjectionCutSpec; 1] = [ProjectionCutSpec {
            id: std::borrow::Cow::Borrowed("initializer"),
            kind: ProjectionCutKind::Summarize,
            observable_summary: std::borrow::Cow::Borrowed("Function vs Value classification"),
            entry_context: std::borrow::Cow::Borrowed("variable declaration initializer after ="),
            exit_context: std::borrow::Cow::Borrowed("; or ASI boundary"),
            failure_behavior: std::borrow::Cow::Borrowed("descend or widen reparse"),
        }];
        assert!(validate_spec(&spec(&GOOD)).is_ok());
    }
}
