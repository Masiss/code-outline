//! File-level observable interface summary for dependency-aware reuse.
//!
//! The summary fingerprints only facts that cross-file relationship/check
//! consumers can observe: language/coverage, declarations (including ranges
//! because findings report target locations), imports/exports and semantic
//! contracts. Same-document usages and local bindings are deliberately
//! excluded: body/usage-only edits preserve downstream check results.

use super::types::{
    ArgumentLiterals, CallableContract, CallableSignature, RelationshipSemantics,
    RelationshipSnapshot, TypeKind,
};

struct Hasher(u64);

impl Hasher {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325_u64)
    }

    fn byte(&mut self, value: u8) {
        self.0 ^= u64::from(value);
        self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
    }

    fn u64(&mut self, value: u64) {
        for byte in value.to_le_bytes() {
            self.byte(byte);
        }
    }

    fn u32(&mut self, value: u32) {
        for byte in value.to_le_bytes() {
            self.byte(byte);
        }
    }

    fn bool(&mut self, value: bool) {
        self.byte(u8::from(value));
    }

    fn bytes(&mut self, value: &[u8]) {
        self.u64(value.len() as u64);
        for byte in value {
            self.byte(*byte);
        }
    }

    fn str(&mut self, value: &str) {
        self.bytes(value.as_bytes());
    }

    fn opt_str(&mut self, value: Option<&str>) {
        match value {
            Some(value) => {
                self.byte(1);
                self.str(value);
            }
            None => self.byte(0),
        }
    }

    fn opt_u32(&mut self, value: Option<u32>) {
        match value {
            Some(value) => {
                self.byte(1);
                self.u32(value);
            }
            None => self.byte(0),
        }
    }

    fn range(&mut self, value: super::super::types::ByteRange) {
        self.u32(value.start);
        self.u32(value.end);
    }

    fn opt_range(&mut self, value: Option<super::super::types::ByteRange>) {
        match value {
            Some(value) => {
                self.byte(1);
                self.range(value);
            }
            None => self.byte(0),
        }
    }

    fn type_kind(&mut self, value: TypeKind) {
        self.byte(match value {
            TypeKind::Unknown => 0,
            TypeKind::String => 1,
            TypeKind::Number => 2,
            TypeKind::Bool => 3,
            TypeKind::Void => 4,
            TypeKind::StringArray => 5,
            TypeKind::NumberArray => 6,
            TypeKind::BoolArray => 7,
        });
    }

    fn signature(&mut self, value: CallableSignature) {
        self.u64(u64::from(value.min_args));
        self.u64(u64::from(value.max_args));
        self.u64(u64::from(value.param_count));
        self.bool(value.variadic);
    }

    fn opt_signature(&mut self, value: Option<CallableSignature>) {
        match value {
            Some(value) => {
                self.byte(1);
                self.signature(value);
            }
            None => self.byte(0),
        }
    }

    fn argument_literals(&mut self, value: ArgumentLiterals) {
        for index in 0..20 {
            self.type_kind(value.get(index));
        }
    }

    fn contract(&mut self, value: &CallableContract) {
        self.u32(value.declaration);
        self.type_kind(value.return_type);
        self.u64(value.parameter_types.len() as u64);
        for kind in &value.parameter_types {
            self.type_kind(*kind);
        }
        self.bool(value.has_body);
    }

    fn semantics(&mut self, value: &RelationshipSemantics) {
        self.u64(value.contracts.len() as u64);
        for fact in &value.contracts {
            self.contract(fact);
        }
        self.u64(value.returns.len() as u64);
        for fact in &value.returns {
            self.u32(fact.declaration);
            self.range(fact.range);
            match fact.value {
                super::types::ReturnValue::Bare => self.byte(0),
                super::types::ReturnValue::Value(kind) => {
                    self.byte(1);
                    self.type_kind(kind);
                }
            }
        }
        self.u64(value.declaration_types.len() as u64);
        for fact in &value.declaration_types {
            self.u32(fact.declaration);
            self.str(&fact.type_name);
        }
        self.u64(value.variables.len() as u64);
        for fact in &value.variables {
            self.opt_u32(fact.declaration);
            self.opt_u32(fact.binding);
            self.str(&fact.name);
            self.type_kind(fact.declared_type);
            self.opt_range(fact.initializer_range);
            self.type_kind(fact.initializer_kind);
            self.bool(fact.nullable);
        }
        self.u64(value.flow.len() as u64);
        for fact in &value.flow {
            self.u32(fact.declaration);
            self.bool(fact.falls_through);
        }
        self.u64(value.unreachable.len() as u64);
        for fact in &value.unreachable {
            self.opt_u32(fact.declaration);
            self.str(&fact.name);
            self.range(fact.range);
        }
        self.u64(value.assignments.len() as u64);
        for fact in &value.assignments {
            self.opt_u32(fact.binding);
            self.opt_u32(fact.declaration);
            self.str(&fact.name);
            self.range(fact.target_range);
            self.range(fact.value_range);
            self.type_kind(fact.value_kind);
        }
        self.u64(value.return_expressions.len() as u64);
        for fact in &value.return_expressions {
            self.u32(fact.declaration);
            self.range(fact.range);
            self.range(fact.expression_range);
            self.str(&fact.name);
            self.u64(fact.qualifier.len() as u64);
            for segment in &fact.qualifier {
                self.str(segment);
            }
            self.byte(match fact.kind {
                super::types::ReturnExprKind::Identifier => 0,
                super::types::ReturnExprKind::Call => 1,
            });
            self.opt_u32(fact.argument_count.map(u32::from));
            self.argument_literals(fact.argument_literals);
        }
        self.u64(value.heritage.len() as u64);
        for fact in &value.heritage {
            self.u32(fact.declaration);
            self.str(&fact.name);
        }
        self.u64(value.nullable_accesses.len() as u64);
        for fact in &value.nullable_accesses {
            self.opt_u32(fact.binding);
            self.str(&fact.name);
            self.str(&fact.member);
            self.range(fact.range);
        }
    }
}

