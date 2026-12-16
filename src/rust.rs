use crate::lexer::{Cursor, Token, TokenKind, rust::Lexer};
use crate::{
    Declaration, Diagnostic, DiagnosticKind, DocumentationFragment, DocumentationFragmentKind,
    ParseResult, ScopeId, SymbolKind, TextRange,
};

struct RustParser<'source> {
    source: &'source str,
    cursor: Cursor<Lexer<'source>>,
    result: ParseResult,
    scope_stack: Vec<ScopeId>,
    pending_doc: Option<(usize, usize)>,
    pending_outer_fragments: Vec<(TextRange, DocumentationFragmentKind)>,
    inner_docs_allowed: bool,
    delimiters: Vec<u8>,
}

impl<'source> RustParser<'source> {
    fn new(source: &'source str) -> Self {
        Self {
            source,
            cursor: Cursor::new(Lexer::new(source)),
            result: ParseResult::default(),
            scope_stack: Vec::new(),
            pending_doc: None,
            pending_outer_fragments: Vec::new(),
            inner_docs_allowed: true,
            delimiters: Vec::with_capacity(16),
        }
    }

    fn parse(mut self) -> ParseResult {
        self.parse_items(false);
        self.result
    }

    fn parse_items(&mut self, stop_at_brace: bool) -> usize {
        loop {
            let token = self.cursor.peek(0);
            if token.kind == TokenKind::Eof {
                if stop_at_brace {
                    self.result.diagnostics.push(Diagnostic {
                        range: TextRange::from_usize(token.start, token.end),
                        kind: DiagnosticKind::UnclosedDelimiter,
                    });
                }
                return token.end;
            }
            if stop_at_brace && Self::is_punct(token, b'}') {
                self.reset_pending_docs();
                return self.cursor.bump().end;
            }
            match token.kind {
                TokenKind::DocComment => {
                    let comment = self.cursor.bump();
                    self.handle_comment(comment);
                    continue;
                }
                TokenKind::Comment => {
                    let comment = self.cursor.bump();
                    self.extend_pending_doc(comment);
                    continue;
                }
                _ => {}
            }

            if self.try_parse_item() {
                continue;
            }
            self.reset_pending_docs();
            let token = self.cursor.peek(0);
            if token.kind == TokenKind::Eof {
                if stop_at_brace {
                    self.result.diagnostics.push(Diagnostic {
                        range: TextRange::from_usize(token.start, token.end),
                        kind: DiagnosticKind::UnclosedDelimiter,
                    });
                }
                return token.end;
            }
            if stop_at_brace && Self::is_punct(token, b'}') {
                return self.cursor.bump().end;
            }
            if Self::is_punct(token, b'!') {
                self.cursor.bump();
                if Self::is_open(self.cursor.peek(0)) {
                    self.skip_balanced_group();
                }
            } else if Self::is_punct(token, b'{') {
                self.scan_function_body();
            } else {
                self.cursor.bump();
            }
        }
    }

    fn try_parse_item(&mut self) -> bool {
        loop {
            self.skip_attributes();
            let token = self.cursor.peek(0);
            match token.kind {
                TokenKind::DocComment => {
                    let comment = self.cursor.bump();
                    self.handle_comment(comment);
                }
                TokenKind::Comment => {
                    let comment = self.cursor.bump();
                    self.extend_pending_doc(comment);
                }
                _ => break,
            }
        }
        let item_start = self.cursor.peek(0).start;
        self.skip_modifiers();
        let keyword = self.cursor.peek(0);
        if self.is_text(keyword, "macro_rules") {
            self.reset_pending_docs();
            self.cursor.bump();
            if Self::is_punct(self.cursor.peek(0), b'!') {
                self.cursor.bump();
            }
            self.cursor.bump(); // macro name
            if Self::is_open(self.cursor.peek(0)) {
                self.skip_balanced_group();
            }
            return true;
        }
        let Some((kind, opens_scope, has_body)) = self.item_kind(keyword) else {
            return false;
        };
        let is_impl = self.is_text(keyword, "impl");
        if (!is_impl && self.cursor.peek(1).kind != TokenKind::Identifier)
            || (is_impl && self.cursor.peek(1).kind == TokenKind::Eof)
        {
            return false;
        }
        self.parse_item(kind, opens_scope, has_body, item_start);
        true
    }

    fn extend_pending_doc(&mut self, token: Token) {
        self.pending_doc = Some(
            self.pending_doc
                .map_or((token.start, token.end), |(start, _)| (start, token.end)),
        );
    }

    fn reset_pending_docs(&mut self) {
        self.pending_doc = None;
        self.pending_outer_fragments.clear();
    }

