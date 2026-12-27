#![cfg_attr(not(feature = "outline"), allow(dead_code))]

use super::outline_projection::lexer::Lexer;
use crate::engine::facts::{DeclarationFact, DeclarationFactKind};
use crate::engine::frontends::shared::outline_stream::{Cursor, Token, TokenKind};
use crate::span::Span;

mod lexer;
pub(crate) use crate::engine::frontends::shared::outline_stream::DeclarationProjection;

#[derive(Default)]
struct ParseResult {
    declarations: Vec<DeclarationFact>,
}

struct Parser<'a> {
    source: &'a str,
    cursor: Cursor<Lexer<'a>>,
    result: ParseResult,
    scopes: Vec<u32>,
    pending_doc: Option<(usize, usize)>,
    last_end: usize,
}

impl<'a> Parser<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            cursor: Cursor::new(Lexer::new(source)),
            result: ParseResult::default(),
            scopes: Vec::new(),
            pending_doc: None,
            last_end: 0,
        }
    }

    fn parse(mut self) -> ParseResult {
        self.items(0);
        self.result
    }

    fn peek(&mut self, index: usize) -> Token {
        self.cursor.peek(index)
    }

    fn bump(&mut self) -> Token {
        let token = self.cursor.bump();
        self.last_end = token.end;
        token
    }

    fn text(&self, token: Token) -> &'a str {
        self.source.get(token.start..token.end).unwrap_or("")
    }

    fn word_at(&mut self, index: usize) -> &'a str {
        let source = self.source;
        let token = self.peek(index);
        source.get(token.start..token.end).unwrap_or("")
    }

    fn is_punct(&mut self, byte: u8) -> bool {
        self.peek(0).kind == TokenKind::Punct(byte)
    }

    fn is_word(&mut self, word: &str) -> bool {
        let token = self.peek(0);
        token.kind == TokenKind::Identifier && self.text(token) == word
    }

    fn trim_end(&self, mut end: usize) -> usize {
        while end > 0 && self.source.as_bytes()[end - 1].is_ascii_whitespace() {
            end -= 1;
        }
        end
    }

    fn line_indent(&self, pos: usize) -> usize {
        let bytes = self.source.as_bytes();
        let start = bytes[..pos.min(bytes.len())]
            .iter()
            .rposition(|&b| b == b'\n')
            .map_or(0, |line| line + 1);
        let mut indent = 0usize;
        for &byte in &bytes[start..pos.min(bytes.len())] {
            match byte {
                b' ' => indent += 1,
                b'\t' => indent += 4,
                _ => break,
            }
        }
        indent
    }

    fn line_break_between(&self, start: usize, end: usize) -> bool {
        self.source
            .as_bytes()
            .get(start..end)
            .is_some_and(|bytes| bytes.contains(&b'\n') || bytes.contains(&b'\r'))
    }

    fn take_trivia(&mut self, indent: usize) -> bool {
        let token = self.peek(0);
        if !matches!(token.kind, TokenKind::Comment | TokenKind::DocComment) {
            return false;
        }
        if self.line_indent(token.start) < indent && indent > 0 {
            return false;
        }
        self.bump();
        if token.kind == TokenKind::Comment {
            self.pending_doc = Some(
                self.pending_doc
                    .map_or((token.start, token.end), |(start, _)| (start, token.end)),
            );
        }
        true
    }

    fn add(
        &mut self,
        kind: DeclarationFactKind,
        name: Token,
        start: usize,
        signature_end: usize,
        end: usize,
        own_scope: bool,
    ) -> usize {
        let index = self.result.declarations.len();
        let end = end.max(start);
        let signature_end = self.trim_end(signature_end).min(end).max(start);
        self.result.declarations.push(DeclarationFact {
            kind,
            name: Span::new(name.start as u32, name.end as u32),
            range: Span::new(start as u32, end as u32),
            signature: Span::new(start as u32, signature_end as u32),
            parent: self.scopes.last().copied(),
            opens_scope: own_scope,
            documentation: self
                .pending_doc
                .take()
                .map(|(a, b)| Span::new(a as u32, b as u32)),
        });
        index
    }

    fn items(&mut self, indent: usize) {
        loop {
            loop {
                let token = self.peek(0);
                if token.kind == TokenKind::Eof {
                    return;
                }
                if matches!(token.kind, TokenKind::Comment | TokenKind::DocComment) {
                    if self.line_indent(token.start) < indent && indent > 0 {
                        return;
                    }
                    self.take_trivia(indent);
                    continue;
                }
                break;
            }
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                return;
            }
            let token_indent = self.line_indent(token.start);
            if token_indent < indent {
                return;
            }
            let before = token.start;
            if token_indent > indent {
                self.items(token_indent);
                if self.peek(0).start == before && self.peek(0).kind != TokenKind::Eof {
                    self.bump();
                }
                continue;
            }
            self.item(indent);
            if self.peek(0).start == before && self.peek(0).kind != TokenKind::Eof {
                self.bump();
            }
        }
    }

    fn item(&mut self, indent: usize) {
        let mut declaration_start = self.peek(0).start;
        let mut decorated = false;
        while self.is_punct(b'@') {
            if !decorated {
                declaration_start = self.peek(0).start;
                decorated = true;
            }
            self.skip_logical_line();
            while matches!(
                self.peek(0).kind,
                TokenKind::Comment | TokenKind::DocComment
            ) {
                let token = self.peek(0);
                if self.line_indent(token.start) < indent {
                    break;
                }
                self.take_trivia(indent);
            }
        }
        if self.is_word("def") || (self.is_word("async") && self.word_at(1) == "def") {
            self.definition(declaration_start, indent, false);
        } else if self.is_word("class") {
            self.definition(declaration_start, indent, true);
        } else {
            self.pending_doc = None;
            self.skip_statement(indent);
            let _ = decorated;
        }
    }

    fn definition(&mut self, start: usize, indent: usize, is_class: bool) {
        let signature_start = self.peek(0).start;
        if self.is_word("async") {
            self.bump();
        }
        self.bump();
        let name = if self.peek(0).kind == TokenKind::Identifier {
            Some(self.bump())
        } else {
            None
        };
        let mut parens = 0usize;
        let mut brackets = 0usize;
        let mut braces = 0usize;
        let mut sig_end = name.map_or(self.last_end, |name| name.end);
        let delimiter = loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                break token;
            }
            if parens == 0 && brackets == 0 && braces == 0 && token.kind == TokenKind::Punct(b':') {
                break token;
            }
            if parens == 0 && brackets == 0 && braces == 0 && token.kind == TokenKind::Punct(b';') {
                break token;
            }
            match token.kind {
                TokenKind::Punct(b'(') => parens += 1,
                TokenKind::Punct(b')') => parens = parens.saturating_sub(1),
                TokenKind::Punct(b'[') => brackets += 1,
                TokenKind::Punct(b']') => brackets = brackets.saturating_sub(1),
                TokenKind::Punct(b'{') => braces += 1,
                TokenKind::Punct(b'}') => braces = braces.saturating_sub(1),
                _ => {}
            }
            sig_end = self.bump().end;
        };
        let colon = if delimiter.kind == TokenKind::Punct(b':') {
            let token = self.bump();
            sig_end = token.end;
            Some(token)
        } else {
            None
        };
        let Some(name) = name else {
            self.skip_statement(indent);
            return;
        };
        let kind = if is_class {
            DeclarationFactKind::Class
        } else {
            DeclarationFactKind::Function
        };
        let index = self.add(kind, name, start, sig_end, sig_end.max(name.end), true);
        let signature_end = self.result.declarations[index].signature.end;
        self.result.declarations[index].signature =
            Span::new(signature_start as u32, signature_end);
        self.scopes.push(index as u32);
        let mut docstring = None;
        let mut range_end = colon.map_or(sig_end, |token| token.end);
        let next = self.peek(0);
        if next.kind != TokenKind::Eof {
            let next_indent = self.line_indent(next.start);
            if colon.is_some() && next_indent > indent {
                if self.peek(0).kind == TokenKind::Literal {
                    let literal = self.peek(0);
                    let after_literal = self.peek(1);
                    let literal_is_doc = after_literal.kind == TokenKind::Eof
                        || self.line_break_between(literal.end, after_literal.start)
                        || (after_literal.kind == TokenKind::Comment
                            && self.line_break_between(literal.end, after_literal.start));
                    if literal_is_doc && self.is_string_literal(literal) {
                        self.bump();
                        docstring = Some((literal.start, literal.end));
                        range_end = literal.end;
                        if self.peek(0).kind == TokenKind::Comment {
                            let comment = self.peek(0);
                            if self.line_break_between(literal.end, comment.start) {
                                // comment on a separate line remains trivia
                            } else {
                                self.bump();
                            }
                        }
                    }
                }
                self.items(next_indent);
                range_end = range_end.max(self.last_end);
            } else if colon.is_some() && !self.line_break_between(self.last_end, next.start) {
                range_end = self.skip_inline_suite(indent);
            }
        }
        self.scopes.pop();
        if let Some((a, b)) = docstring {
            self.result.declarations[index].documentation = Some(Span::new(a as u32, b as u32));
        }
        self.result.declarations[index].range =
            Span::new(start as u32, range_end.max(sig_end) as u32);
    }

    fn is_string_literal(&self, token: Token) -> bool {
        let text = self.text(token).to_ascii_lowercase();
        text.contains('\'') || text.contains('"')
    }

    fn skip_inline_suite(&mut self, indent: usize) -> usize {
        let mut parens = 0usize;
        let mut brackets = 0usize;
        let mut braces = 0usize;
        let mut previous = Token::EOF;
        let mut end = self.last_end;
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                break;
            }
            if parens == 0
                && brackets == 0
                && braces == 0
                && previous.kind != TokenKind::Eof
                && self.line_break_between(previous.end, token.start)
                && !self.text(previous).ends_with('\\')
            {
                break;
            }
            if parens == 0
                && brackets == 0
                && braces == 0
                && previous.kind != TokenKind::Eof
                && self.line_break_between(previous.end, token.start)
                && self.line_indent(token.start) <= indent
            {
                break;
            }
            match token.kind {
                TokenKind::Punct(b'(') => parens += 1,
                TokenKind::Punct(b')') => parens = parens.saturating_sub(1),
                TokenKind::Punct(b'[') => brackets += 1,
                TokenKind::Punct(b']') => brackets = brackets.saturating_sub(1),
                TokenKind::Punct(b'{') => braces += 1,
                TokenKind::Punct(b'}') => braces = braces.saturating_sub(1),
                _ => {}
            }
            previous = self.bump();
            end = previous.end;
        }
        self.trim_end(end)
    }

    fn skip_logical_line(&mut self) {
        let mut parens = 0usize;
        let mut brackets = 0usize;
        let mut braces = 0usize;
        let mut previous = Token::EOF;
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                return;
            }
            if parens == 0
                && brackets == 0
                && braces == 0
                && previous.kind != TokenKind::Eof
                && self.line_break_between(previous.end, token.start)
                && !self.text(previous).ends_with('\\')
            {
                return;
            }
            match token.kind {
                TokenKind::Punct(b'(') => parens += 1,
                TokenKind::Punct(b')') => parens = parens.saturating_sub(1),
                TokenKind::Punct(b'[') => brackets += 1,
                TokenKind::Punct(b']') => brackets = brackets.saturating_sub(1),
                TokenKind::Punct(b'{') => braces += 1,
                TokenKind::Punct(b'}') => braces = braces.saturating_sub(1),
                _ => {}
            }
            previous = self.bump();
        }
    }

    fn skip_statement(&mut self, indent: usize) {
        let mut parens = 0usize;
        let mut brackets = 0usize;
        let mut braces = 0usize;
        let mut previous = Token::EOF;
        let mut last_significant = Token::EOF;
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                return;
            }
            if parens == 0
                && brackets == 0
                && braces == 0
                && previous.kind != TokenKind::Eof
                && self.line_break_between(previous.end, token.start)
                && !self.text(previous).ends_with('\\')
            {
                break;
            }
            if token.kind != TokenKind::Comment {
                last_significant = token;
            }
            match token.kind {
                TokenKind::Punct(b'(') => parens += 1,
                TokenKind::Punct(b')') => parens = parens.saturating_sub(1),
                TokenKind::Punct(b'[') => brackets += 1,
                TokenKind::Punct(b']') => brackets = brackets.saturating_sub(1),
                TokenKind::Punct(b'{') => braces += 1,
                TokenKind::Punct(b'}') => braces = braces.saturating_sub(1),
                _ => {}
            }
            previous = self.bump();
        }
        if last_significant.kind == TokenKind::Punct(b':') {
            let next = self.peek(0);
            if next.kind != TokenKind::Eof {
                let body_indent = self.line_indent(next.start);
                if body_indent > indent {
                    self.items(body_indent);
                }
            }
        }
    }
}

/// Parse declaration facts using the frontend-owned streaming scanner without
/// building a Core tree.
pub(crate) fn parse(source: &str) -> DeclarationProjection {
    let parsed = Parser::new(source).parse();
    DeclarationProjection {
        facts: parsed.declarations,
        diagnostics: Vec::new(),
    }
}