pub(super) fn interface_fingerprint(snapshot: &RelationshipSnapshot) -> u64 {
    let mut hash = Hasher::new();
    hash.str(snapshot.language_id);
    let coverage = snapshot.coverage;
    hash.byte(u8::from(coverage.lexical_usages));
    hash.byte(u8::from(coverage.declarations_truncated));
    hash.byte(u8::from(coverage.usages_truncated));
    hash.byte(u8::from(coverage.imports_truncated));
    hash.byte(u8::from(coverage.exports_truncated));
    hash.byte(u8::from(coverage.bindings_truncated));
    hash.byte(u8::from(coverage.semantics_truncated));
    hash.byte(u8::from(coverage.parse_uncertain));
    hash.u64(snapshot.declarations.len() as u64);
    for declaration in &snapshot.declarations {
        hash.str(&declaration.name);
        hash.byte(declaration.kind as u8);
        hash.range(declaration.name_range);
        hash.range(declaration.range);
        hash.range(declaration.signature_range);
        hash.u64(declaration.signature_fingerprint);
        hash.u32(declaration.signature_len);
        hash.opt_u32(declaration.parent);
        hash.bool(declaration.member);
        hash.bool(declaration.exported);
        hash.byte(declaration.visibility as u8);
        hash.opt_signature(declaration.signature);
        hash.byte(declaration.evidence as u8);
    }
    hash.u64(snapshot.imports.len() as u64);
    for import in &snapshot.imports {
        hash.str(&import.specifier);
        hash.opt_str(import.imported_name.as_deref());
        hash.opt_str(import.local_name.as_deref());
        hash.byte(import.kind as u8);
        hash.range(import.range);
        hash.opt_range(import.name_range);
        hash.opt_range(import.local_range);
    }
    hash.u64(snapshot.exports.len() as u64);
    for export in &snapshot.exports {
        hash.opt_str(export.name.as_deref());
        hash.str(&export.exported_name);
        hash.opt_str(export.specifier.as_deref());
        hash.byte(export.kind as u8);
        hash.range(export.range);
        hash.opt_range(export.name_range);
    }
    match snapshot.semantics.as_deref() {
        Some(semantics) => {
            hash.byte(1);
            hash.semantics(semantics);
        }
        None => hash.byte(0),
    }
    hash.0
}
