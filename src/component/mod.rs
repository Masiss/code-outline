use crate::frontends::js_ts::outline as js;
use crate::outline::{Declaration, Diagnostic, DiagnosticKind, ParseResult, ScopeId, TextRange};

fn find_ascii_case_insensitive(haystack: &[u8], needle: &[u8], start: usize) -> Option<usize> {
    haystack
        .get(start..)?
        .windows(needle.len())
        .position(|window| window.eq_ignore_ascii_case(needle))
        .map(|offset| start + offset)
}

fn script_block_format(attrs: &str) -> bool {
    let bytes = attrs.as_bytes();
    let Some(position) = find_ascii_case_insensitive(bytes, b"lang", 0) else {
        return false;
    };
    let mut index = position + 4;
    while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
        index += 1;
    }
    if bytes.get(index) != Some(&b'=') {
        return false;
    }
    index += 1;
    while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
        index += 1;
    }
    let quote = bytes
        .get(index)
        .copied()
        .filter(|byte| matches!(byte, b'\'' | b'"'));
    if quote.is_some() {
        index += 1;
    }
    let start = index;
    while bytes
        .get(index)
        .is_some_and(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    {
        index += 1;
    }
    matches!(
        attrs[start..index].to_ascii_lowercase().as_str(),
        "ts" | "typescript" | "tsx"
    )
}

struct ScriptBlock<'a> {
    text: &'a str,
    start: usize,
}

fn find_script_blocks(source: &str) -> Vec<ScriptBlock<'_>> {
    let bytes = source.as_bytes();
    let mut blocks = Vec::new();
    let mut cursor = 0;
    while let Some(open) = find_ascii_case_insensitive(bytes, b"<script", cursor) {
        let after_name = open + b"<script".len();
        if bytes
            .get(after_name)
            .is_some_and(|byte| *byte != b'>' && !byte.is_ascii_whitespace())
        {
            cursor = after_name;
            continue;
        }
        let Some(tag_end_relative) = bytes[after_name..].iter().position(|byte| *byte == b'>')
        else {
            break;
        };
        let tag_end = after_name + tag_end_relative;
        let content_start = tag_end + 1;
        let Some(close) = find_ascii_case_insensitive(bytes, b"</script>", content_start) else {
            break;
        };
        let attrs = &source[after_name..tag_end];
        let _ts = script_block_format(attrs);
        blocks.push(ScriptBlock {
            text: &source[content_start..close],
            start: content_start,
        });
        cursor = close + b"</script>".len();
    }
    blocks
}

pub(super) fn parse(source: &str) -> ParseResult {
    let mut result = ParseResult::default();
    for block in find_script_blocks(source) {
        let parsed = js::parse(block.text);
        let local_count = parsed.declarations.len() as u32;
        let base_index = result.declarations.len() as u32;
        let offset = block.start;
        for declaration in parsed.declarations {
            let map_range = |range: TextRange| {
                TextRange::from_usize(
                    range.start() as usize + offset,
                    range.end() as usize + offset,
                )
            };
            let own_scope = declaration
                .own_scope
                .map(|scope| ScopeId(base_index + scope.index()));
            let parent_scope = declaration.parent_scope.map(|scope| {
                if scope.index() < local_count {
                    ScopeId(base_index + scope.index())
                } else {
                    scope
                }
            });
            result.declarations.push(Declaration {
                kind: declaration.kind,
                name: map_range(declaration.name),
                range: map_range(declaration.range),
                signature: map_range(declaration.signature),
                parent_scope,
                own_scope,
                documentation: declaration.documentation.map(map_range),
            });
        }
        for fragment in parsed.documentation_fragments {
            let map_range = |range: TextRange| {
                TextRange::from_usize(
                    range.start() as usize + offset,
                    range.end() as usize + offset,
                )
            };
            result
                .documentation_fragments
                .push(crate::DocumentationFragment {
                    declaration_index: fragment.declaration_index.map(|index| {
                        if index < local_count as usize {
                            base_index as usize + index
                        } else {
                            index
                        }
                    }),
                    range: map_range(fragment.range),
                    kind: fragment.kind,
                });
        }
        for diagnostic in parsed.diagnostics {
            result.diagnostics.push(Diagnostic {
                range: TextRange::from_usize(
                    diagnostic.range.start() as usize + offset,
                    diagnostic.range.end() as usize + offset,
                ),
                kind: DiagnosticKind::UnclosedDelimiter,
            });
        }
    }
    result
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
