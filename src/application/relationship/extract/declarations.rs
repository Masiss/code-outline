//! Bounded declaration projection from outline syntax into relationship facts.

use super::super::lexical::{
    TokenSlice, parameter_bounds_in_signature, parameter_shape, parameter_shape_from_tokens,
};
use super::super::types::{
    RelationshipDeclaration, RelationshipError, RelationshipEvidence, RelationshipLimits,
};
use super::helpers::{
    declaration_exported, declaration_member, declaration_visibility, line_start,
    python_class_line_start, signature_digest,
};
use crate::application::types::{AppSymbolKind, ByteRange};
use crate::engine::cancel::CancelToken;
use crate::language::Language;
use crate::outline::ParseResult;

#[allow(clippy::too_many_arguments)]
pub(super) fn build_declarations(
    source: &str,
    language: Language,
    parsed: &ParseResult,
    limits: RelationshipLimits,
    remote_only: bool,
    names_only: bool,
    compact_active: bool,
    tokens: Option<TokenSlice<'_>>,
    cancel: Option<&CancelToken>,
) -> Result<(Vec<RelationshipDeclaration>, bool), RelationshipError> {
    let mut declarations_truncated = parsed.declarations.len() > limits.max_declarations_per_file;
    let mut original_to_public = vec![None; parsed.declarations.len()];
    let mut declarations = Vec::new();
    let take = parsed
        .declarations
        .len()
        .min(limits.max_declarations_per_file);
    for (original, declaration) in parsed.declarations.iter().take(take).enumerate() {
        if original & 511 == 0 && cancel.is_some_and(CancelToken::is_cancelled) {
            return Err(RelationshipError::Cancelled);
        }
        let Some(name_text) = declaration.name.text(source) else {
            declarations_truncated = true;
            continue;
        };
        if name_text.len() > limits.max_name_bytes {
            declarations_truncated = true;
            continue;
        }
        let public = u32::try_from(declarations.len()).unwrap_or(u32::MAX);
        original_to_public[original] = Some(public);
        let name_range = ByteRange {
            start: declaration.name.start(),
            end: declaration.name.end(),
        };
        let range = ByteRange {
            start: declaration.range.start(),
            end: declaration.range.end(),
        };
        let signature_range = ByteRange {
            start: declaration.signature.start(),
            end: declaration.signature.end(),
        };
        let member = declaration_member(source, language, declaration, parsed, name_range.start);
        let top_level = declaration.parent_scope.is_none() && !member;
        let exported = declaration_exported(
            source,
            language,
            name_text,
            range.start,
            name_range.start,
            top_level,
        );
        let visibility = declaration_visibility(
            source,
            language,
            name_text,
            top_level,
            exported,
            name_range.start,
        );
        let kind = AppSymbolKind::from(declaration.kind);
        let method_like = declaration.parent_scope.is_some_and(|parent| {
            parsed
                .declarations
                .get(parent.index() as usize)
                .is_some_and(|parent| {
                    matches!(
                        AppSymbolKind::from(parent.kind),
                        AppSymbolKind::Class | AppSymbolKind::Interface | AppSymbolKind::Enum
                    )
                })
        });
        let signature =
            if compact_active || remote_only || names_only || kind != AppSymbolKind::Function {
                None
            } else if let Some(tokens) = tokens {
                parameter_bounds_in_signature(
                    source,
                    tokens,
                    declaration.signature.start(),
                    declaration.signature.end(),
                    declaration.name.end(),
                )
                .and_then(|(open, close)| {
                    parameter_shape_from_tokens(source, language, tokens, open, close, method_like)
                })
            } else {
                parameter_shape(
                    source,
                    language,
                    kind,
                    name_range,
                    signature_range,
                    method_like,
                )
            };
        let (signature_fingerprint, signature_len) = if compact_active || remote_only || names_only
        {
            (0, 0)
        } else {
            signature_digest(source, signature_range, name_range)
        };
        declarations.push(RelationshipDeclaration {
            name: if compact_active {
                String::new()
            } else {
                name_text.to_owned()
            },
            kind,
            name_range,
            range,
            signature_range,
            signature_fingerprint,
            signature_len,
            parent: None,
            member,
            exported,
            visibility,
            signature,
            evidence: RelationshipEvidence::SyntaxFact,
        });
    }
    // Parent/contains edges are remapped to public declaration indices.
    if !remote_only {
        for (original, declaration) in parsed.declarations.iter().take(take).enumerate() {
            let Some(Some(public)) = original_to_public.get(original).copied() else {
                continue;
            };
            let Some(parent) = declaration.parent_scope else {
                continue;
            };
            let Some(Some(parent_public)) =
                original_to_public.get(parent.index() as usize).copied()
            else {
                continue;
            };
            if let Some(entry) = declarations.get_mut(public as usize) {
                entry.parent = Some(parent_public);
            }
        }
        if language == Language::Python {
            for (original, declaration) in parsed.declarations.iter().take(take).enumerate() {
                let Some(Some(public)) = original_to_public.get(original).copied() else {
                    continue;
                };
                let Some(entry) = declarations.get_mut(public as usize) else {
                    continue;
                };
                if entry.parent.is_some() || !entry.member {
                    continue;
                }
                let Some(class_line) = python_class_line_start(source, declaration.name.start())
                else {
                    continue;
                };
                if let Some(class_original) = parsed.declarations.iter().position(|candidate| {
                    matches!(
                        AppSymbolKind::from(candidate.kind),
                        AppSymbolKind::Class | AppSymbolKind::Interface | AppSymbolKind::Enum
                    ) && line_start(source, candidate.name.start()) == class_line
                }) && let Some(Some(class_public)) =
                    original_to_public.get(class_original).copied()
                {
                    entry.parent = Some(class_public);
                }
            }
        }
    }
    Ok((declarations, declarations_truncated))
}

