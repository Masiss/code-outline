use crate::application::relationship::types::{RelationshipDeclaration, UnreachableFact};
use crate::application::types::ByteRange;

use super::{Flow, MAX_UNREACHABLE_FACTS, combine};

#[derive(Clone)]
struct PyLine {
    start: u32,
    end: u32,
    indent: usize,
    text: String,
}

fn py_lines(source: &str, range: ByteRange) -> Vec<PyLine> {
    let start = range.start as usize;
    let end = (range.end as usize).min(source.len());
    let mut lines = Vec::new();
    let mut offset = start;
    let mut current: Option<PyLine> = None;
    let mut bracket_depth = 0usize;
    let mut triple: Option<u8> = None;
    let mut quote: Option<u8> = None;
    let mut escaped = false;
    let mut continued_backslash = false;
    while offset < end {
        let line_end = source[offset..end]
            .find('\n')
            .map_or(end, |relative| offset + relative);
        let raw = &source[offset..line_end];
        let trimmed_end = raw.trim_end_matches(['\r', ' ', '\t']);
        let is_blank = raw.trim().is_empty();
        let continuation =
            current.is_some() && (bracket_depth > 0 || triple.is_some() || continued_backslash);
        if !(is_blank && continuation) {
            if continuation {
                if let Some(line) = current.as_mut() {
                    line.text.push(' ');
                    line.text.push_str(raw.trim());
                    line.end = line_end as u32;
                }
            } else if let Some(line) = current.take()
                && !line.text.is_empty()
                && !line.text.trim_start().starts_with('#')
            {
                lines.push(line);
            }
            if !continuation && !is_blank && !raw.trim().starts_with('#') {
                let indent = raw
                    .bytes()
                    .take_while(|byte| *byte == b' ' || *byte == b'\t')
                    .map(|byte| if byte == b'\t' { 4 } else { 1 })
                    .sum();
                current = Some(PyLine {
                    start: offset as u32,
                    end: line_end as u32,
                    indent,
                    text: raw.trim().trim_end_matches('\r').to_owned(),
                });
            }
        }
        // Update lexical continuation state across this physical line.
        continued_backslash = false;
        let mut comment = false;
        let mut index = 0usize;
        let raw_bytes = raw.as_bytes();
        while index < raw_bytes.len() {
            let byte = raw_bytes[index];
            if comment {
                break;
            }
            if let Some(delimiter) = triple {
                if byte == delimiter && raw_bytes[index..].starts_with(&[delimiter; 3]) {
                    triple = None;
                    index += 3;
                    continue;
                }
                index += 1;
                continue;
            }
            if let Some(delimiter) = quote {
                if escaped {
                    escaped = false;
                    index += 1;
                    continue;
                }
                if byte == b'\\' {
                    escaped = true;
                    index += 1;
                    continue;
                }
                if byte == delimiter {
                    quote = None;
                }
                index += 1;
                continue;
            }
            match byte {
                b'#' => comment = true,
                b'\'' | b'"' => {
                    if raw_bytes[index..].starts_with(&[byte; 3]) {
                        triple = Some(byte);
                        index += 3;
                        continue;
                    }
                    quote = Some(byte);
                }
                b'(' | b'[' | b'{' => bracket_depth += 1,
                b')' | b']' | b'}' => bracket_depth = bracket_depth.saturating_sub(1),
                _ => {}
            }
            index += 1;
        }
        if quote.is_some() && triple.is_none() {
            quote = None;
        }
        if trimmed_end.ends_with('\\') && triple.is_none() && quote.is_none() {
            continued_backslash = true;
        }
        if triple.is_none()
            && quote.is_none()
            && bracket_depth == 0
            && !continued_backslash
            && let Some(line) = current.take()
            && !line.text.is_empty()
            && !line.text.trim_start().starts_with('#')
        {
            lines.push(line);
        }
        if line_end == end {
            break;
        }
        offset = line_end + 1;
    }
    if let Some(line) = current.take()
        && !line.text.is_empty()
        && !line.text.trim_start().starts_with('#')
    {
        lines.push(line);
    }
    lines
}

