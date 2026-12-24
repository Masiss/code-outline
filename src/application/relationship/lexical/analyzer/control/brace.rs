use crate::application::relationship::types::{RelationshipDeclaration, UnreachableFact};
use crate::application::types::ByteRange;
use crate::language::Language;

use super::super::super::token::{Token, TokenKind};
use super::{Flow, MAX_UNREACHABLE_FACTS, combine};

pub(super) fn brace_function_flow(
    source: &str,
    language: Language,
    tokens: &[Token],
    declaration: &RelationshipDeclaration,
    declaration_id: Option<u32>,
    unreachable: &mut Vec<UnreachableFact>,
    truncated: &mut bool,
) -> Option<bool> {
    let start = tokens
        .iter()
        .position(|token| token.start >= declaration.name_range.end)?;
    let end = tokens
        .iter()
        .position(|token| token.start >= declaration.range.end)
        .unwrap_or(tokens.len());
    let open = (start..end).find(|&index| {
        tokens[index].kind == TokenKind::Punct && tokens[index].text(source) == "{"
    })?;
    let close = matching(tokens, source, open, "{", "}")?;
    let mut parser = BraceParser {
        source,
        language,
        tokens,
        declaration: declaration_id,
        unreachable,
        truncated,
    };
    Some(parser.scan_block(open + 1, close) == Flow::FallsThrough)
}

