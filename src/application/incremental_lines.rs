//! Certified declaration-line insertion/deletion outline updates.

use super::incremental::{map_scope, shifted_range};
use crate::engine::registry::frontend_for_language;
use crate::engine::source::Edit;
use crate::language::Language;
use crate::outline::{Declaration, ParseResult, ScopeId, TextRange};

/// Certify that replacing/inserting a line does not alter the core lossless
/// token stream before or after the edited line, and that the line itself is
/// lexically self-contained. This is shared by outline line patching and
/// refuses languages without a certifying frontend.
fn line_lexically_neutral(
    language: Language,
    before_source: &str,
    edit: &Edit,
    after_source: &str,
) -> bool {
    let Some(frontend) = frontend_for_language(language) else {
        return false;
    };
    let before_doc = frontend.tokenize_document(before_source);
    let after_doc = frontend.tokenize_document(after_source);
    if !before_doc.lexed.diagnostics.is_empty() || !after_doc.lexed.diagnostics.is_empty() {
        return false;
    }
    let old = &before_doc.lexed.tokens;
    let new = &after_doc.lexed.tokens;
    let start = edit.start as usize;
    let end = edit.end as usize;
    let inserted_end = start + edit.replacement.len();
    if !before_source.is_char_boundary(start)
        || !before_source.is_char_boundary(end)
        || !after_source.is_char_boundary(start)
        || !after_source.is_char_boundary(inserted_end)
    {
        return false;
    }
    let spans = |tokens: &[crate::engine::lex::LosslessToken], boundary: usize| {
        tokens.iter().any(|token| {
            (token.span.start as usize) < boundary && (token.span.end as usize) > boundary
        })
    };
    if spans(old, start) || spans(old, end) || spans(new, start) || spans(new, inserted_end) {
        return false;
    }
    let prefix_old: Vec<_> = old
        .iter()
        .filter(|token| (token.span.end as usize) <= start)
        .collect();
    let prefix_new: Vec<_> = new
        .iter()
        .filter(|token| (token.span.end as usize) <= start)
        .collect();
    if prefix_old.len() != prefix_new.len()
        || prefix_old.iter().zip(&prefix_new).any(|(a, b)| {
            a.kind != b.kind
                || a.flags != b.flags
                || a.span != b.span
                || a.text(before_source) != b.text(after_source)
        })
    {
        return false;
    }
    let delta = i64::from(edit.replacement.len() as u32) - i64::from(edit.end - edit.start);
    let suffix_old: Vec<_> = old
        .iter()
        .filter(|token| (token.span.start as usize) >= end)
        .collect();
    let suffix_new: Vec<_> = new
        .iter()
        .filter(|token| (token.span.start as usize) >= inserted_end)
        .collect();
    if suffix_old.len() != suffix_new.len() {
        return false;
    }
    for (a, b) in suffix_old.iter().zip(&suffix_new) {
        let shifted_start = i64::from(a.span.start) + delta;
        let shifted_end = i64::from(a.span.end) + delta;
        if a.kind != b.kind
            || a.flags != b.flags
            || i64::from(b.span.start) != shifted_start
            || i64::from(b.span.end) != shifted_end
            || a.text(before_source) != b.text(after_source)
        {
            return false;
        }
    }
    let line_source = if edit.start == edit.end {
        edit.replacement.as_str()
    } else {
        before_source.get(start..end).unwrap_or("")
    };
    let line_doc = frontend.tokenize_document(line_source);
    if !line_doc.lexed.diagnostics.is_empty() || line_doc.lexed.tokens.is_empty() {
        return false;
    }
    let edited_tokens: Vec<_> = if edit.start == edit.end {
        new.iter()
            .filter(|token| {
                (token.span.start as usize) >= start && (token.span.end as usize) <= inserted_end
            })
            .collect()
    } else {
        old.iter()
            .filter(|token| {
                (token.span.start as usize) >= start && (token.span.end as usize) <= end
            })
            .collect()
    };
    if line_doc.lexed.tokens.len() != edited_tokens.len() {
        return false;
    }
    let edited_source = if edit.start == edit.end {
        after_source
    } else {
        before_source
    };
    line_doc
        .lexed
        .tokens
        .iter()
        .zip(&edited_tokens)
        .all(|(line_token, token)| {
            line_token.kind == token.kind
                && line_token.flags == token.flags
                && line_token.text(line_source) == token.text(edited_source)
        })
}