pub(super) fn python_function_flow(
    source: &str,
    declaration_id: Option<u32>,
    declaration: &RelationshipDeclaration,
    unreachable: &mut Vec<UnreachableFact>,
    truncated: &mut bool,
) -> Option<bool> {
    let lines = py_lines(source, declaration.range);
    let header_index = lines
        .iter()
        .position(|line| line.text.trim_start().starts_with("def "))?;
    let header = lines[header_index].clone();
    let colon = header.text.rfind(':')?;
    let inline = header.text[colon + 1..].trim();
    if !inline.is_empty() {
        return Some(inline_flow(inline) == Flow::FallsThrough);
    }
    if header_index + 1 >= lines.len() {
        return Some(true);
    }
    let body_indent = lines[header_index + 1].indent;
    if body_indent <= header.indent {
        return None;
    }
    let mut parser = PyParser {
        lines,
        declaration: declaration_id,
        unreachable,
        truncated,
    };
    let (flow, _) = parser.parse_block(header_index + 1, body_indent);
    Some(flow == Flow::FallsThrough)
}

fn inline_flow(text: &str) -> Flow {
    match text.split_whitespace().next().unwrap_or("") {
        "return" | "raise" | "break" | "continue" | "exit" => Flow::Terminates,
        _ => Flow::FallsThrough,
    }
}

struct PyParser<'a> {
    lines: Vec<PyLine>,
    declaration: Option<u32>,
    unreachable: &'a mut Vec<UnreachableFact>,
    truncated: &'a mut bool,
}

impl<'a> PyParser<'a> {
    fn record_unreachable(&mut self, line: &PyLine) {
        if self.unreachable.len() >= MAX_UNREACHABLE_FACTS {
            *self.truncated = true;
            return;
        }
        self.unreachable.push(UnreachableFact {
            declaration: self.declaration,
            name: line
                .text
                .split_whitespace()
                .next()
                .unwrap_or("")
                .chars()
                .take(64)
                .collect(),
            range: ByteRange {
                start: line.start,
                end: line.end,
            },
        });
    }

    fn parse_block(&mut self, mut index: usize, indent: usize) -> (Flow, usize) {
        let mut last = Flow::FallsThrough;
        let mut any = false;
        while index < self.lines.len() {
            if self.lines[index].indent < indent {
                break;
            }
            if self.lines[index].indent > indent {
                index += 1;
                continue;
            }
            let (flow, next) = self.parse_statement(index, indent);
            any = true;
            last = flow;
            index = next.max(index + 1);
            if flow == Flow::Terminates {
                let mut next = index;
                while next < self.lines.len() && self.lines[next].indent > indent {
                    next += 1;
                }
                if let Some(line) = self.lines.get(next).cloned()
                    && line.indent == indent
                {
                    self.record_unreachable(&line);
                }
                return (Flow::Terminates, index);
            }
        }
        if any {
            (last, index)
        } else {
            (Flow::FallsThrough, index)
        }
    }

    fn child_indent(&self, index: usize, parent_indent: usize) -> Option<usize> {
        self.lines
            .get(index)
            .filter(|line| line.indent > parent_indent)
            .map(|line| line.indent)
    }

    fn inline_after_colon(text: &str) -> Option<&str> {
        let colon = text.find(':')?;
        let rest = text[colon + 1..].trim();
        if rest.is_empty() || rest.starts_with('#') {
            None
        } else {
            Some(rest)
        }
    }