/// Validate cached declaration facts against a fresh outline parse, including
/// name-dependent export/visibility rules owned by language helpers.
pub(in crate::application::relationship) fn declarations_match_parsed(
    snapshot: &crate::application::relationship::RelationshipSnapshot,
    source: &str,
    language: Language,
    parsed: &ParseResult,
) -> bool {
    if snapshot.coverage.declarations_truncated
        || snapshot.declarations.len() != parsed.declarations.len()
    {
        return false;
    }
    for (declaration, parsed_declaration) in snapshot.declarations.iter().zip(&parsed.declarations)
    {
        let Some(name) = parsed_declaration.name.text(source) else {
            return false;
        };
        let name_range = ByteRange {
            start: parsed_declaration.name.start(),
            end: parsed_declaration.name.end(),
        };
        let range = ByteRange {
            start: parsed_declaration.range.start(),
            end: parsed_declaration.range.end(),
        };
        let signature_range = ByteRange {
            start: parsed_declaration.signature.start(),
            end: parsed_declaration.signature.end(),
        };
        let member = declaration_member(
            source,
            language,
            parsed_declaration,
            parsed,
            name_range.start,
        );
        let top_level = parsed_declaration.parent_scope.is_none() && !member;
        let exported = declaration_exported(
            source,
            language,
            name,
            range.start,
            name_range.start,
            top_level,
        );
        let visibility = declaration_visibility(
            source,
            language,
            name,
            top_level,
            exported,
            name_range.start,
        );
        if declaration.name != name
            || declaration.kind != AppSymbolKind::from(parsed_declaration.kind)
            || declaration.name_range != name_range
            || declaration.range != range
            || declaration.signature_range != signature_range
            || declaration.member != member
            || declaration.exported != exported
            || declaration.visibility != visibility
        {
            return false;
        }
    }
    true
}

/// Validate cached declaration facts after a same-length, single-line token edit.
/// Declarations whose name line is untouched by the edit keep their prior
/// export/visibility facts (which depend only on that line/name), while all
/// structural fields and line-affected facts are still checked.
pub(in crate::application::relationship) fn declarations_match_parsed_after_token_edit(
    snapshot: &crate::application::relationship::RelationshipSnapshot,
    source: &str,
    language: Language,
    parsed: &ParseResult,
    edit_start: u32,
    edit_end: u32,
) -> bool {
    if snapshot.coverage.declarations_truncated
        || snapshot.declarations.len() != parsed.declarations.len()
    {
        return false;
    }
    let line_start = source[..edit_start as usize]
        .rfind(['\n', '\r'])
        .map_or(0, |index| index + 1) as u32;
    let line_end = source[edit_end as usize..]
        .find(['\n', '\r'])
        .map_or(source.len() as u32, |offset| edit_end + offset as u32);
    for (declaration, parsed_declaration) in snapshot.declarations.iter().zip(&parsed.declarations)
    {
        let Some(name) = parsed_declaration.name.text(source) else {
            return false;
        };
        let name_range = ByteRange {
            start: parsed_declaration.name.start(),
            end: parsed_declaration.name.end(),
        };
        let range = ByteRange {
            start: parsed_declaration.range.start(),
            end: parsed_declaration.range.end(),
        };
        let signature_range = ByteRange {
            start: parsed_declaration.signature.start(),
            end: parsed_declaration.signature.end(),
        };
        let parent = parsed_declaration.parent_scope.map(|scope| scope.index());
        let member = declaration_member(
            source,
            language,
            parsed_declaration,
            parsed,
            name_range.start,
        );
        if declaration.name != name
            || declaration.kind != AppSymbolKind::from(parsed_declaration.kind)
            || declaration.name_range != name_range
            || declaration.range != range
            || declaration.signature_range != signature_range
            || declaration.parent != parent
            || declaration.member != member
        {
            return false;
        }
        if name_range.start < line_start || name_range.start > line_end {
            continue;
        }
        let top_level = parent.is_none() && !member;
        let exported = declaration_exported(
            source,
            language,
            name,
            range.start,
            name_range.start,
            top_level,
        );
        let visibility = declaration_visibility(
            source,
            language,
            name,
            top_level,
            exported,
            name_range.start,
        );
        if declaration.exported != exported || declaration.visibility != visibility {
            return false;
        }
    }
    true
}