    fn handle_comment(&mut self, comment: Token) {
        let text = self.source.get(comment.start..comment.end).unwrap_or("");
        if is_outer_doc_comment(text) {
            self.extend_pending_doc(comment);
            self.pending_outer_fragments.push((
                TextRange::from_usize(comment.start, comment.end),
                DocumentationFragmentKind::OuterComment,
            ));
        } else if is_inner_doc_comment(text) {
            self.reset_pending_docs();
            if self.inner_docs_allowed {
                let owner = self.scope_stack.last().map(|scope| scope.index() as usize);
                self.result
                    .documentation_fragments
                    .push(DocumentationFragment {
                        declaration_index: owner,
                        range: TextRange::from_usize(comment.start, comment.end),
                        kind: DocumentationFragmentKind::InnerDoc,
                    });
            }
        } else {
            self.reset_pending_docs();
        }
    }

    fn skip_attributes(&mut self) {
        while Self::is_punct(self.cursor.peek(0), b'#') {
            let attr_start = self.cursor.peek(0).start;
            self.cursor.bump();
            let inner = if Self::is_punct(self.cursor.peek(0), b'!') {
                self.cursor.bump();
                true
            } else {
                false
            };
            if !Self::is_punct(self.cursor.peek(0), b'[') {
                break;
            }
            let open = self.cursor.bump();
            self.delimiters.clear();
            self.delimiters.push(b']');
            let mut attr_end = open.end;
            let mut top_tokens = 0usize;
            let mut saw_doc_path = false;
            let mut saw_equals = false;
            while !self.delimiters.is_empty() {
                let token = self.cursor.peek(0);
                if token.kind == TokenKind::Eof {
                    self.result.diagnostics.push(Diagnostic {
                        range: TextRange::from_usize(open.start, token.end),
                        kind: DiagnosticKind::UnclosedDelimiter,
                    });
                    attr_end = token.end;
                    break;
                }
                let at_top = self.delimiters.len() == 1;
                if at_top && !matches!(token.kind, TokenKind::Comment | TokenKind::DocComment) {
                    if top_tokens == 0
                        && token.kind == TokenKind::Identifier
                        && self.token_text(token) == "doc"
                    {
                        saw_doc_path = true;
                    } else if top_tokens == 1 && saw_doc_path && Self::is_punct(token, b'=') {
                        saw_equals = true;
                    }
                    top_tokens += 1;
                }
                self.track_group_delimiter(token);
                let close = self.delimiters.is_empty();
                attr_end = token.end;
                self.cursor.bump();
                if close {
                    break;
                }
            }
            self.delimiters.clear();
            if saw_doc_path && saw_equals {
                let range = TextRange::from_usize(attr_start, attr_end);
                if inner {
                    if self.inner_docs_allowed {
                        let owner = self.scope_stack.last().map(|scope| scope.index() as usize);
                        self.result
                            .documentation_fragments
                            .push(DocumentationFragment {
                                declaration_index: owner,
                                range,
                                kind: DocumentationFragmentKind::InnerDoc,
                            });
                    }
                } else {
                    self.pending_outer_fragments
                        .push((range, DocumentationFragmentKind::DocAttribute));
                }
            }
        }
    }

    fn skip_modifiers(&mut self) {
        loop {
            let token = self.cursor.peek(0);
            if self.is_text(token, "pub") {
                self.cursor.bump();
                if Self::is_punct(self.cursor.peek(0), b'(') {
                    self.skip_balanced_group();
                }
            } else if self.is_text(token, "async")
                || self.is_text(token, "unsafe")
                || self.is_text(token, "default")
                || (self.is_text(token, "const") && {
                    let next = self.cursor.peek(1);
                    self.is_text(next, "fn") || self.is_text(next, "impl")
                })
            {
                self.cursor.bump();
            } else if self.is_text(token, "extern") {
                self.cursor.bump();
                if self.cursor.peek(0).kind == TokenKind::Literal {
                    self.cursor.bump();
                }
            } else {
                return;
            }
        }
    }

    fn item_kind(&self, token: Token) -> Option<(SymbolKind, bool, bool)> {
        let text = self.token_text(token);
        Some(match text {
            "mod" => (SymbolKind::Module, true, true),
            "impl" => (SymbolKind::Class, true, true),
            "trait" => (SymbolKind::Interface, true, true),
            "struct" | "union" => (SymbolKind::Class, false, true),
            "enum" => (SymbolKind::Enum, false, true),
            "fn" => (SymbolKind::Function, false, true),
            "const" | "static" => (SymbolKind::Value, false, false),
            "type" => (SymbolKind::Alias, false, false),
            _ => return None,
        })
    }