fn matching(tokens: &[Token], source: &str, open: usize, left: &str, right: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (index, token) in tokens.iter().enumerate().skip(open) {
        if token.kind != TokenKind::Punct {
            continue;
        }
        match token.text(source) {
            text if text == left => depth += 1,
            text if text == right => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

struct BraceParser<'a> {
    source: &'a str,
    language: Language,
    tokens: &'a [Token],
    declaration: Option<u32>,
    unreachable: &'a mut Vec<UnreachableFact>,
    truncated: &'a mut bool,
}

impl<'a> BraceParser<'a> {
    fn text(&self, index: usize) -> &'a str {
        self.tokens[index].text(self.source)
    }

    fn is_punct(&self, index: usize, text: &str) -> bool {
        self.tokens
            .get(index)
            .is_some_and(|token| token.kind == TokenKind::Punct && token.text(self.source) == text)
    }

    fn is_ident(&self, index: usize, text: &str) -> bool {
        self.tokens
            .get(index)
            .is_some_and(|token| token.kind == TokenKind::Ident && token.text(self.source) == text)
    }

    fn record_unreachable(&mut self, index: usize) {
        if self.unreachable.len() >= MAX_UNREACHABLE_FACTS {
            *self.truncated = true;
            return;
        }
        let Some(token) = self.tokens.get(index) else {
            return;
        };
        self.unreachable.push(UnreachableFact {
            declaration: self.declaration,
            name: token.text(self.source).chars().take(64).collect(),
            range: ByteRange {
                start: token.start,
                end: token.end,
            },
        });
    }

    fn scan_block(&mut self, mut index: usize, end: usize) -> Flow {
        let mut last_flow = Flow::FallsThrough;
        let mut any = false;
        while index < end {
            while index < end && self.is_punct(index, ";") {
                index += 1;
            }
            if index >= end {
                break;
            }
            if self.language == Language::Rust && !self.has_top_level_semicolon(index, end) {
                return self.parse_rust_tail(index, end);
            }
            let statement_start = index;
            let (flow, next) = self.parse_statement(index, end);
            any = true;
            last_flow = flow;
            index = next.max(statement_start + 1);
            if flow == Flow::Terminates {
                let mut remaining = index;
                loop {
                    while remaining < end && self.is_punct(remaining, ";") {
                        remaining += 1;
                    }
                    if remaining >= end {
                        return Flow::Terminates;
                    }
                    let token = self.tokens[remaining];
                    if self.language == Language::Rust
                        && (self.is_punct(remaining, "#")
                            || (token.kind == TokenKind::Ident
                                && matches!(
                                    self.text(remaining),
                                    "fn" | "struct"
                                        | "enum"
                                        | "impl"
                                        | "trait"
                                        | "type"
                                        | "const"
                                        | "static"
                                        | "use"
                                        | "mod"
                                )))
                    {
                        remaining = self.skip_statement(remaining, end);
                        continue;
                    }
                    if token.kind == TokenKind::Directive {
                        return Flow::Unknown;
                    }
                    let label = token.kind == TokenKind::Ident
                        && self.is_punct(remaining + 1, ":")
                        && !matches!(self.text(remaining), "case" | "default");
                    if label {
                        index = remaining;
                        last_flow = Flow::Unknown;
                        break;
                    }
                    self.record_unreachable(remaining);
                    return Flow::Terminates;
                }
                continue;
            }
        }
        if any { last_flow } else { Flow::FallsThrough }
    }

    fn has_top_level_semicolon(&self, start: usize, end: usize) -> bool {
        let (mut round, mut square, mut curly) = (0usize, 0usize, 0usize);
        for index in start..end {
            if self.tokens[index].kind != TokenKind::Punct {
                continue;
            }
            match self.text(index) {
                "(" => round += 1,
                ")" => round = round.saturating_sub(1),
                "[" => square += 1,
                "]" => square = square.saturating_sub(1),
                "{" => curly += 1,
                "}" => curly = curly.saturating_sub(1),
                ";" if round == 0 && square == 0 && curly == 0 => return true,
                _ => {}
            }
        }
        false
    }

    fn parse_rust_tail(&mut self, index: usize, end: usize) -> Flow {
        if self.is_ident(index, "match") {
            self.scan_nested_blocks(index, end);
            return Flow::Unknown;
        }
        let control_keyword = self.tokens[index].kind == TokenKind::Ident
            && matches!(
                self.text(index),
                "if" | "while" | "for" | "loop" | "return" | "break" | "continue"
            );
        let (flow, _) = self.parse_statement(index, end);
        if flow == Flow::FallsThrough && !control_keyword {
            Flow::Terminates
        } else {
            flow
        }
    }

    fn scan_nested_blocks(&mut self, start: usize, end: usize) {
        let mut index = start;
        while index < end {
            if self.is_punct(index, "{")
                && let Some(close) = matching(self.tokens, self.source, index, "{", "}")
                && close <= end
            {
                self.scan_block(index + 1, close);
                index = close + 1;
                continue;
            }
            index += 1;
        }
    }

    fn parse_statement(&mut self, index: usize, end: usize) -> (Flow, usize) {
        if index >= end {
            return (Flow::FallsThrough, end);
        }
        let token = self.tokens[index];
        if token.kind == TokenKind::Directive {
            return (Flow::FallsThrough, index + 1);
        }
        if token.kind == TokenKind::Ident {
            match token.text(self.source) {
                "if" => return self.parse_if(index, end),
                "while" | "for" | "loop" => return self.parse_loop(index, end),
                "do" => return self.parse_do(index, end),
                "switch" | "match" => return self.parse_switch(index, end),
                "try" => return self.parse_try(index, end),
                "return" => return (Flow::Terminates, self.skip_return(index + 1, end)),
                "throw" | "raise" => return (Flow::Terminates, self.skip_statement(index, end)),
                "panic" | "abort" | "exit" | "_Exit" | "_exit" | "unreachable" | "todo"
                | "unimplemented" => {
                    let invokes = self.tokens.get(index + 1).is_some_and(|next| {
                        (next.kind == TokenKind::Punct
                            && matches!(next.text(self.source), "!" | "("))
                            || (next.kind == TokenKind::Ident && next.text(self.source) == "!")
                    });
                    let next = self.skip_statement(index, end);
                    return (
                        if invokes {
                            Flow::Terminates
                        } else {
                            Flow::FallsThrough
                        },
                        next,
                    );
                }
                "break" | "continue" => {
                    return (Flow::Terminates, self.skip_statement(index, end));
                }
                "else" | "catch" | "finally" => return (Flow::FallsThrough, index + 1),
                _ => {}
            }
        }
        (Flow::FallsThrough, self.skip_statement(index, end))
    }

    fn parse_if(&mut self, index: usize, end: usize) -> (Flow, usize) {
        let mut cursor = index + 1;
        if self.is_punct(cursor, "(") {
            if let Some(close) = matching(self.tokens, self.source, cursor, "(", ")") {
                cursor = close + 1;
            }
        } else {
            let mut depth = 0usize;
            while cursor < end {
                if self.tokens[cursor].kind == TokenKind::Punct {
                    match self.text(cursor) {
                        "(" | "[" => depth += 1,
                        ")" | "]" => depth = depth.saturating_sub(1),
                        "{" if depth == 0 => break,
                        ";" if depth == 0 => break,
                        _ => {}
                    }
                }
                cursor += 1;
            }
        }
        let (consequent, next) = self.parse_branch(cursor, end);
        let mut cursor = next;
        let mut alternate = None;
        if self.is_ident(cursor, "else") {
            let (flow, next) = self.parse_branch(cursor + 1, end);
            alternate = Some(flow);
            cursor = next;
        }
        let flow = match alternate {
            Some(other) => combine(&consequent, &other),
            None => Flow::FallsThrough,
        };
        (flow, self.skip_semicolon(cursor, end))
    }

    fn parse_branch(&mut self, index: usize, end: usize) -> (Flow, usize) {
        if index >= end {
            return (Flow::FallsThrough, end);
        }
        if self.is_punct(index, "{")
            && let Some(close) = matching(self.tokens, self.source, index, "{", "}")
        {
            let close = close.min(end);
            return (self.scan_block(index + 1, close), close + 1);
        }
        self.parse_statement(index, end)
    }

    fn parse_loop(&mut self, index: usize, end: usize) -> (Flow, usize) {
        let keyword = self.text(index);
        let mut cursor = index + 1;
        let mut round = 0usize;
        let condition_start = cursor;
        while cursor < end {
            if self.tokens[cursor].kind == TokenKind::Punct {
                match self.text(cursor) {
                    "(" | "[" => round += 1,
                    ")" | "]" => round = round.saturating_sub(1),
                    "{" if round == 0 => break,
                    ";" if round == 0 => break,
                    _ => {}
                }
            }
            cursor += 1;
        }
        let mut infinite = keyword == "loop";
        if (keyword == "for" && cursor == condition_start)
            || (keyword == "for"
                && self.tokens.get(condition_start).is_some_and(|token| {
                    token.kind == TokenKind::Punct && token.text(self.source) == "{"
                }))
        {
            infinite = true;
        }
        if keyword == "while" && cursor > condition_start {
            let condition: Vec<&str> = (condition_start..cursor)
                .filter(|&i| !self.is_punct(i, "(") && !self.is_punct(i, ")"))
                .map(|i| self.text(i))
                .collect();
            if condition == ["true"] || condition == ["1"] {
                infinite = true;
            }
        }
        let (body, next) = if self.is_punct(cursor, "{") {
            self.parse_branch(cursor, end)
        } else {
            let body_end = self.skip_statement(cursor, end);
            self.scan_block(cursor, body_end);
            (Flow::FallsThrough, body_end)
        };
        let has_break = self.range_contains_ident(index, next, "break");
        let flow = if infinite && body == Flow::Terminates && !has_break {
            Flow::Terminates
        } else if (keyword == "while" || keyword == "for") && !infinite {
            Flow::FallsThrough
        } else {
            Flow::Unknown
        };
        (flow, self.skip_semicolon(next, end))
    }

    fn parse_do(&mut self, index: usize, end: usize) -> (Flow, usize) {
        let (body, mut cursor) = self.parse_branch(index + 1, end);
        if self.is_ident(cursor, "while") {
            cursor += 1;
            if self.is_punct(cursor, "(")
                && let Some(close) = matching(self.tokens, self.source, cursor, "(", ")")
            {
                cursor = close + 1;
            }
        }
        let cursor = self.skip_semicolon(cursor, end);
        let flow = if body == Flow::Terminates && !self.range_contains_ident(index, cursor, "break")
        {
            Flow::Terminates
        } else {
            Flow::FallsThrough
        };
        (flow, cursor)
    }

    fn parse_switch(&mut self, index: usize, end: usize) -> (Flow, usize) {
        let mut cursor = index + 1;
        while cursor < end && !self.is_punct(cursor, "{") {
            cursor += 1;
        }
        if cursor < end
            && let Some(close) = matching(self.tokens, self.source, cursor, "{", "}")
        {
            let close = close.min(end);
            // Case labels interleave blocks; avoid statement reachability
            // analysis across clauses and stay conservative on switch/match.
            return (Flow::Unknown, self.skip_semicolon(close + 1, end));
        }
        (Flow::Unknown, self.skip_statement(index, end))
    }

    fn parse_try(&mut self, index: usize, end: usize) -> (Flow, usize) {
        let mut cursor = index + 1;
        let mut finally_terminates = false;
        while cursor < end {
            if self.is_punct(cursor, "{")
                && let Some(close) = matching(self.tokens, self.source, cursor, "{", "}")
            {
                let close = close.min(end);
                let flow = self.scan_block(cursor + 1, close);
                let previous = if cursor > index {
                    self.text(cursor - 1)
                } else {
                    ""
                };
                if previous == "finally" && flow == Flow::Terminates {
                    finally_terminates = true;
                }
                cursor = close + 1;
                if self.is_ident(cursor, "catch")
                    || self.is_ident(cursor, "finally")
                    || self.is_ident(cursor, "except")
                    || self.is_ident(cursor, "else")
                {
                    let keyword = self.text(cursor);
                    cursor += 1;
                    if keyword == "catch"
                        && self.is_punct(cursor, "(")
                        && let Some(close) = matching(self.tokens, self.source, cursor, "(", ")")
                    {
                        cursor = close + 1;
                    }
                    continue;
                }
            }
            cursor += 1;
        }
        if finally_terminates {
            (Flow::Terminates, cursor)
        } else {
            (Flow::Unknown, self.skip_semicolon(cursor, end))
        }
    }

    fn range_contains_ident(&self, start: usize, end: usize, name: &str) -> bool {
        (start..end.min(self.tokens.len())).any(|index| self.is_ident(index, name))
    }

    fn skip_semicolon(&self, index: usize, end: usize) -> usize {
        if index < end && self.is_punct(index, ";") {
            index + 1
        } else {
            index
        }
    }

    fn is_line_terminator(&self, index: usize) -> bool {
        let Some(token) = self.tokens.get(index) else {
            return true;
        };
        if !token.has_line_break_before() {
            return false;
        }
        if matches!(
            self.language,
            Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte
        ) {
            if index > 0 {
                let previous = self.tokens[index - 1];
                if previous.kind == TokenKind::Punct
                    && matches!(
                        previous.text(self.source),
                        "." | ","
                            | "("
                            | "["
                            | "{"
                            | "="
                            | ":"
                            | "+"
                            | "-"
                            | "*"
                            | "/"
                            | "%"
                            | "&&"
                            | "||"
                            | "??"
                            | "|"
                            | "&"
                            | "<"
                            | ">"
                            | "=="
                            | "==="
                            | "=>"
                            | "?"
                            | "!"
                            | "~"
                    )
                {
                    return false;
                }
            }
            if token.kind == TokenKind::Punct
                && matches!(
                    token.text(self.source),
                    "." | ","
                        | ")"
                        | "]"
                        | "}"
                        | ";"
                        | "?"
                        | ":"
                        | "="
                        | "+"
                        | "-"
                        | "*"
                        | "/"
                        | "%"
                        | "&&"
                        | "||"
                        | "??"
                        | "|"
                        | "&"
                        | "<"
                        | ">"
                        | "=="
                        | "==="
                )
            {
                return false;
            }
            if token.kind == TokenKind::Ident
                && matches!(
                    token.text(self.source),
                    "else" | "catch" | "finally" | "extends" | "implements" | "from" | "as"
                )
            {
                return false;
            }
            return true;
        }
        if self.language == Language::Go {
            let previous = if index > 0 {
                self.tokens[index - 1]
            } else {
                *token
            };
            if previous.kind == TokenKind::Punct
                && matches!(
                    previous.text(self.source),
                    "." | ","
                        | "("
                        | "["
                        | "{"
                        | "="
                        | "+"
                        | "-"
                        | "*"
                        | "/"
                        | "%"
                        | "&&"
                        | "||"
                        | "!"
                        | "<"
                        | ">"
                        | "=="
                        | "!="
                        | "<="
                        | ">="
                )
            {
                return false;
            }
            return true;
        }
        false
    }

    fn skip_statement(&self, start: usize, end: usize) -> usize {
        let (mut round, mut square, mut curly) = (0usize, 0usize, 0usize);
        let mut index = start;
        let mut consumed = false;
        while index < end {
            let token = self.tokens[index];
            if consumed && round == 0 && square == 0 && curly == 0 && self.is_line_terminator(index)
            {
                return index;
            }
            consumed = true;
            if token.kind == TokenKind::Punct {
                match token.text(self.source) {
                    "(" => round += 1,
                    ")" => round = round.saturating_sub(1),
                    "[" => square += 1,
                    "]" => square = square.saturating_sub(1),
                    "{" => curly += 1,
                    "}" => {
                        if curly == 0 {
                            return index;
                        }
                        curly -= 1;
                        if curly == 0 && round == 0 && square == 0 {
                            let next = index + 1;
                            if next < end && self.is_punct(next, ";") {
                                return next + 1;
                            }
                            let continuation = next < end
                                && self.tokens[next].kind == TokenKind::Punct
                                && matches!(
                                    self.text(next),
                                    "." | "(" | "[" | "?" | ":" | "," | ")" | "]" | ";"
                                );
                            let else_like = next < end
                                && self.tokens[next].kind == TokenKind::Ident
                                && matches!(
                                    self.text(next),
                                    "else" | "catch" | "finally" | "while"
                                );
                            if !continuation && !else_like {
                                return next;
                            }
                        }
                    }
                    ";" if round == 0 && square == 0 && curly == 0 => return index + 1,
                    _ => {}
                }
            }
            index += 1;
        }
        end
    }

    fn skip_return(&self, start: usize, end: usize) -> usize {
        let (mut round, mut square, mut curly) = (0usize, 0usize, 0usize);
        let mut index = start;
        let mut consumed = false;
        while index < end {
            let token = self.tokens[index];
            if consumed && round == 0 && square == 0 && curly == 0 && self.is_line_terminator(index)
            {
                return index;
            }
            consumed = true;
            if token.kind == TokenKind::Punct {
                match token.text(self.source) {
                    "(" => round += 1,
                    ")" => round = round.saturating_sub(1),
                    "[" => square += 1,
                    "]" => square = square.saturating_sub(1),
                    "{" => curly += 1,
                    "}" => {
                        if curly == 0 {
                            return index;
                        }
                        curly -= 1;
                    }
                    ";" if round == 0 && square == 0 && curly == 0 => return index + 1,
                    _ => {}
                }
            }
            index += 1;
        }
        end
    }
}
