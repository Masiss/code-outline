#![cfg_attr(not(feature = "outline"), allow(dead_code))]

use crate::engine::facts::{DeclarationFact, DeclarationFactKind};
use crate::span::Span;
use stream::{Cursor, OutlineTokenSource, Token, TokenKind};
use types::ParseResult;

mod decl;
mod members;
pub(super) mod stream;
pub(super) mod types;

/// Neutral declaration projection produced by the shared streaming scanner.
pub(crate) struct DeclarationProjection {
    pub(crate) facts: Vec<DeclarationFact>,
    pub(crate) diagnostics: Vec<Span>,
}

struct Parser<'a> {
    source: &'a str,
    cursor: Cursor<OutlineTokenSource<'a>>,
    result: ParseResult,
    scopes: Vec<u32>,
    pending_doc: Option<(usize, usize)>,
    last_end: usize,
}

impl<'a> Parser<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            cursor: Cursor::new(OutlineTokenSource::new(source)),
            result: ParseResult::default(),
            scopes: Vec::new(),
            pending_doc: None,
            last_end: 0,
        }
    }

    fn parse(mut self) -> ParseResult {
        self.items(false);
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

    fn is_punct_at(&mut self, index: usize, byte: u8) -> bool {
        self.peek(index).kind == TokenKind::Punct(byte)
    }

    fn is_word(&mut self, word: &str) -> bool {
        let token = self.peek(0);
        token.kind == TokenKind::Identifier && self.text(token) == word
    }

    fn take_trivia(&mut self) -> bool {
        let token = self.peek(0);
        if !matches!(token.kind, TokenKind::Comment | TokenKind::DocComment) {
            return false;
        }
        self.bump();
        if token.kind == TokenKind::DocComment {
            self.pending_doc = Some(
                self.pending_doc
                    .map_or((token.start, token.end), |(start, _)| (start, token.end)),
            );
        } else {
            self.pending_doc = None;
        }
        true
    }

    fn trim_end(&self, mut end: usize) -> usize {
        while end > 0 && self.source.as_bytes()[end - 1].is_ascii_whitespace() {
            end -= 1;
        }
        end
    }

    fn line_break_between(&self, start: usize, end: usize) -> bool {
        self.source
            .as_bytes()
            .get(start..end)
            .is_some_and(|bytes| bytes.contains(&b'\n') || bytes.contains(&b'\r'))
    }

    fn unclosed(&mut self, start: usize, end: usize) {
        self.result
            .diagnostics
            .push(Span::new(start as u32, end as u32));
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

    fn items(&mut self, stop_at_brace: bool) -> usize {
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                if stop_at_brace {
                    self.unclosed(token.start, token.end);
                }
                return token.end;
            }
            if self.is_punct(b'}') {
                if stop_at_brace {
                    return self.bump().end;
                }
                self.bump();
                continue;
            }
            if self.is_punct(b';') {
                self.bump();
                continue;
            }
            if self.take_trivia() {
                continue;
            }
            let before = token.start;
            self.item();
            if self.peek(0).start == before && self.peek(0).kind != TokenKind::Eof {
                self.bump();
            }
        }
    }

    fn item(&mut self) {
        self.skip_decorators();
        let start = self.peek(0).start;
        let mut saw_export = false;
        loop {
            if self.take_trivia() {
                continue;
            }
            if self.is_word("export") {
                self.bump();
                saw_export = true;
                continue;
            }
            if self.is_word("default") && saw_export {
                self.bump();
                continue;
            }
            let next_token = self.peek(1);
            let is_global =
                next_token.kind == TokenKind::Identifier && self.text(next_token) == "global";
            if self.is_word("declare") && is_global && self.peek(2).kind == TokenKind::Punct(b'{') {
                self.bump();
                self.bump();
                self.bump();
                self.items(true);
                return;
            }
            if self.is_word("declare") || (self.is_word("abstract") && self.word_at(1) == "class") {
                self.bump();
                continue;
            }
            if self.is_word("async") && self.word_at(1) == "function" {
                self.bump();
                continue;
            }
            break;
        }
        let word = self.word_at(0).to_owned();
        match word.as_str() {
            "function" => self.function_decl(start),
            "class" => self.class_decl(start),
            "interface" => self.interface_decl(start),
            "enum" => self.enum_decl(start),
            "type" if self.is_punct_at(1, b'=') || self.peek(1).kind == TokenKind::Identifier => {
                self.type_alias(start)
            }
            "namespace" | "module" => self.module_decl(start),
            "const" if self.word_at(1) == "enum" => {
                self.bump();
                self.enum_decl(start)
            }
            "const" | "let" | "var" => self.variable_decl(start),
            "import" => self.skip_statement(),
            _ => self.skip_statement(),
        }
    }

    fn skip_decorators(&mut self) {
        while self.is_punct(b'@') {
            self.bump();
            if self.peek(0).kind == TokenKind::Identifier {
                self.bump();
            }
            while self.is_punct(b'.') {
                self.bump();
                if self.peek(0).kind == TokenKind::Identifier {
                    self.bump();
                }
            }
            if self.is_punct(b'(') {
                self.skip_group(b'(', b')');
            }
        }
    }

    fn skip_group(&mut self, open: u8, close: u8) -> usize {
        let first = self.peek(0);
        if first.kind != TokenKind::Punct(open) {
            return first.end;
        }
        self.bump();
        let mut depth = 1usize;
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                self.unclosed(first.start, token.end);
                return token.end;
            }
            self.bump();
            if token.kind == TokenKind::Punct(open) {
                depth += 1;
            } else if token.kind == TokenKind::Punct(close) {
                depth -= 1;
                if depth == 0 {
                    return token.end;
                }
            }
        }
    }

    fn skip_brace_body(&mut self) {
        let open = self.peek(0);
        if open.kind != TokenKind::Punct(b'{') {
            return;
        }
        self.bump();
        let mut depth = 1usize;
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                self.unclosed(open.start, token.end);
                return;
            }
            self.bump();
            if token.kind == TokenKind::Punct(b'{') {
                depth += 1;
            } else if token.kind == TokenKind::Punct(b'}') {
                depth -= 1;
                if depth == 0 {
                    return;
                }
            }
        }
    }

    fn skip_statement(&mut self) {
        let mut parens = 0usize;
        let mut brackets = 0usize;
        let mut braces = 0usize;
        let mut previous = Token::EOF;
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                return;
            }
            if parens == 0 && brackets == 0 && braces == 0 {
                if token.kind == TokenKind::Punct(b';') {
                    self.bump();
                    return;
                }
                if token.kind == TokenKind::Punct(b'}') {
                    return;
                }
                if previous.kind != TokenKind::Eof
                    && self.line_break_between(previous.end, token.start)
                    && self.is_statement_starter(token)
                {
                    return;
                }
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

    fn is_statement_starter(&self, token: Token) -> bool {
        token.kind == TokenKind::Identifier && types::is_outline_statement_starter(self.text(token))
    }

    fn function_decl(&mut self, start: usize) {
        self.bump();
        if self.is_punct(b'*') {
            self.bump();
        }
        let name = if self.peek(0).kind == TokenKind::Identifier {
            Some(self.bump())
        } else {
            None
        };
        let (delimiter, sig_end) = self.scan_header();
        let (end, _) = self.finish_callable_tail(delimiter);
        if let Some(name) = name {
            self.add(
                DeclarationFactKind::Function,
                name,
                start,
                sig_end,
                end,
                false,
            );
        }
    }

    fn scan_header(&mut self) -> (Token, usize) {
        let mut parens = 0usize;
        let mut brackets = 0usize;
        let mut angles = 0usize;
        let mut in_return_type = false;
        let mut expect_type_token = false;
        let mut sig_end = self.peek(0).start;
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                return (token, sig_end);
            }
            if parens == 0 && brackets == 0 {
                if token.kind == TokenKind::Punct(b'{') && in_return_type && expect_type_token {
                    self.skip_brace_body();
                    sig_end = self.last_end;
                    expect_type_token = false;
                    continue;
                }
                if matches!(token.kind, TokenKind::Punct(b'{' | b';' | b'}')) {
                    return (token, sig_end);
                }
            }
            let at_top_before = parens == 0 && brackets == 0;
            if at_top_before && token.kind == TokenKind::Punct(b':') && angles == 0 {
                in_return_type = true;
                expect_type_token = true;
            }
            match token.kind {
                TokenKind::Punct(b'(') => {
                    parens += 1;
                }
                TokenKind::Punct(b')') => {
                    parens = parens.saturating_sub(1);
                }
                TokenKind::Punct(b'[') => {
                    brackets += 1;
                }
                TokenKind::Punct(b']') => {
                    brackets = brackets.saturating_sub(1);
                }
                TokenKind::Punct(b'<') if at_top_before => {
                    angles += 1;
                }
                TokenKind::Punct(b'>') if at_top_before => {
                    angles = angles.saturating_sub(1);
                }
                _ => {}
            }
            if in_return_type && parens == 0 && brackets == 0 {
                match token.kind {
                    TokenKind::Identifier => {
                        let text = self.text(token);
                        let type_prefix = matches!(
                            text,
                            "readonly"
                                | "keyof"
                                | "typeof"
                                | "infer"
                                | "unique"
                                | "new"
                                | "abstract"
                                | "asserts"
                                | "is"
                                | "out"
                                | "in"
                                | "const"
                        );
                        if expect_type_token && !type_prefix {
                            expect_type_token = false;
                        }
                    }
                    TokenKind::Literal => {
                        expect_type_token = false;
                    }
                    TokenKind::Punct(b'|' | b'&' | b'=') => {
                        expect_type_token = true;
                    }
                    TokenKind::Punct(b'>') => {
                        expect_type_token = false;
                    }
                    TokenKind::Punct(b'<') => {
                        expect_type_token = true;
                    }
                    TokenKind::Punct(b',') if angles > 0 => {
                        expect_type_token = true;
                    }
                    TokenKind::Punct(b')' | b']') => {
                        expect_type_token = false;
                    }
                    _ => {}
                }
            }
            sig_end = self.bump().end;
        }
    }

    fn finish_callable_tail(&mut self, delimiter: Token) -> (usize, usize) {
        let mut end = delimiter.end;
        if delimiter.kind == TokenKind::Punct(b'{') {
            self.skip_brace_body();
            end = self.last_end;
        } else if delimiter.kind == TokenKind::Punct(b';') {
            self.bump();
            end = self.last_end;
        } else if delimiter.kind == TokenKind::Eof {
            self.unclosed(delimiter.start, delimiter.end);
        }
        (end, delimiter.end)
    }
}

/// Parse declaration facts using the frontend-owned streaming scanner without
/// building a Core tree.
pub(crate) fn parse(source: &str) -> DeclarationProjection {
    let parsed = Parser::new(source).parse();
    DeclarationProjection {
        facts: parsed.declarations,
        diagnostics: parsed.diagnostics,
    }
}
