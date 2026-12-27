//! Conservative incremental outline updates for strictly local edits.

use crate::engine::source::Edit;
use crate::language::Language;
use crate::outline::{Declaration, ParseResult, ScopeId, TextRange};

fn is_identifier_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$')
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
        // Line insertion cannot be certified from declaration facts alone: the
        // insertion point may lie inside a comment, string or expression, so
        // application-level reuse would publish declarations absent from fresh
        // parsing. Require a fresh parse until the language frontend owns a
        // contextual certificate.
        return None;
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
    if let Some(updated) =
        local_declaration_slice_parse(language, before_source, before, edit, after_source)
    {
        return Some(updated);
    }
    // Fall back to the narrow numeric-literal certificate for edits outside
    // parseable top-level declaration slices. Language-specific keyword and
    // identifier validity stays owned by `parse_outline` on the local slice.
    if numeric_literal_edit_preserved(before_source, before, edit) {
        return Some(before.clone());
    }
    None
}

/// Validate that `after` equals the conservative incremental outline update for
/// `edit` without materializing a full cloned `ParseResult`.
#[must_use]
pub fn incremental_outline_matches(
    language: Language,
    before_source: &str,
    before: &ParseResult,
    edit: &Edit,
    after_source: &str,
    after: &ParseResult,
) -> bool {
    if edit.validate(before_source).is_err() {
        return false;
    }
    let start = edit.start as usize;
    let end = edit.end as usize;
    if after_source.len() != before_source.len() - (end - start) + edit.replacement.len() {
        return false;
    }
    if edit.start == edit.end {
        return false;
    }
    if edit.replacement.is_empty() {
        return delete_declaration_line(language, before_source, before, edit, after_source)
            .is_some_and(|expected| &expected == after);
    }
    if end - start != edit.replacement.len() {
        return false;
    }
    let Some(old_part) = before_source.get(start..end) else {
        return false;
    };
    let new_part = edit.replacement.as_str();
    if old_part.contains('\n') || new_part.contains('\n') {
        return false;
    }
    if let Some((outer_index, block_len, replacement)) =
        local_declaration_slice_replacement(language, before_source, before, edit, after_source)
    {
        if after.documentation_fragments != before.documentation_fragments
            || after.diagnostics != before.diagnostics
            || after.declarations.len() != before.declarations.len()
        {
            return false;
        }
        let suffix = outer_index + block_len;
        return after.declarations[..outer_index] == before.declarations[..outer_index]
            && after.declarations[outer_index..suffix] == replacement[..]
            && after.declarations[suffix..] == before.declarations[suffix..];
    }
    if numeric_literal_edit_preserved(before_source, before, edit) {
        return after == before;
    }
    false
}

fn numeric_literal_edit_preserved(before_source: &str, before: &ParseResult, edit: &Edit) -> bool {
    let start = edit.start as usize;
    let end = edit.end as usize;
    let Some(old_part) = before_source.get(start..end) else {
        return false;
    };
    let new_part = edit.replacement.as_str();
    if !old_part.bytes().all(|byte| byte.is_ascii_digit())
        || !new_part.bytes().all(|byte| byte.is_ascii_digit())
        || old_part.is_empty()
    {
        return false;
    }
    let before_ident = start
        .checked_sub(1)
        .and_then(|index| before_source.as_bytes().get(index))
        .is_some_and(|byte| is_identifier_byte(*byte));
    let after_ident = before_source
        .as_bytes()
        .get(end)
        .is_some_and(|byte| is_identifier_byte(*byte));
    if before_ident || after_ident {
        return false;
    }
    !before.declarations.iter().any(|declaration| {
        edit.start < declaration.signature.end() && edit.end > declaration.signature.start()
    })
}

fn relative_scope_in_block(
    scope: Option<ScopeId>,
    first: usize,
    count: usize,
) -> Option<Option<u32>> {
    match scope {
        None => Some(None),
        Some(id) => {
            let index = id.index() as usize;
            if index >= first && index < first + count {
                Some(Some((index - first) as u32))
            } else {
                None
            }
        }
    }
}

