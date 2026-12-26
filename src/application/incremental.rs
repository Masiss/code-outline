//! Conservative incremental outline updates for strictly local edits.

use crate::engine::source::Edit;
use crate::language::Language;
use crate::outline::{Declaration, ParseResult, ScopeId, TextRange};

fn is_identifier_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$')
}

fn is_identifier(text: &str) -> bool {
    let mut bytes = text.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || matches!(first, b'_' | b'$'))
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$'))
}

fn is_syntax_keyword(text: &str) -> bool {
    matches!(
        text,
        "abstract"
            | "as"
            | "async"
            | "await"
            | "break"
            | "case"
            | "catch"
            | "class"
            | "const"
            | "continue"
            | "debugger"
            | "default"
            | "def"
            | "delete"
            | "do"
            | "elif"
            | "else"
            | "enum"
            | "except"
            | "export"
            | "extends"
            | "finally"
            | "fn"
            | "for"
            | "from"
            | "func"
            | "function"
            | "if"
            | "impl"
            | "import"
            | "in"
            | "instanceof"
            | "interface"
            | "is"
            | "lambda"
            | "let"
            | "match"
            | "mod"
            | "namespace"
            | "new"
            | "not"
            | "null"
            | "of"
            | "or"
            | "package"
            | "pass"
            | "private"
            | "protected"
            | "pub"
            | "public"
            | "raise"
            | "return"
            | "self"
            | "static"
            | "struct"
            | "super"
            | "switch"
            | "this"
            | "throw"
            | "trait"
            | "true"
            | "false"
            | "try"
            | "type"
            | "typeof"
            | "undefined"
            | "use"
            | "var"
            | "void"
            | "while"
            | "with"
            | "yield"
            | "None"
            | "True"
            | "False"
            | "bool"
            | "int"
            | "string"
            | "number"
            | "boolean"
    )
}

fn shifted_range(range: TextRange, delta: i64) -> Option<TextRange> {
    let map = |value: u32| -> Option<u32> {
        let mapped = i64::from(value) + delta;
        if mapped < 0 || mapped > i64::from(u32::MAX - 1) {
            None
        } else {
            Some(mapped as u32)
        }
    };
    let start = map(range.start())? as usize;
    let end = map(range.end())? as usize;
    Some(TextRange::from_usize(start, end))
}

fn map_scope(scope: Option<ScopeId>, map: impl Fn(u32) -> Option<u32>) -> Option<Option<ScopeId>> {
    match scope {
        None => Some(None),
        Some(id) => Some(Some(ScopeId(map(id.index())?))),
    }
}

/// Try to derive the post-edit outline from the cached outline for a local edit.
/// Returns `None` for any shape that is not provably local.
#[must_use]
pub fn incremental_outline_parse(
    language: Language,
    before_source: &str,
    before: &ParseResult,
    edit: &Edit,
    after_source: &str,
) -> Option<ParseResult> {
    edit.validate(before_source).ok()?;
    let start = edit.start as usize;
    let end = edit.end as usize;
    if after_source.len() != before_source.len() - (end - start) + edit.replacement.len() {
        return None;
    }
    if edit.start == edit.end {
        return insert_declaration_line(language, before_source, before, edit, after_source);
    }
    if edit.replacement.is_empty() {
        return delete_declaration_line(language, before_source, before, edit, after_source);
    }
    if end - start != edit.replacement.len() {
        return None;
    }
    let old_part = before_source.get(start..end)?;
    let new_part = edit.replacement.as_str();
    if old_part.contains('\n') || new_part.contains('\n') {
        return None;
    }
    // Same-length replacement inside one identifier token. Unless the token
    // is a syntax keyword, the outline's spans/kinds are unchanged.
    let mut token_start = start;
    while token_start > 0 && is_identifier_byte(before_source.as_bytes()[token_start - 1]) {
        token_start -= 1;
    }
    let mut token_end = end;
    while token_end < before_source.len() && is_identifier_byte(before_source.as_bytes()[token_end])
    {
        token_end += 1;
    }
    if start >= token_start && end <= token_end {
        let old_token = before_source.get(token_start..token_end)?;
        let new_token = after_source.get(token_start..token_end)?;
        if old_token.len() == new_token.len()
            && is_identifier(old_token)
            && is_identifier(new_token)
            && old_token != new_token
            && !is_syntax_keyword(old_token)
            && !is_syntax_keyword(new_token)
        {
            return Some(before.clone());
        }
    }
    let old_digits = old_part.bytes().all(|byte| byte.is_ascii_digit());
    let new_digits = new_part.bytes().all(|byte| byte.is_ascii_digit());
    if old_digits && new_digits && !old_part.is_empty() {
        let before_ident = start
            .checked_sub(1)
            .and_then(|index| before_source.as_bytes().get(index))
            .is_some_and(|byte| is_identifier_byte(*byte));
        let after_ident = before_source
            .as_bytes()
            .get(end)
            .is_some_and(|byte| is_identifier_byte(*byte));
        if !before_ident && !after_ident {
            for declaration in &before.declarations {
                let signature = declaration.signature;
                if edit.start < signature.end() && edit.end > signature.start() {
                    return None;
                }
            }
            return Some(before.clone());
        }
    }
    None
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

fn insert_declaration_line(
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
    for declaration in &before.declarations {
        if declaration.range.start() < edit.start && edit.start < declaration.range.end() {
            return None;
        }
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

fn delete_declaration_line(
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