pub(super) fn insert_declaration_line(
    language: Language,
    before_source: &str,
    before: &ParseResult,
    edit: &Edit,
    after_source: &str,
) -> Option<ParseResult> {
    if !before.diagnostics.is_empty() {
        return None;
    }
    let pos = edit.start as usize;
    if pos > 0 && before_source.as_bytes().get(pos - 1) != Some(&b'\n') {
        return None;
    }
    let replacement = edit.replacement.as_str();
    if !replacement.ends_with('\n') || replacement[..replacement.len() - 1].contains('\n') {
        return None;
    }
    if !line_lexically_neutral(language, before_source, edit, after_source) {
        return None;
    }
    let mut boundary_declaration = false;
    for declaration in &before.declarations {
        if declaration.range.start() < edit.start && edit.start < declaration.range.end() {
            return None;
        }
        if declaration.range.start() == edit.start {
            if declaration.parent_scope.is_some() {
                return None;
            }
            boundary_declaration = true;
        }
    }
    if !boundary_declaration && edit.start != 0 {
        return None;
    }
    for documentation in &before.documentation_fragments {
        if documentation.range.start() < edit.start && edit.start < documentation.range.end() {
            return None;
        }
    }
    let insert_index = before
        .declarations
        .iter()
        .take_while(|declaration| declaration.range.start() < edit.start)
        .count();
    if before.declarations[insert_index..]
        .iter()
        .any(|declaration| declaration.range.start() < edit.start)
    {
        return None;
    }
    if before.documentation_fragments.iter().any(|fragment| {
        fragment.range.end() > edit.start || fragment.declaration_index == Some(insert_index)
    }) {
        return None;
    }
    let inserted = standalone_declarations(language, replacement, edit.start, insert_index as u32)?;
    let line_end = edit.start + u32::try_from(replacement.len()).ok()?;
    if inserted
        .iter()
        .any(|declaration| declaration.range.end() > line_end)
    {
        return None;
    }
    let inserted_len = inserted.len() as u32;
    let delta = replacement.len() as i64;
    let new_len = before.declarations.len() as u32 + inserted_len;
    let shift_scope = |scope: Option<ScopeId>| {
        map_scope(scope, |index| {
            if index >= insert_index as u32 {
                index.checked_add(inserted_len)
            } else {
                Some(index)
            }
        })
    };
    let mut output = Vec::with_capacity(new_len as usize);
    for declaration in &before.declarations {
        let range_delta = if declaration.range.start() >= edit.start {
            delta
        } else {
            0
        };
        let mapped = Declaration {
            kind: declaration.kind,
            name: shifted_range(declaration.name, range_delta)?,
            range: shifted_range(declaration.range, range_delta)?,
            signature: shifted_range(declaration.signature, range_delta)?,
            parent_scope: shift_scope(declaration.parent_scope)?,
            own_scope: shift_scope(declaration.own_scope)?,
            documentation: match declaration.documentation {
                Some(range) => Some(shifted_range(range, range_delta)?),
                None => None,
            },
        };
        output.push(mapped);
    }
    for (offset, declaration) in inserted.into_iter().enumerate() {
        output.insert(insert_index + offset, declaration);
    }
    let mut documentation = before.documentation_fragments.clone();
    for fragment in &mut documentation {
        if fragment.range.start() >= edit.start {
            fragment.range = shifted_range(fragment.range, delta)?;
        }
        if let Some(index) = &mut fragment.declaration_index
            && *index >= insert_index
        {
            *index += inserted_len as usize;
        }
    }
    let _ = after_source;
    let _ = new_len;
    Some(ParseResult {
        declarations: output,
        documentation_fragments: documentation,
        diagnostics: Vec::new(),
    })
}

fn standalone_declarations(
    language: Language,
    line: &str,
    offset: u32,
    base_index: u32,
) -> Option<Vec<Declaration>> {
    let parsed = crate::parse_outline(line, language).ok()?;
    if !parsed.diagnostics.is_empty()
        || !parsed.documentation_fragments.is_empty()
        || parsed.declarations.is_empty()
    {
        return None;
    }
    let mut declarations = Vec::with_capacity(parsed.declarations.len());
    for declaration in parsed.declarations {
        let offset_range = |range: TextRange| shifted_range(range, i64::from(offset));
        let scope =
            |scope: Option<ScopeId>| map_scope(scope, |index| base_index.checked_add(index));
        declarations.push(Declaration {
            kind: declaration.kind,
            name: offset_range(declaration.name)?,
            range: offset_range(declaration.range)?,
            signature: offset_range(declaration.signature)?,
            parent_scope: scope(declaration.parent_scope)?,
            own_scope: scope(declaration.own_scope)?,
            documentation: None,
        });
    }
    declarations.sort_by_key(|declaration| declaration.range.start());
    Some(declarations)
}