    fn parse_item(
        &mut self,
        kind: SymbolKind,
        opens_scope: bool,
        has_body: bool,
        item_start: usize,
    ) {
        let keyword = self.cursor.bump();
        let is_impl = self.is_text(keyword, "impl");
        let name = if is_impl {
            None
        } else {
            let next = self.cursor.peek(0);
            if self.is_text(keyword, "static") && self.is_text(next, "mut") {
                self.cursor.bump();
            }
            Some(self.cursor.bump())
        };
        let (signature_end, body_open, declaration_end, impl_name) =
            self.scan_item_tail(has_body, is_impl);
        let name_range = if is_impl {
            impl_name.unwrap_or_else(|| TextRange::from_usize(keyword.end, keyword.end))
        } else if let Some(name) = name {
            TextRange::from_usize(name.start, name.end)
        } else {
            TextRange::from_usize(keyword.end, keyword.end)
        };

        let parent_scope = self.scope_stack.last().copied();
        let placeholder = self.result.declarations.len();
        let scope_id = opens_scope.then_some(ScopeId(placeholder as u32));
        let documentation = self
            .pending_doc
            .take()
            .map(|(doc_start, doc_end)| TextRange::from_usize(doc_start, doc_end));
        self.result.declarations.push(Declaration {
            kind,
            name: name_range,
            range: TextRange::from_usize(item_start, declaration_end),
            signature: TextRange::from_usize(item_start, self.trim_signature_end(signature_end)),
            parent_scope,
            own_scope: scope_id,
            documentation,
        });
        for (range, kind) in std::mem::take(&mut self.pending_outer_fragments) {
            self.result
                .documentation_fragments
                .push(DocumentationFragment {
                    declaration_index: Some(placeholder),
                    range,
                    kind,
                });
        }
        if let Some(open) = body_open {
            let end = if opens_scope {
                self.cursor.bump();
                if let Some(id) = scope_id {
                    self.scope_stack.push(id);
                }
                let saved_inner = self.inner_docs_allowed;
                self.inner_docs_allowed = true;
                let end = self.parse_items(true);
                self.inner_docs_allowed = saved_inner;
                if scope_id.is_some() {
                    self.scope_stack.pop();
                }
                end.max(open.end)
            } else if kind == SymbolKind::Function {
                self.scan_function_body()
            } else {
                self.skip_balanced_group()
            };
            if let Some(declaration) = self.result.declarations.get_mut(placeholder) {
                declaration.range = TextRange::from_usize(item_start, end);
            }
        }
    }

    fn scan_item_tail(
        &mut self,
        has_body: bool,
        is_impl: bool,
    ) -> (usize, Option<Token>, usize, Option<TextRange>) {
        self.delimiters.clear();
        let mut impl_name_start = None;
        let mut impl_name_end = None;
        let mut impl_where_seen = false;
        loop {
            let token = self.cursor.peek(0);
            if token.kind == TokenKind::Eof {
                return (
                    token.start,
                    None,
                    token.end,
                    impl_name_start
                        .zip(impl_name_end)
                        .map(|(start, end)| TextRange::from_usize(start, end)),
                );
            }
            let at_top_level = self.delimiters.is_empty();
            if at_top_level {
                if has_body && Self::is_punct(token, b'{') {
                    return (
                        token.start,
                        Some(token),
                        token.start,
                        impl_name_start
                            .zip(impl_name_end)
                            .map(|(start, end)| TextRange::from_usize(start, end)),
                    );
                }
                if Self::is_punct(token, b';') {
                    let end = self.cursor.bump().end;
                    return (
                        end,
                        None,
                        end,
                        impl_name_start
                            .zip(impl_name_end)
                            .map(|(start, end)| TextRange::from_usize(start, end)),
                    );
                }
                if Self::is_punct(token, b'}') {
                    return (
                        token.start,
                        None,
                        token.start,
                        impl_name_start
                            .zip(impl_name_end)
                            .map(|(start, end)| TextRange::from_usize(start, end)),
                    );
                }
            }

            if is_impl && !impl_where_seen {
                if at_top_level && self.is_text(token, "where") {
                    impl_where_seen = true;
                } else if at_top_level && self.is_text(token, "for") && impl_name_start.is_some() {
                    impl_name_start = None;
                    impl_name_end = None;
                } else {
                    if at_top_level && impl_name_start.is_none() && !Self::is_punct(token, b'<') {
                        impl_name_start = Some(token.start);
                    }
                    if impl_name_start.is_some() {
                        impl_name_end = Some(token.end);
                    }
                }
            }
            self.track_header_delimiter(token, is_impl && !impl_where_seen);
            self.cursor.bump();
        }
    }

