use crate::lexer::cpp::{LineCache, preceding_doc_range};
use crate::lexer::{Cursor, Token, TokenKind, cpp::Lexer};
use crate::{Declaration, Diagnostic, DiagnosticKind, ParseResult, ScopeId, SymbolKind, TextRange};

mod templates;
use templates::{plain_equals, template_angle_close, template_angle_open};

struct Parser<'a> {
    source: &'a str,
    cursor: Cursor<Lexer<'a>>,
    result: ParseResult,
    scopes: Vec<ScopeId>,
    template_value_params: Vec<Token>,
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
            template_value_params: Vec::new(),
            last_end: 0,
            doc_lines: LineCache::default(),
        }
    }
    fn peek(&mut self, n: usize) -> Token {
        self.cursor.peek(n)
    }
    fn bump(&mut self) -> Token {
        let t = self.cursor.bump();
        self.last_end = t.end;
        t
    }
    fn is_punct(&mut self, b: u8) -> bool {
        self.peek(0).kind == TokenKind::Punct(b)
    }
    fn is_word(&mut self, w: &str) -> bool {
        let t = self.peek(0);
        t.kind == TokenKind::Identifier && t.text(self.source) == Some(w)
    }
    fn add(
        &mut self,
        kind: SymbolKind,
        name: Token,
        start: usize,
        signature_end: usize,
        end: usize,
        own_scope: bool,
    ) {
        let index = self.result.declarations.len() as u32;
        self.result.declarations.push(Declaration {
            kind,
            name: TextRange::from_usize(name.start, name.end),
            range: TextRange::from_usize(start, end),
            signature: TextRange::from_usize(start, signature_end),
            parent_scope: self.scopes.last().copied(),
            own_scope: own_scope.then_some(ScopeId(index)),
            documentation: preceding_doc_range(self.source, start, &mut self.doc_lines)
                .map(|(a, b)| TextRange::from_usize(a, b)),
        });
    }
    fn parse(mut self) -> ParseResult {
        self.items(false, None);
        self.result
    }
    fn items(&mut self, scoped: bool, class_name: Option<Token>) {
        let class_body = class_name.is_some();
        loop {
            let t = self.peek(0);
            if t.kind == TokenKind::Eof {
                if scoped {
                    self.unclosed(t)
                }
                return;
            }
            if self.is_punct(b'}') {
                self.bump();
                if scoped {
                    return;
                }
                continue;
            }
            if class_body
                && (self.is_word("public") || self.is_word("protected") || self.is_word("private"))
                && self.peek(1).kind == TokenKind::Punct(b':')
            {
                self.bump();
                self.bump();
                continue;
            }
            let before = t.start;
            self.item(class_name);
            if self.peek(0).start == before && self.peek(0).kind != TokenKind::Eof {
                self.bump();
            }
        }
    }
    fn unclosed(&mut self, t: Token) {
        self.result.diagnostics.push(Diagnostic {
            range: TextRange::from_usize(t.start, t.end),
            kind: DiagnosticKind::UnclosedDelimiter,
        })
    }
    fn item(&mut self, class_name: Option<Token>) {
        let template_params_len = self.template_value_params.len();
        self.item_inner(class_name);
        self.template_value_params.truncate(template_params_len);
    }
    fn item_inner(&mut self, class_name: Option<Token>) {
        let start = self.peek(0).start;
        loop {
            if self.is_word("template") {
                self.bump();
                if self.is_punct(b'<') {
                    self.skip_angles();
                }
                continue;
            }
            self.skip_attributes();
            if self.skip_alignas() {
                continue;
            }
            if self.is_word("inline") || self.is_word("export") {
                self.bump();
                continue;
            }
            if self.skip_macro_invocation(class_name) {
                return;
            }
            let token = self.peek(0);
            let token_text = token.text(self.source).unwrap_or("");
            let next_word = self.peek(1).text(self.source).unwrap_or("");
            let namespace_boundary =
                token_text.ends_with("_BEGIN_NAMESPACE") || token_text.ends_with("_END_NAMESPACE");
            let declaration_keyword = matches!(
                next_word,
                "namespace"
                    | "class"
                    | "struct"
                    | "union"
                    | "enum"
                    | "template"
                    | "using"
                    | "typedef"
                    | "inline"
                    | "export"
                    | "static"
                    | "constexpr"
                    | "consteval"
                    | "constinit"
                    | "auto"
                    | "void"
                    | "bool"
                    | "char"
                    | "char8_t"
                    | "char16_t"
                    | "char32_t"
                    | "double"
                    | "float"
                    | "int"
                    | "long"
                    | "short"
                    | "signed"
                    | "unsigned"
                    | "wchar_t"
                    | "static_assert"
            );
            if self.is_uppercase_export_macro(token)
                && token_text.contains('_')
                && self.peek(1).kind != TokenKind::Punct(b'(')
                && (namespace_boundary || declaration_keyword)
            {
                self.bump();
                continue;
            }
            break;
        }
        if self.is_word("extern")
            && self.peek(1).kind == TokenKind::Literal
            && self.peek(2).kind == TokenKind::Punct(b'{')
        {
            self.bump();
            self.bump();
            self.bump();
            self.items(true, class_name);
            return;
        }
        let keyword = self.peek(0);
        let word = keyword.text(self.source).unwrap_or("");
        if matches!(word, "namespace" | "class" | "struct" | "union" | "enum") {
            self.container(start, word);
            return;
        }
        if word == "using" {
            self.using(start);
            return;
        }
        if word == "typedef" {
            self.typedef(start);
            return;
        }
        if word == "static_assert" {
            self.skip_statement();
            return;
        }
        self.statement(start, class_name);
    }
    fn container(&mut self, start: usize, word: &str) {
        self.bump();
        if word == "enum" && (self.is_word("class") || self.is_word("struct")) {
            self.bump();
        }
        loop {
            self.skip_attributes();
            if self.skip_alignas() {
                continue;
            }
            if word != "namespace" && self.skip_macro_invocation(None) {
                continue;
            }
            break;
        }
        let mut name = None;
        // The frozen corpus uses uppercase export annotations (e.g. FMT_API)
        // before class names. Only skip one when a separate identifier follows.
        if word != "namespace" {
            loop {
                let candidate = self.peek(0);
                if candidate.kind != TokenKind::Identifier
                    || self.peek(1).kind != TokenKind::Identifier
                    || !self.is_uppercase_export_macro(candidate)
                {
                    break;
                }
                self.bump();
            }
        }
        if self.peek(0).kind == TokenKind::Identifier {
            name = Some(self.bump());
        }
        let mut header_end = self.last_end;
        while self.peek(0).kind != TokenKind::Eof && !self.is_punct(b'{') && !self.is_punct(b';') {
            header_end = self.bump().end;
        }
        let kind = match word {
            "namespace" => SymbolKind::Module,
            "enum" => SymbolKind::Enum,
            _ => SymbolKind::Class,
        };
        if self.is_punct(b'{') {
            let brace = self.bump();
            if word == "enum" {
                self.skip_body();
                let mut end = self.last_end;
                if self.is_punct(b';') {
                    end = self.bump().end;
                }
                if let Some(name) = name {
                    self.add(kind, name, start, header_end, end, false);
                }
                return;
            }
            if let Some(name) = name {
                let index = self.result.declarations.len() as u32;
                self.result.declarations.push(Declaration {
                    kind,
                    name: TextRange::from_usize(name.start, name.end),
                    range: TextRange::from_usize(start, brace.end),
                    signature: TextRange::from_usize(start, header_end),
                    parent_scope: self.scopes.last().copied(),
                    own_scope: Some(ScopeId(index)),
                    documentation: preceding_doc_range(self.source, start, &mut self.doc_lines)
                        .map(|(a, b)| TextRange::from_usize(a, b)),
                });
                self.scopes.push(ScopeId(index));
                let class_name = if matches!(word, "class" | "struct" | "union") {
                    Some(name)
                } else {
                    None
                };
                self.items(true, class_name);
                self.scopes.pop();
                let close = self.cursor_position();
                self.result.declarations[index as usize].range =
                    TextRange::from_usize(start, close);
            } else {
                let class_name = if matches!(word, "class" | "struct" | "union") {
                    name
                } else {
                    None
                };
                self.items(true, class_name)
            }
        } else {
            let delimiter = self.peek(0);
            if let Some(name) = name {
                self.add(kind, name, start, header_end, delimiter.end, false);
            }
            if self.is_punct(b';') {
                self.bump();
            }
        }
    }
    fn is_builtin_type(&self, token: Token) -> bool {
        matches!(
            token.text(self.source),
            Some(
                "bool"
                    | "char"
                    | "char8_t"
                    | "char16_t"
                    | "char32_t"
                    | "double"
                    | "float"
                    | "int"
                    | "long"
                    | "short"
                    | "signed"
                    | "unsigned"
                    | "void"
                    | "wchar_t"
            )
        )
    }
    fn starts_direct_initializer(&mut self) -> bool {
        let first = self.peek(1);
        if first.kind == TokenKind::Literal {
            return true;
        }
        match first.kind {
            TokenKind::Punct(b'[') => self.peek(2).kind != TokenKind::Punct(b'['),
            TokenKind::Punct(b'(' | b'&' | b'*' | b'+' | b'-' | b'!' | b'~') => true,
            TokenKind::Identifier => matches!(
                first.text(self.source),
                Some(
                    "new"
                        | "delete"
                        | "this"
                        | "nullptr"
                        | "true"
                        | "false"
                        | "reinterpret_cast"
                        | "static_cast"
                        | "dynamic_cast"
                        | "const_cast"
                        | "sizeof"
                        | "alignof"
                )
            ),
            _ => false,
        }
    }
    fn is_uppercase_export_macro(&self, token: Token) -> bool {
        token.text(self.source).is_some_and(|text| {
            text.bytes().any(|byte| byte.is_ascii_alphabetic())
                && text
                    .bytes()
                    .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
        })
    }
    fn cursor_position(&self) -> usize {
        self.last_end
    }
    fn skip_alignas(&mut self) -> bool {
        if !self.is_word("alignas") {
            return false;
        }
        self.bump();
        if self.is_punct(b'(') {
            self.bump();
            let mut depth = 1usize;
            while depth > 0 {
                let token = self.bump();
                match token.kind {
                    TokenKind::Eof => {
                        self.unclosed(token);
                        break;
                    }
                    TokenKind::Punct(b'(') => depth += 1,
                    TokenKind::Punct(b')') => depth -= 1,
                    _ => {}
                }
            }
        }
        true
    }
    fn skip_attributes(&mut self) {
        while self.is_punct(b'[') && self.peek(1).kind == TokenKind::Punct(b'[') {
            self.bump();
            self.bump();
            let mut depth = 2usize;
            while depth > 0 {
                let token = self.bump();
                match token.kind {
                    TokenKind::Eof => {
                        self.unclosed(token);
                        return;
                    }
                    TokenKind::Punct(b'[') => depth += 1,
                    TokenKind::Punct(b']') => depth = depth.saturating_sub(1),
                    _ => {}
                }
            }
        }
    }
    fn using(&mut self, start: usize) {
        self.bump();
        let name = self.peek(0);
        if name.kind != TokenKind::Identifier {
            self.skip_statement();
            return;
        }
        self.bump();
        if !self.is_punct(b'=') {
            self.skip_statement();
            return;
        }
        let mut signature_end = name.end;
        while self.peek(0).kind != TokenKind::Eof && !self.is_punct(b';') {
            signature_end = self.bump().end;
        }
        let delimiter = self.peek(0);
        self.add(
            SymbolKind::Alias,
            name,
            start,
            signature_end,
            delimiter.end,
            false,
        );
        if self.is_punct(b';') {
            self.bump();
        }
    }
    fn typedef(&mut self, start: usize) {
        self.bump();
        let mut name = None;
        let mut angle = 0;
        let mut braces = 0;
        let mut signature_end = self.last_end;
        while self.peek(0).kind != TokenKind::Eof && !(braces == 0 && self.is_punct(b';')) {
            let t = self.bump();
            signature_end = t.end;
            match t.kind {
                TokenKind::Punct(b'{') => braces += 1,
                TokenKind::Punct(b'}') => braces = (braces - 1).max(0),
                TokenKind::Punct(b'<') => angle += 1,
                TokenKind::Punct(b'>') => angle = (angle - 1).max(0),
                TokenKind::Identifier if angle == 0 => name = Some(t),
                _ => {}
            }
        }
        let delimiter = self.peek(0);
        if let Some(name) = name {
            self.add(
                SymbolKind::Alias,
                name,
                start,
                signature_end,
                delimiter.end,
                false,
            );
        }
        if self.is_punct(b';') {
            self.bump();
        }
    }
    fn skip_macro_invocation(&mut self, class_name: Option<Token>) -> bool {
        let name = self.peek(0);
        if name.kind != TokenKind::Identifier || self.peek(1).kind != TokenKind::Punct(b'(') {
            return false;
        }
        let text = name.text(self.source).unwrap_or("");
        let macro_like = text.starts_with("__") || self.is_uppercase_export_macro(name);
        let is_constructor =
            class_name.is_some_and(|class_name| class_name.text(self.source) == Some(text));
        if !macro_like || is_constructor {
            return false;
        }
        self.bump();
        self.bump();
        let mut depth = 1usize;
        while depth > 0 {
            let token = self.bump();
            match token.kind {
                TokenKind::Eof => {
                    self.unclosed(token);
                    break;
                }
                TokenKind::Punct(b'(') => depth += 1,
                TokenKind::Punct(b')') => depth -= 1,
                _ => {}
            }
        }
        if self.is_punct(b';') {
            self.bump();
        }
        true
    }
    fn statement(&mut self, start: usize, class_name: Option<Token>) {
        let mut name = None;
        let mut function = false;
        let mut paren = 0i32;
        let mut angle = 0i32;
        let mut last: Option<Token> = None;
        let mut previous: Option<Token> = None;
        let mut operator_name: Option<Token> = None;
        let mut has_top_level_assignment = false;
        let mut angle_name: Option<Token> = None;
        let mut closed_angle = false;
        loop {
            let t = self.peek(0);
            if angle == 0 && closed_angle && !matches!(t.kind, TokenKind::Punct(b'(')) {
                angle_name = None;
            }
            closed_angle = false;
            if t.kind == TokenKind::Eof {
                if paren > 0 {
                    self.unclosed(t)
                }
                return;
            }
            if paren == 0 && self.is_word("alignas") {
                self.skip_alignas();
                continue;
            }
            if paren == 0 && matches!(t.kind, TokenKind::Punct(b';' | b'{' | b'}')) {
                break;
            }
            match t.kind {
                TokenKind::Punct(b'(') if paren == 0 && (angle == 0 || operator_name.is_some()) => {
                    if name.is_none()
                        && let Some(operator) = operator_name
                    {
                        let call_operator = self.peek(1).kind == TokenKind::Punct(b')')
                            && self.peek(2).kind == TokenKind::Punct(b'(');
                        name = Some(Token {
                            kind: TokenKind::Identifier,
                            start: operator.start,
                            end: if call_operator {
                                self.peek(1).end
                            } else {
                                last.map_or(operator.end, |token| token.end)
                            },
                        });
                        function = true;
                    } else if name.is_none()
                        && !has_top_level_assignment
                        && last.is_some_and(|token| token.kind == TokenKind::Punct(b'>'))
                        && let Some(candidate) = angle_name.take()
                    {
                        name = Some(candidate);
                        function = true;
                    } else if name.is_none()
                        && !has_top_level_assignment
                        && !self.starts_direct_initializer()
                        && let Some(prev) = last.filter(|p: &Token| p.kind == TokenKind::Identifier)
                    {
                        let parenthesized_builtin = self.is_builtin_type(prev)
                            && self.peek(1).kind == TokenKind::Identifier
                            && self.peek(2).kind == TokenKind::Punct(b')')
                            && self.peek(3).kind == TokenKind::Punct(b'(');
                        let has_prefix = previous.is_some();
                        let candidate_name = prev.text(self.source).unwrap_or("");
                        let keyword = self.is_builtin_type(prev)
                            || matches!(
                                candidate_name,
                                "namespace"
                                    | "class"
                                    | "struct"
                                    | "union"
                                    | "enum"
                                    | "auto"
                                    | "decltype"
                                    | "typename"
                            );
                        let macro_or_attribute = self.is_uppercase_export_macro(prev)
                            || matches!(
                                candidate_name,
                                "__declspec" | "__attribute__" | "__attribute"
                            );
                        let constructor = class_name
                            .is_some_and(|class| class.text(self.source) == Some(candidate_name));
                        if parenthesized_builtin {
                            name = Some(self.peek(1));
                            function = true;
                        } else if !keyword
                            && (!macro_or_attribute || constructor)
                            && (has_prefix || constructor)
                        {
                            name = Some(match previous {
                                Some(prefix)
                                    if prefix.kind == TokenKind::Punct(b'~')
                                        && prefix.end == prev.start =>
                                {
                                    Token {
                                        kind: TokenKind::Identifier,
                                        start: prefix.start,
                                        end: prev.end,
                                    }
                                }
                                _ => prev,
                            });
                            function = true;
                        }
                    }
                    paren += 1
                }
                TokenKind::Punct(b'(') if paren == 0 => paren += 1,
                TokenKind::Punct(b'(') => paren += 1,
                TokenKind::Punct(b')') => paren = (paren - 1).max(0),
                TokenKind::Punct(b'<')
                    if !has_top_level_assignment
                        && template_angle_open(
                            t,
                            self.peek(1),
                            last,
                            paren,
                            last.is_some_and(|prev| self.is_template_value_parameter(prev)),
                        ) =>
                {
                    if angle == 0
                        && let Some(previous_name) =
                            last.filter(|token| token.kind == TokenKind::Identifier)
                    {
                        angle_name = Some(previous_name);
                    }
                    angle += 1
                }
                TokenKind::Punct(b'>')
                    if template_angle_close(t, self.peek(1), last, paren, angle) =>
                {
                    angle -= 1;
                    if angle == 0 {
                        closed_angle = true;
                    }
                }
                TokenKind::Punct(b'=')
                    if paren == 0
                        && operator_name.is_none()
                        && plain_equals(self.source, t, last, self.peek(1)) =>
                {
                    has_top_level_assignment = true
                }
                _ => {}
            }
            let member_access =
                last.is_some_and(|token| matches!(token.text(self.source), Some("." | "->")));
            if paren == 0
                && !has_top_level_assignment
                && !member_access
                && t.kind == TokenKind::Identifier
                && t.text(self.source) == Some("operator")
            {
                operator_name = Some(t);
            }
            previous = last;
            last = Some(self.bump());
        }
        let delimiter = self.peek(0);
        if let Some(name) = name.filter(|_| function) {
            if delimiter.kind == TokenKind::Punct(b'{') {
                let sig_end = last.map_or(start, |token| token.end);
                self.bump();
                self.skip_body();
                let end = self.last_end;
                self.add(SymbolKind::Function, name, start, sig_end, end, false);
                return;
            } else {
                let end = delimiter.end;
                self.add(
                    SymbolKind::Function,
                    name,
                    start,
                    last.map_or(start, |token| token.end),
                    end,
                    false,
                );
                self.bump();
                return;
            }
        }
        if delimiter.kind == TokenKind::Punct(b'{') {
            self.bump();
            self.skip_body()
        } else if delimiter.kind == TokenKind::Punct(b';') {
            self.bump();
        }
    }
    fn skip_body(&mut self) {
        let mut depth = 1usize;
        while depth > 0 {
            let t = self.bump();
            match t.kind {
                TokenKind::Eof => {
                    self.unclosed(t);
                    break;
                }
                TokenKind::Punct(b'{') => depth += 1,
                TokenKind::Punct(b'}') => depth -= 1,
                _ => {}
            }
        }
    }
    fn skip_statement(&mut self) {
        while self.peek(0).kind != TokenKind::Eof && !self.is_punct(b';') && !self.is_punct(b'{') {
            self.bump();
        }
        if self.is_punct(b';') {
            self.bump();
        } else if self.is_punct(b'{') {
            self.bump();
            self.skip_body();
        }
    }
}
pub(super) fn parse(source: &str) -> ParseResult {
    Parser::new(source).parse()
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
