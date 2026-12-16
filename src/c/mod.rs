use crate::SymbolKind;
use crate::lexer::cpp::{LineCache, preceding_doc_range};
use crate::lexer::{Cursor, Token, TokenKind, cpp::Lexer};
use crate::{Declaration, Diagnostic, DiagnosticKind, ParseResult, ScopeId, TextRange};

mod declarators;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Context {
    Top,
    Aggregate,
    Enum,
    Typedef,
}

struct Parser<'a> {
    source: &'a str,
    cursor: Cursor<Lexer<'a>>,
    result: ParseResult,
    scopes: Vec<ScopeId>,
    last_end: usize,
    doc_lines: LineCache,
}

impl<'a> Parser<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            cursor: Cursor::new(Lexer::new(source)),
            result: ParseResult::default(),
            scopes: Vec::new(),
            last_end: 0,
            doc_lines: LineCache::default(),
        }
    }

    fn parse(mut self) -> ParseResult {
        self.items(Context::Top);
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
        token.text(self.source).unwrap_or("")
    }

    fn word_at(&mut self, index: usize) -> &'a str {
        let source = self.source;
        let token = self.peek(index);
        token.text(source).unwrap_or("")
    }

    fn is_punct(&mut self, byte: u8) -> bool {
        self.peek(0).kind == TokenKind::Punct(byte)
    }

    fn is_word(&mut self, word: &str) -> bool {
        let token = self.peek(0);
        token.kind == TokenKind::Identifier && self.text(token) == word
    }

    fn unclosed(&mut self, start: usize, end: usize) {
        self.result.diagnostics.push(Diagnostic {
            range: TextRange::from_usize(start, end),
            kind: DiagnosticKind::UnclosedDelimiter,
        });
    }

    fn add(
        &mut self,
        kind: SymbolKind,
        name: Token,
        start: usize,
        signature_end: usize,
        end: usize,
        own_scope: bool,
    ) -> usize {
        let index = self.result.declarations.len();
        let end = end.max(start);
        let signature_end = signature_end.max(start).min(end);
        self.result.declarations.push(Declaration {
            kind,
            name: TextRange::from_usize(name.start, name.end),
            range: TextRange::from_usize(start, end),
            signature: TextRange::from_usize(start, signature_end),
            parent_scope: self.scopes.last().copied(),
            own_scope: own_scope.then_some(ScopeId(index as u32)),
            documentation: preceding_doc_range(self.source, start, &mut self.doc_lines)
                .map(|(a, b)| TextRange::from_usize(a, b)),
        });
        index
    }

    fn items(&mut self, context: Context) {
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                if context == Context::Aggregate {
                    self.unclosed(token.start, token.end);
                }
                return;
            }
            if self.is_punct(b'}') {
                self.bump();
                if context != Context::Top {
                    return;
                }
                continue;
            }
            if self.is_punct(b';') {
                self.bump();
                continue;
            }
            let before = token.start;
            match context {
                Context::Enum => self.enum_member(),
                Context::Aggregate | Context::Top | Context::Typedef => self.item(context),
            }
            if self.peek(0).start == before && self.peek(0).kind != TokenKind::Eof {
                self.bump();
            }
        }
    }

    fn item(&mut self, context: Context) {
        self.skip_prefix_attributes();
        let start = self.peek(0).start;
        if context == Context::Typedef {
            if self.is_word("struct") || self.is_word("union") || self.is_word("enum") {
                let word = self.word_at(0).to_owned();
                self.aggregate(start, &word, true, context);
            } else {
                self.declaration(start, Context::Typedef);
            }
            return;
        }
        if self.is_word("extern")
            && self.peek(1).kind == TokenKind::Literal
            && self.peek(2).kind == TokenKind::Punct(b'{')
        {
            self.bump();
            self.bump();
            self.bump();
            self.items(Context::Top);
            return;
        }
        if matches!(self.word_at(0), "typedef") {
            self.bump();
            self.items_in_typedef(start);
            return;
        }
        if matches!(self.word_at(0), "struct" | "union" | "enum") {
            let word = self.word_at(0).to_owned();
            self.aggregate(start, &word, false, context);
            return;
        }
        if self.is_word("_Static_assert")
            || self.is_word("static_assert")
            || self.is_word("asm")
            || self.is_word("__asm")
            || self.is_word("__asm__")
        {
            self.skip_statement();
            return;
        }
        if self.skip_macro_invocation() {
            self.skip_semicolon();
            return;
        }
        self.declaration(start, context);
    }

    fn items_in_typedef(&mut self, start: usize) {
        self.skip_prefix_attributes();
        if matches!(self.word_at(0), "struct" | "union" | "enum") {
            let word = self.word_at(0).to_owned();
            self.aggregate(start, &word, true, Context::Top);
        } else {
            self.declaration(start, Context::Typedef);
        }
    }

    fn skip_prefix_attributes(&mut self) {
        loop {
            if self.is_word("_Alignas") || self.is_word("alignas") {
                self.bump();
                if self.is_punct(b'(') {
                    self.skip_paren_group();
                }
                continue;
            }
            if matches!(
                self.word_at(0),
                "__attribute__" | "__attribute" | "__declspec"
            ) {
                self.bump();
                while self.is_punct(b'(') {
                    self.skip_paren_group();
                }
                continue;
            }
            if self.is_punct(b'[') && self.peek(1).kind == TokenKind::Punct(b'[') {
                self.bump();
                self.bump();
                let mut depth = 2usize;
                while depth > 0 {
                    let token = self.bump();
                    match token.kind {
                        TokenKind::Eof => {
                            self.unclosed(token.start, token.end);
                            return;
                        }
                        TokenKind::Punct(b'[') => depth += 1,
                        TokenKind::Punct(b']') => depth = depth.saturating_sub(1),
                        _ => {}
                    }
                }
                continue;
            }
            break;
        }
    }

    fn skip_paren_group(&mut self) {
        let open = self.peek(0);
        if open.kind != TokenKind::Punct(b'(') {
            return;
        }
        self.bump();
        let mut depth = 1usize;
        while depth > 0 {
            let token = self.bump();
            match token.kind {
                TokenKind::Eof => {
                    self.unclosed(open.start, token.end);
                    return;
                }
                TokenKind::Punct(b'(') => depth += 1,
                TokenKind::Punct(b')') => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
    }

    fn skip_statement(&mut self) {
        let mut parens = 0usize;
        let mut brackets = 0usize;
        while self.peek(0).kind != TokenKind::Eof {
            let token = self.peek(0);
            if parens == 0 && brackets == 0 {
                if token.kind == TokenKind::Punct(b';') {
                    self.bump();
                    return;
                }
                if token.kind == TokenKind::Punct(b'{') {
                    self.bump();
                    self.skip_brace_body();
                    return;
                }
                if token.kind == TokenKind::Punct(b'}') {
                    return;
                }
            }
            match token.kind {
                TokenKind::Punct(b'(') => parens += 1,
                TokenKind::Punct(b')') => parens = parens.saturating_sub(1),
                TokenKind::Punct(b'[') => brackets += 1,
                TokenKind::Punct(b']') => brackets = brackets.saturating_sub(1),
                _ => {}
            }
            self.bump();
        }
    }

    fn skip_semicolon(&mut self) {
        if self.is_punct(b';') {
            self.bump();
        }
    }

    fn skip_brace_body(&mut self) {
        let mut depth = 1usize;
        while depth > 0 {
            let token = self.bump();
            match token.kind {
                TokenKind::Eof => {
                    self.unclosed(token.start, token.end);
                    return;
                }
                TokenKind::Punct(b'{') => depth += 1,
                TokenKind::Punct(b'}') => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
    }

    fn is_keyword(&self, text: &str) -> bool {
        matches!(
            text,
            "auto"
                | "break"
                | "case"
                | "char"
                | "const"
                | "continue"
                | "default"
                | "do"
                | "double"
                | "else"
                | "enum"
                | "extern"
                | "float"
                | "for"
                | "goto"
                | "if"
                | "inline"
                | "int"
                | "long"
                | "register"
                | "restrict"
                | "return"
                | "short"
                | "signed"
                | "sizeof"
                | "static"
                | "struct"
                | "switch"
                | "typedef"
                | "union"
                | "unsigned"
                | "void"
                | "volatile"
                | "while"
                | "_Bool"
                | "_Complex"
                | "_Imaginary"
                | "_Atomic"
                | "_Noreturn"
                | "_Thread_local"
                | "_Static_assert"
                | "_Generic"
                | "_Alignas"
                | "_Alignof"
                | "typeof"
                | "__typeof__"
                | "__extension__"
                | "asm"
                | "__asm"
                | "__asm__"
                | "using"
        )
    }

    fn skip_macro_invocation(&mut self) -> bool {
        let token = self.peek(0);
        if token.kind != TokenKind::Identifier || self.peek(1).kind != TokenKind::Punct(b'(') {
            return false;
        }
        let text = self.text(token);
        let uppercase = text.starts_with("__")
            || (text.bytes().any(|b| b.is_ascii_alphabetic())
                && text
                    .bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_'));
        if !uppercase || self.is_keyword(text) {
            return false;
        }
        self.bump();
        self.skip_paren_group();
        true
    }

    fn aggregate(&mut self, start: usize, word: &str, typedef_ctx: bool, context: Context) {
        let kind = match word {
            "enum" => SymbolKind::Enum,
            _ => SymbolKind::Class,
        };
        self.bump();
        self.skip_prefix_attributes();
        let mut tag = None;
        let next = self.peek(0);
        if next.kind == TokenKind::Identifier && !self.is_keyword(self.text(next)) {
            tag = Some(self.bump());
        }
        if !self.is_punct(b'{') {
            if typedef_ctx {
                if let Some(tag) = tag {
                    let end = if self.is_punct(b';') {
                        self.bump().end
                    } else {
                        tag.end
                    };
                    self.add(kind, tag, start, tag.end, end, false);
                    if self.is_punct(b';') {
                        return;
                    }
                }
                self.declaration(start, Context::Typedef);
            } else if let Some(tag) = tag {
                let header_end = tag.end;
                if self.is_punct(b';') {
                    let end = self.bump().end;
                    self.add(kind, tag, start, header_end, end, false);
                } else {
                    self.declaration_with_tag(start, tag, kind, header_end, context);
                }
            } else {
                self.skip_statement();
            }
            return;
        }
        let open = self.bump();
        let index = self.result.declarations.len();
        let placeholder_name = tag.unwrap_or(open);
        let placeholder_kind = kind;
        let parent = self.scopes.last().copied();
        let placeholder = Declaration {
            kind: placeholder_kind,
            name: TextRange::from_usize(placeholder_name.start, placeholder_name.end),
            range: TextRange::from_usize(start, open.end),
            signature: TextRange::from_usize(start, open.start),
            parent_scope: parent,
            own_scope: Some(ScopeId(index as u32)),
            documentation: preceding_doc_range(self.source, start, &mut self.doc_lines)
                .map(|(a, b)| TextRange::from_usize(a, b)),
        };
        let keep_placeholder = tag.is_some() || typedef_ctx;
        if keep_placeholder {
            self.result.declarations.push(placeholder);
            self.scopes.push(ScopeId(index as u32));
        }
        if word == "enum" {
            self.items(Context::Enum);
        } else {
            self.items(Context::Aggregate);
        }
        if keep_placeholder {
            self.scopes.pop();
        }
        let close_end = self.last_end;
        self.skip_prefix_attributes();
        let mut final_name = tag;
        let mut trailing_aliases = Vec::new();
        if typedef_ctx {
            let names = self.collect_typedef_names(close_end, true);
            if let Some(first) = names.first().copied() {
                if final_name.is_none() {
                    final_name = Some(first);
                }
                let tag_text = final_name.map(|tag| self.text(tag));
                for alias in names {
                    if tag_text == Some(self.text(alias)) {
                        continue;
                    }
                    trailing_aliases.push(alias);
                }
            }
        } else if self.peek(0).kind == TokenKind::Identifier
            || self.is_punct(b'*')
            || self.is_punct(b'(')
        {
            let names = self.collect_plain_declarators();
            for name in names {
                trailing_aliases.push(name);
            }
        }
        let end = if self.is_punct(b';') {
            self.bump().end
        } else {
            self.last_end
        };
        if keep_placeholder {
            if let Some(name) = final_name {
                let declaration = &mut self.result.declarations[index];
                declaration.name = TextRange::from_usize(name.start, name.end);
                declaration.range = TextRange::from_usize(start, end);
                declaration.signature = TextRange::from_usize(start, close_end);
            }
            for alias in trailing_aliases {
                let parent = self.scopes.last().copied();
                let alias_index = self.result.declarations.len();
                self.result.declarations.push(Declaration {
                    kind: SymbolKind::Alias,
                    name: TextRange::from_usize(alias.start, alias.end),
                    range: TextRange::from_usize(start, end),
                    signature: TextRange::from_usize(start, alias.end),
                    parent_scope: parent,
                    own_scope: None,
                    documentation: None,
                });
                let _ = alias_index;
            }
        } else {
            for name in trailing_aliases {
                self.add(SymbolKind::Value, name, start, end, end, false);
            }
        }
    }

    fn declaration(&mut self, start: usize, context: Context) {
        let mut name = None;
        let mut last_identifier = None;
        let mut parens = 0usize;
        let mut brackets = 0usize;
        let mut seen_equals = false;
        let mut seen_colon = false;
        let mut declarator_group = false;
        let mut group_closed = false;
        let mut function_mode = false;
        let mut function_name = None;
        let mut signature_end = start;
        let mut segment_start = start;
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                if parens > 0 || brackets > 0 {
                    self.unclosed(token.start, token.end);
                }
                return;
            }
            if parens == 0 && brackets == 0 {
                if matches!(token.kind, TokenKind::Punct(b';' | b'{' | b'}')) {
                    break;
                }
                if token.kind == TokenKind::Punct(b',') {
                    let end = token.start;
                    self.finish_declarator(
                        context,
                        name.or(last_identifier),
                        start,
                        segment_start,
                        end,
                    );
                    name = None;
                    last_identifier = None;
                    seen_equals = false;
                    seen_colon = false;
                    declarator_group = false;
                    group_closed = false;
                    segment_start = token.end;
                    self.bump();
                    continue;
                }
            }
            match token.kind {
                TokenKind::Punct(b'(') if parens == 0 && brackets == 0 => {
                    let group_next = self.peek(1).kind;
                    let prev_ident = last_identifier;
                    if group_next == TokenKind::Punct(b'*') || group_next == TokenKind::Punct(b'(')
                    {
                        declarator_group = true;
                        parens += 1;
                    } else if !seen_equals
                        && !function_mode
                        && !group_closed
                        && let Some(prev) = prev_ident
                        && prev.kind == TokenKind::Identifier
                        && !self.is_keyword(self.text(prev))
                    {
                        function_mode = true;
                        function_name = Some(prev);
                        parens += 1;
                    } else {
                        parens += 1;
                    }
                }
                TokenKind::Punct(b'(') => parens += 1,
                TokenKind::Punct(b')') => {
                    parens = parens.saturating_sub(1);
                    if parens == 0 && declarator_group {
                        declarator_group = false;
                        group_closed = true;
                    }
                }
                TokenKind::Punct(b'[') => brackets += 1,
                TokenKind::Punct(b']') => brackets = brackets.saturating_sub(1),
                TokenKind::Punct(b'=') if parens == 0 && brackets == 0 && !function_mode => {
                    if self.peek(1).kind != TokenKind::Punct(b'=') {
                        seen_equals = true;
                    }
                }
                TokenKind::Punct(b':') if parens == 0 && brackets == 0 && !function_mode => {
                    seen_colon = true;
                }
                TokenKind::Identifier => {
                    let text = self.text(token);
                    if !self.is_keyword(text)
                        && ((parens == 0 && brackets == 0 && !function_mode)
                            || (declarator_group && parens == 1))
                        && !seen_equals
                        && !seen_colon
                        && !group_closed
                    {
                        last_identifier = Some(token);
                        name = Some(token);
                    }
                }
                _ => {}
            }
            let bumped = self.bump();
            signature_end = bumped.end;
        }
        let delimiter = self.peek(0);
        if function_mode {
            if let Some(name) = function_name {
                let mut sig_end = self.last_end;
                let mut end = delimiter.end;
                if delimiter.kind == TokenKind::Punct(b'{') {
                    sig_end = self.last_end;
                    self.bump();
                    self.skip_brace_body();
                    end = self.last_end;
                } else if delimiter.kind == TokenKind::Punct(b';') {
                    self.bump();
                }
                if sig_end < name.end {
                    sig_end = name.end;
                }
                self.add(SymbolKind::Function, name, start, sig_end, end, false);
            } else {
                self.skip_statement();
            }
            return;
        }
        self.finish_declarator(
            context,
            name.or(last_identifier),
            start,
            segment_start,
            signature_end,
        );
        if delimiter.kind == TokenKind::Punct(b'{') {
            self.bump();
            self.skip_brace_body();
        } else if delimiter.kind == TokenKind::Punct(b';') {
            self.bump();
        }
    }

    fn declaration_with_tag(
        &mut self,
        start: usize,
        tag: Token,
        kind: SymbolKind,
        header_end: usize,
        context: Context,
    ) {
        let _ = (tag, kind, header_end);
        self.declaration(start, context);
    }

    fn finish_declarator(
        &mut self,
        context: Context,
        name: Option<Token>,
        start: usize,
        segment_start: usize,
        end: usize,
    ) {
        let Some(name) = name else { return };
        if name.end <= name.start {
            return;
        }
        let (kind, own_scope) = match context {
            Context::Typedef => (SymbolKind::Alias, false),
            Context::Aggregate => (SymbolKind::Value, false),
            Context::Top | Context::Enum => (SymbolKind::Value, false),
        };
        let seg = segment_start.max(start);
        self.add(
            kind,
            name,
            start,
            end.max(seg),
            end.max(name.end),
            own_scope,
        );
    }

    fn enum_member(&mut self) {
        self.skip_prefix_attributes();
        let token = self.peek(0);
        if token.kind != TokenKind::Identifier {
            self.skip_until_enum_separator();
            return;
        }
        let name = self.bump();
        let mut end = name.end;
        let mut parens = 0usize;
        let mut brackets = 0usize;
        loop {
            let next = self.peek(0);
            if next.kind == TokenKind::Eof
                || (parens == 0
                    && brackets == 0
                    && (next.kind == TokenKind::Punct(b',') || next.kind == TokenKind::Punct(b'}')))
            {
                break;
            }
            match next.kind {
                TokenKind::Punct(b'(') => parens += 1,
                TokenKind::Punct(b')') => parens = parens.saturating_sub(1),
                TokenKind::Punct(b'[') => brackets += 1,
                TokenKind::Punct(b']') => brackets = brackets.saturating_sub(1),
                _ => {}
            }
            end = self.bump().end;
        }
        self.add(SymbolKind::Value, name, name.start, end, end, false);
        if self.is_punct(b',') {
            self.bump();
        }
    }

    fn skip_until_enum_separator(&mut self) {
        let mut parens = 0usize;
        while self.peek(0).kind != TokenKind::Eof {
            let token = self.peek(0);
            if parens == 0 && matches!(token.kind, TokenKind::Punct(b',' | b'}' | b';')) {
                break;
            }
            match token.kind {
                TokenKind::Punct(b'(') => parens += 1,
                TokenKind::Punct(b')') => parens = parens.saturating_sub(1),
                _ => {}
            }
            self.bump();
        }
        if self.is_punct(b',') {
            self.bump();
        }
    }
}

pub(super) fn parse(source: &str) -> ParseResult {
    Parser::new(source).parse()
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