fn slice_scope(scope: Option<ScopeId>, count: usize) -> Option<Option<u32>> {
    match scope {
        None => Some(None),
        Some(id) => ((id.index() as usize) < count).then_some(Some(id.index())),
    }
}

fn local_declaration_slice_parse(
    language: Language,
    before_source: &str,
    before: &ParseResult,
    edit: &Edit,
    after_source: &str,
) -> Option<ParseResult> {
    let (outer_index, block_len, replacement) =
        local_declaration_slice_replacement(language, before_source, before, edit, after_source)?;
    let mut declarations = before.declarations[..outer_index].to_vec();
    declarations.extend(replacement);
    declarations.extend_from_slice(&before.declarations[outer_index + block_len..]);
    Some(ParseResult {
        declarations,
        documentation_fragments: before.documentation_fragments.clone(),
        diagnostics: before.diagnostics.clone(),
    })
}

fn local_declaration_slice_replacement(
    language: Language,
    before_source: &str,
    before: &ParseResult,
    edit: &Edit,
    after_source: &str,
) -> Option<(usize, usize, Vec<Declaration>)> {
    if !before.diagnostics.is_empty() {
        return None;
    }
    let outer_index = before.declarations.iter().position(|declaration| {
        declaration.parent_scope.is_none()
            && declaration.range.start() <= edit.start
            && declaration.range.end() >= edit.end
    })?;
    let outer = before.declarations[outer_index];
    let block: Vec<usize> = before
        .declarations
        .iter()
        .enumerate()
        .filter(|(_, declaration)| {
            declaration.range.start() >= outer.range.start()
                && declaration.range.end() <= outer.range.end()
        })
        .map(|(index, _)| index)
        .collect();
    if block.first() != Some(&outer_index)
        || block
            .iter()
            .enumerate()
            .any(|(offset, index)| *index != outer_index + offset)
    {
        return None;
    }
    let slice_start = outer.range.start() as usize;
    let slice_end = outer.range.end() as usize;
    let old_slice = before_source.get(slice_start..slice_end)?;
    let new_slice = after_source.get(slice_start..slice_end)?;
    let old_part = before_source.get(edit.start as usize..edit.end as usize)?;
    let new_part =
        after_source.get(edit.start as usize..edit.start as usize + edit.replacement.len())?;
    if old_slice.len() != new_slice.len()
        || old_slice == new_slice
        || old_part.is_empty()
        || old_part.contains('\n')
        || !old_part.bytes().all(is_identifier_byte)
        || !new_part.bytes().all(is_identifier_byte)
    {
        return None;
    }
    let parsed = crate::parse_outline(new_slice, language).ok()?;
    if !parsed.diagnostics.is_empty()
        || !parsed.documentation_fragments.is_empty()
        || parsed.declarations.len() != block.len()
    {
        return None;
    }
    let shift = i64::from(outer.range.start());
    let mut replacement = Vec::with_capacity(block.len());
    for (offset, new) in parsed.declarations.iter().enumerate() {
        let old = before.declarations[outer_index + offset];
        if new.documentation.is_some() {
            return None;
        }
        let old_parent = relative_scope_in_block(old.parent_scope, outer_index, block.len())?;
        let old_own = relative_scope_in_block(old.own_scope, outer_index, block.len())?;
        let new_parent = slice_scope(new.parent_scope, block.len())?;
        let new_own = slice_scope(new.own_scope, block.len())?;
        if new.kind != old.kind
            || new_parent != old_parent
            || new_own != old_own
            || shifted_range(new.range, shift)? != old.range
            || shifted_range(new.signature, shift)? != old.signature
            || shifted_range(new.name, shift)? != old.name
        {
            return None;
        }
        let map_scope =
            |scope: Option<ScopeId>| scope.map(|id| ScopeId(outer_index as u32 + id.index()));
        replacement.push(Declaration {
            kind: new.kind,
            name: shifted_range(new.name, shift)?,
            range: shifted_range(new.range, shift)?,
            signature: shifted_range(new.signature, shift)?,
            parent_scope: map_scope(new.parent_scope),
            own_scope: map_scope(new.own_scope),
            documentation: old.documentation,
        });
    }
    Some((outer_index, block.len(), replacement))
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_outline;

    fn verify(language: Language, before_source: &str, after_source: &str, edit: Edit) {
        let before = parse_outline(before_source, language).unwrap();
        let after = parse_outline(after_source, language).unwrap();
        let expected =
            incremental_outline_parse(language, before_source, &before, &edit, after_source);
        let expected_match = expected.as_ref().is_some_and(|result| result == &after);
        assert_eq!(
            incremental_outline_matches(
                language,
                before_source,
                &before,
                &edit,
                after_source,
                &after
            ),
            expected_match
        );
        assert_eq!(
            incremental_outline_matches(
                language,
                before_source,
                &before,
                &edit,
                after_source,
                &before
            ),
            expected.as_ref().is_some_and(|result| result == &before)
        );
    }

    #[test]
    fn matches_agrees_with_incremental_outline_parse_across_edit_shapes() {
        let js = "export function alpha(x) {\n  return x + 1;\n}\nexport function beta() { return 2; }\nconst value = 42;\n";
        let js_before = parse_outline(js, Language::JavaScript).unwrap();
        let js_rename = js.replacen("alpha", "gamma", 1);
        verify(
            Language::JavaScript,
            js,
            &js_rename,
            Edit::new(
                js.find("alpha").unwrap() as u32,
                (js.find("alpha").unwrap() + 5) as u32,
                "gamma",
            ),
        );
        let js_number = js.replacen("42", "99", 1);
        verify(
            Language::JavaScript,
            js,
            &js_number,
            Edit::new(
                js.rfind("42").unwrap() as u32,
                (js.rfind("42").unwrap() + 2) as u32,
                "99",
            ),
        );
        let line_start = js.find("export function beta").unwrap();
        let line_end = line_start + "export function beta() { return 2; }\n".len();
        let js_delete = format!("{}{}", &js[..line_start], &js[line_end..]);
        verify(
            Language::JavaScript,
            js,
            &js_delete,
            Edit::new(line_start as u32, line_end as u32, ""),
        );
        let js_insert = format!("{js}// inserted\n");
        verify(
            Language::JavaScript,
            js,
            &js_insert,
            Edit::new(js.len() as u32, js.len() as u32, "// inserted\n"),
        );
        assert!(!incremental_outline_matches(
            Language::JavaScript,
            js,
            &js_before,
            &Edit::new(js.len() as u32, js.len() as u32, "// inserted\n"),
            &js_insert,
            &parse_outline(&js_insert, Language::JavaScript).unwrap(),
        ));

        let py = "def alpha(x):\n    return x + 1\n\ndef beta():\n    return 2\n";
        let py_rename = py.replacen("alpha", "gamma", 1);
        verify(
            Language::Python,
            py,
            &py_rename,
            Edit::new(
                py.find("alpha").unwrap() as u32,
                (py.find("alpha").unwrap() + 5) as u32,
                "gamma",
            ),
        );
        let py_number = py.replacen("1", "7", 1);
        let pos = py.find("1").unwrap();
        verify(
            Language::Python,
            py,
            &py_number,
            Edit::new(pos as u32, (pos + 1) as u32, "7"),
        );
        // Mismatched shape must not report a match.
        let py_before = parse_outline(py, Language::Python).unwrap();
        let py_fresh = parse_outline("def other():\n    pass\n", Language::Python).unwrap();
        assert!(!incremental_outline_matches(
            Language::Python,
            py,
            &py_before,
            &Edit::new(pos as u32, (pos + 1) as u32, "7"),
            &py_number,
            &py_fresh,
        ));
    }
}