    fn scan_function_body(&mut self) -> usize {
        let open = self.cursor.peek(0);
        if !Self::is_punct(open, b'{') {
            return open.start;
        }
        self.cursor.bump();
        let saved_inner = self.inner_docs_allowed;
        self.inner_docs_allowed = false;
        let end = loop {
            let token = self.cursor.peek(0);
            if token.kind == TokenKind::Eof {
                self.result.diagnostics.push(Diagnostic {
                    range: TextRange::from_usize(open.start, token.end),
                    kind: DiagnosticKind::UnclosedDelimiter,
                });
                break token.end;
            }
            if Self::is_punct(token, b'}') {
                break self.cursor.bump().end;
            }
            if token.kind == TokenKind::DocComment {
                let comment = self.cursor.bump();
                self.handle_comment(comment);
                continue;
            }
            if token.kind == TokenKind::Comment {
                let comment = self.cursor.bump();
                self.extend_pending_doc(comment);
                continue;
            }
            if self.try_parse_item() {
                continue;
            }
            self.reset_pending_docs();
            let token = self.cursor.peek(0);
            if token.kind == TokenKind::Eof || Self::is_punct(token, b'}') {
                continue;
            }
            if Self::is_punct(token, b'{') {
                self.scan_function_body();
            } else if Self::is_punct(token, b'!') {
                self.cursor.bump();
                if Self::is_open(self.cursor.peek(0)) {
                    self.skip_balanced_group();
                }
            } else {
                self.cursor.bump();
            }
        };
        self.inner_docs_allowed = saved_inner;
        self.reset_pending_docs();
        end
    }

    fn trim_signature_end(&self, mut end: usize) -> usize {
        while end > 0 && self.source.as_bytes()[end - 1].is_ascii_whitespace() {
            end -= 1;
        }
        end
    }

    fn track_header_delimiter(&mut self, token: Token, track_angles: bool) {
        match token.kind {
            TokenKind::Punct(b'(') => self.delimiters.push(b')'),
            TokenKind::Punct(b'[') => self.delimiters.push(b']'),
            TokenKind::Punct(b'{') => self.delimiters.push(b'}'),
            TokenKind::Punct(b'<') if track_angles => self.delimiters.push(b'>'),
            TokenKind::Punct(close @ (b')' | b']' | b'}' | b'>'))
                if self.delimiters.last() == Some(&close) =>
            {
                self.delimiters.pop();
            }
            _ => {}
        }
    }

    fn track_group_delimiter(&mut self, token: Token) {
        match token.kind {
            TokenKind::Punct(b'(') => self.delimiters.push(b')'),
            TokenKind::Punct(b'[') => self.delimiters.push(b']'),
            TokenKind::Punct(b'{') => self.delimiters.push(b'}'),
            TokenKind::Punct(close @ (b')' | b']' | b'}'))
                if self.delimiters.last() == Some(&close) =>
            {
                self.delimiters.pop();
            }
            _ => {}
        }
    }

    fn skip_balanced_group(&mut self) -> usize {
        let open = self.cursor.peek(0);
        if !Self::is_open(open) {
            return open.start;
        }
        self.cursor.bump();
        let first = match open.kind {
            TokenKind::Punct(b'(') => b')',
            TokenKind::Punct(b'[') => b']',
            TokenKind::Punct(b'{') => b'}',
            _ => return open.end,
        };
        self.delimiters.clear();
        self.delimiters.push(first);
        while !self.delimiters.is_empty() {
            let token = self.cursor.peek(0);
            if token.kind == TokenKind::Eof {
                self.result.diagnostics.push(Diagnostic {
                    range: TextRange::from_usize(open.start, token.end),
                    kind: DiagnosticKind::UnclosedDelimiter,
                });
                return token.end;
            }
            self.track_group_delimiter(token);
            let close = self.delimiters.is_empty();
            let end = token.end;
            self.cursor.bump();
            if close {
                return end;
            }
        }
        open.end
    }

    const fn is_open(token: Token) -> bool {
        matches!(token.kind, TokenKind::Punct(b'(' | b'[' | b'{'))
    }

    fn is_punct(token: Token, punct: u8) -> bool {
        token.kind == TokenKind::Punct(punct)
    }

    fn is_text(&self, token: Token, text: &str) -> bool {
        self.token_text(token) == text
    }

    fn token_text(&self, token: Token) -> &str {
        self.source.get(token.start..token.end).unwrap_or("")
    }
}

fn is_outer_doc_comment(text: &str) -> bool {
    (text.starts_with("///") && !text.starts_with("////"))
        || (text.starts_with("/**") && !text.starts_with("/***"))
}

fn is_inner_doc_comment(text: &str) -> bool {
    text.starts_with("//!") || text.starts_with("/*!")
}

pub(super) fn parse(source: &str) -> ParseResult {
    RustParser::new(source).parse()
}