    fn parse_statement(&mut self, index: usize, indent: usize) -> (Flow, usize) {
        let text = self.lines[index].text.trim().to_owned();
        let keyword = text.split_whitespace().next().unwrap_or("");
        match keyword {
            "return" | "raise" | "break" | "continue" => (Flow::Terminates, index + 1),
            "if" => self.parse_if_chain(index, indent),
            "try" => self.parse_try(index, indent),
            "with" => {
                if let Some(inline) = Self::inline_after_colon(&text) {
                    return (inline_flow(inline), index + 1);
                }
                if let Some(child) = self.child_indent(index + 1, indent) {
                    return self.parse_block(index + 1, child);
                }
                (Flow::FallsThrough, index + 1)
            }
            "async" if text.starts_with("async with ") => {
                if let Some(inline) = Self::inline_after_colon(&text) {
                    return (inline_flow(inline), index + 1);
                }
                if let Some(child) = self.child_indent(index + 1, indent) {
                    return self.parse_block(index + 1, child);
                }
                (Flow::FallsThrough, index + 1)
            }
            "for" => {
                if let Some(child) = self.child_indent(index + 1, indent) {
                    let (_, next) = self.parse_block(index + 1, child);
                    (Flow::FallsThrough, next)
                } else {
                    (Flow::FallsThrough, index + 1)
                }
            }
            "while" => {
                if let Some(child) = self.child_indent(index + 1, indent) {
                    let (_, next) = self.parse_block(index + 1, child);
                    let condition = text
                        .trim_start_matches("while")
                        .trim()
                        .trim_end_matches(':')
                        .trim();
                    let flow = if condition == "True" {
                        Flow::Unknown
                    } else {
                        Flow::FallsThrough
                    };
                    (flow, next)
                } else {
                    (Flow::FallsThrough, index + 1)
                }
            }
            "match" => {
                if let Some(child) = self.child_indent(index + 1, indent) {
                    let (_, next) = self.parse_block(index + 1, child);
                    (Flow::Unknown, next)
                } else {
                    (Flow::Unknown, index + 1)
                }
            }
            "def" | "class" | "async" => {
                if let Some(child) = self.child_indent(index + 1, indent) {
                    let (_, next) = self.parse_block(index + 1, child);
                    (Flow::FallsThrough, next)
                } else {
                    (Flow::FallsThrough, index + 1)
                }
            }
            _ => {
                if text.ends_with(':')
                    && let Some(child) = self.child_indent(index + 1, indent)
                {
                    let (_, next) = self.parse_block(index + 1, child);
                    return (Flow::FallsThrough, next);
                }
                (Flow::FallsThrough, index + 1)
            }
        }
    }

    fn parse_if_chain(&mut self, index: usize, indent: usize) -> (Flow, usize) {
        let mut cursor = index;
        let mut flows = Vec::new();
        let mut has_else = false;
        while cursor < self.lines.len() && self.lines[cursor].indent == indent {
            let text = self.lines[cursor].text.trim().to_owned();
            let is_branch = text.starts_with("if ")
                || text.starts_with("elif ")
                || text == "else:"
                || text.starts_with("else:");
            if !is_branch {
                break;
            }
            if text.starts_with("else") {
                has_else = true;
            }
            cursor += 1;
            if let Some(inline) = Self::inline_after_colon(&text) {
                flows.push(inline_flow(inline));
                continue;
            }
            if cursor < self.lines.len() && self.lines[cursor].indent > indent {
                let child = self.lines[cursor].indent;
                let (flow, next) = self.parse_block(cursor, child);
                flows.push(flow);
                cursor = next;
            } else {
                flows.push(Flow::FallsThrough);
            }
        }
        let result = if has_else {
            flows
                .iter()
                .fold(Flow::Terminates, |acc, flow| combine(&acc, flow))
        } else {
            let mut result = Flow::FallsThrough;
            for flow in &flows {
                if *flow == Flow::Unknown {
                    result = Flow::Unknown;
                }
            }
            result
        };
        (result, cursor)
    }

    fn parse_try(&mut self, index: usize, indent: usize) -> (Flow, usize) {
        let mut cursor = index + 1;
        let mut finally_terminates = false;
        while cursor < self.lines.len() {
            if self.lines[cursor].indent != indent {
                if self.lines[cursor].indent > indent {
                    cursor += 1;
                    continue;
                }
                break;
            }
            let text = self.lines[cursor].text.trim().to_owned();
            if text.starts_with("except") || text.starts_with("else") || text.starts_with("finally")
            {
                let is_finally = text.starts_with("finally");
                cursor += 1;
                if cursor < self.lines.len() && self.lines[cursor].indent > indent {
                    let child = self.lines[cursor].indent;
                    let (flow, next) = self.parse_block(cursor, child);
                    if is_finally && flow == Flow::Terminates {
                        finally_terminates = true;
                    }
                    cursor = next;
                }
            } else {
                break;
            }
        }
        if finally_terminates {
            (Flow::Terminates, cursor)
        } else {
            (Flow::Unknown, cursor)
        }
    }
}