pub(super) fn delete_declaration_line(
    language: Language,
    before_source: &str,
    before: &ParseResult,
    edit: &Edit,
    after_source: &str,
) -> Option<ParseResult> {
    if !before.diagnostics.is_empty() {
        return None;
    }
    let start = edit.start as usize;
    let end = edit.end as usize;
    if start > 0 && before_source.as_bytes().get(start - 1) != Some(&b'\n') {
        return None;
    }
    let removed = before_source.get(start..end)?;
    if !removed.ends_with('\n') || removed[..removed.len() - 1].contains('\n') {
        return None;
    }
    if !line_lexically_neutral(language, before_source, edit, after_source) {
        return None;
    }
    if before.documentation_fragments.iter().any(|fragment| {
        fragment.range.end() > edit.start && fragment.range.start() < edit.end
            || fragment.range.end() == edit.start
    }) {
        return None;
    }
    for declaration in &before.declarations {
        let inside = declaration.range.start() >= edit.start && declaration.range.end() <= edit.end;
        let overlaps = declaration.range.start() < edit.end && declaration.range.end() > edit.start;
        if overlaps && !inside {
            return None;
        }
    }
    let mut first = None;
    let mut removed_count = 0usize;
    for (index, declaration) in before.declarations.iter().enumerate() {
        if declaration.range.start() >= edit.start && declaration.range.end() <= edit.end {
            if first.is_none() {
                first = Some(index);
            }
            if index != first.unwrap() + removed_count {
                return None;
            }
            removed_count += 1;
        }
    }
    let first = first?;
    let standalone = standalone_declarations(language, removed, edit.start, 0)?;
    if standalone.len() != removed_count {
        return None;
    }
    for (new, old) in standalone
        .iter()
        .zip(&before.declarations[first..first + removed_count])
    {
        if new.range != old.range || new.kind != old.kind {
            return None;
        }
    }
    for (index, declaration) in before.declarations.iter().enumerate() {
        if index >= first && index < first + removed_count {
            continue;
        }
        for scope in [declaration.parent_scope, declaration.own_scope]
            .into_iter()
            .flatten()
        {
            if scope.index() >= first as u32 && scope.index() < (first + removed_count) as u32 {
                return None;
            }
        }
    }
    let delta = -((end - start) as i64);
    let shift_scope = |scope: Option<ScopeId>| {
        map_scope(scope, |index| {
            if index >= (first + removed_count) as u32 {
                index.checked_sub(removed_count as u32)
            } else {
                Some(index)
            }
        })
    };
    let new_len = before.declarations.len() - removed_count;
    let mut output = Vec::with_capacity(new_len);
    for (index, declaration) in before.declarations.iter().enumerate() {
        if index >= first && index < first + removed_count {
            continue;
        }
        let range_delta = if declaration.range.start() >= edit.end {
            delta
        } else {
            0
        };
        output.push(Declaration {
            kind: declaration.kind,
            name: shifted_range(declaration.name, range_delta)?,
            range: shifted_range(declaration.range, range_delta)?,
            signature: shifted_range(declaration.signature, range_delta)?,
            parent_scope: shift_scope(declaration.parent_scope)?,
            own_scope: shift_scope(declaration.own_scope)?,
            documentation: match declaration.documentation {
                Some(range) => Some(shifted_range(range, range_delta)?),
                None => None,
            },
        });
    }
    let mut documentation = before.documentation_fragments.clone();
    for fragment in &mut documentation {
        if fragment.range.start() >= edit.end {
            fragment.range = shifted_range(fragment.range, delta)?;
        }
        if let Some(index) = &mut fragment.declaration_index {
            if *index >= first + removed_count {
                *index -= removed_count;
            } else if *index >= first {
                return None;
            }
        }
    }
    let _ = after_source;
    Some(ParseResult {
        declarations: output,
        documentation_fragments: documentation,
        diagnostics: Vec::new(),
    })
}
