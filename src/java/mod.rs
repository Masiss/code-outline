use crate::SymbolKind;
use crate::lexer::{Cursor, Token, TokenKind, java::Lexer};
use crate::{Declaration, Diagnostic, DiagnosticKind, ParseResult, ScopeId, TextRange};

struct Parser<'a> {
    source: &'a str,
    cursor: Cursor<Lexer<'a>>,
    result: ParseResult,
    scopes: Vec<ScopeId>,
    pending_doc: Option<(usize, usize)>,
    last_end: usize,
    current_type: Option<String>,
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
            current_type: None,
        }
    }

    fn parse(mut self) -> ParseResult {
        self.items();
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

    fn unclosed(&mut self, start: usize, end: usize) {
        self.result.diagnostics.push(Diagnostic {
            range: TextRange::from_usize(start, end),
            kind: DiagnosticKind::UnclosedDelimiter,
        });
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
        let signature_end = self.trim_end(signature_end).min(end).max(start);
        self.result.declarations.push(Declaration {
            kind,
            name: TextRange::from_usize(name.start, name.end),
            range: TextRange::from_usize(start, end),
            signature: TextRange::from_usize(start, signature_end),
            parent_scope: self.scopes.last().copied(),
            own_scope: own_scope.then_some(ScopeId(index as u32)),
            documentation: self
                .pending_doc
                .take()
                .map(|(a, b)| TextRange::from_usize(a, b)),
        });
        index
    }

    fn items(&mut self) {
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                return;
            }
            if self.is_punct(b'}') {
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
            self.top_level();
            if self.peek(0).start == before && self.peek(0).kind != TokenKind::Eof {
                self.bump();
            }
        }
    }

    fn top_level(&mut self) {
        self.skip_annotations();
        let start = self.peek(0).start;
        if self.skip_modifiers() {
            self.skip_annotations();
        }
        if self.is_word("package") || self.is_word("import") {
            self.skip_statement();
            return;
        }
        let word = self.word_at(0).to_owned();
        match word.as_str() {
            "class" | "interface" | "enum" | "record" => self.type_decl(start, &word),
            "@" if self.word_at(1) == "interface" => {
                self.bump();
                self.bump();
                self.type_body(start, "interface", true);
            }
            _ => self.skip_statement(),
        }
    }

    fn skip_annotations(&mut self) {
        while self.is_punct(b'@') && self.word_at(1) != "interface" {
            self.bump();
            if self.peek(0).kind == TokenKind::Identifier {
                self.bump();
                while self.is_punct(b'.') {
                    self.bump();
                    if self.peek(0).kind == TokenKind::Identifier {
                        self.bump();
                    } else {
                        break;
                    }
                }
            }
            if self.is_punct(b'(') {
                self.skip_group(b'(', b')');
            }
        }
    }

    fn skip_modifiers(&mut self) -> bool {
        const MODIFIERS: &[&str] = &[
            "public",
            "private",
            "protected",
            "static",
            "final",
            "abstract",
            "synchronized",
            "native",
            "strictfp",
            "transient",
            "volatile",
            "default",
            "sealed",
        ];
        let mut any = false;
        loop {
            if self.take_trivia() {
                continue;
            }
            let token = self.peek(0);
            if token.kind == TokenKind::Identifier && MODIFIERS.contains(&self.text(token)) {
                self.bump();
                any = true;
            } else {
                break;
            }
        }
        any
    }

    fn type_decl(&mut self, start: usize, word: &str) {
        self.bump();
        self.type_body(start, word, false);
    }

    fn type_body(&mut self, start: usize, word: &str, _annotation: bool) {
        let name = if self.peek(0).kind == TokenKind::Identifier {
            Some(self.bump())
        } else {
            None
        };
        let kind = match word {
            "interface" => SymbolKind::Interface,
            "enum" => SymbolKind::Enum,
            _ => SymbolKind::Class,
        };
        let mut parens = 0usize;
        let mut brackets = 0usize;
        let mut sig_end = name.map_or(start, |name| name.end);
        let mut record_components: Vec<(Token, usize)> = Vec::new();
        let mut record_segment_start: Option<usize> = None;
        let mut record_segment_last: Option<Token> = None;
        let mut record_angles = 0usize;
        let delimiter = loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof
                || (parens == 0
                    && brackets == 0
                    && matches!(token.kind, TokenKind::Punct(b'{' | b';' | b'}')))
            {
                break token;
            }
            if word == "record" && parens >= 1 {
                match token.kind {
                    TokenKind::Punct(b'<') => record_angles += 1,
                    TokenKind::Punct(b'>') => record_angles = record_angles.saturating_sub(1),
                    TokenKind::Punct(b',')
                        if parens == 1 && brackets == 0 && record_angles == 0 =>
                    {
                        if let Some(last) = record_segment_last.take() {
                            let seg_start = record_segment_start.take().unwrap_or(last.start);
                            record_components.push((last, seg_start));
                        }
                    }
                    TokenKind::Punct(b')')
                        if parens == 1 && brackets == 0 && record_angles == 0 =>
                    {
                        if let Some(last) = record_segment_last.take() {
                            let seg_start = record_segment_start.take().unwrap_or(last.start);
                            record_components.push((last, seg_start));
                        }
                    }
                    TokenKind::Identifier if parens == 1 && brackets == 0 && record_angles == 0 => {
                        if record_segment_start.is_none() {
                            record_segment_start = Some(token.start);
                        }
                        record_segment_last = Some(token);
                    }
                    _ => {
                        if parens == 1
                            && brackets == 0
                            && record_angles == 0
                            && record_segment_start.is_none()
                            && !matches!(token.kind, TokenKind::Punct(b'('))
                        {
                            record_segment_start = Some(token.start);
                        }
                    }
                }
            }
            match token.kind {
                TokenKind::Punct(b'(') => parens += 1,
                TokenKind::Punct(b')') => parens = parens.saturating_sub(1),
                TokenKind::Punct(b'[') => brackets += 1,
                TokenKind::Punct(b']') => brackets = brackets.saturating_sub(1),
                TokenKind::Punct(b'<') if parens == 0 && brackets == 0 => {
                    self.skip_angles();
                    sig_end = self.last_end;
                    continue;
                }
                _ => {}
            }
            self.bump();
            sig_end = self.last_end;
        };
        let Some(name) = name else {
            if delimiter.kind == TokenKind::Punct(b'{') {
                self.skip_brace_body();
            }
            return;
        };
        if delimiter.kind == TokenKind::Punct(b'{') {
            self.bump();
            let index = self.add(kind, name, start, sig_end, self.last_end, true);
            let previous = self.current_type.replace(self.text(name).to_owned());
            self.scopes.push(ScopeId(index as u32));
            if word == "record" {
                for (component, component_start) in record_components {
                    self.add(
                        SymbolKind::Value,
                        component,
                        component_start,
                        component.end,
                        component.end,
                        false,
                    );
                }
            }
            let end = if kind == SymbolKind::Enum {
                self.enum_body()
            } else {
                self.type_members(kind == SymbolKind::Interface)
            };
            self.scopes.pop();
            self.current_type = previous;
            self.result.declarations[index].range = TextRange::from_usize(start, end);
        } else {
            let end = if delimiter.kind == TokenKind::Punct(b';') {
                self.bump().end
            } else {
                delimiter.end
            };
            self.add(kind, name, start, sig_end, end, false);
        }
    }

    fn enum_body(&mut self) -> usize {
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                self.unclosed(token.start, token.end);
                return token.end;
            }
            if self.is_punct(b'}') {
                return self.bump().end;
            }
            if self.take_trivia() {
                continue;
            }
            if self.is_punct(b';') {
                self.bump();
                break;
            }
            if self.is_punct(b',') {
                self.bump();
                continue;
            }
            self.skip_annotations();
            if self.peek(0).kind == TokenKind::Identifier {
                let name = self.bump();
                let mut end = name.end;
                if self.is_punct(b'(') {
                    end = self.skip_group(b'(', b')');
                }
                if self.is_punct(b'{') {
                    self.skip_brace_body();
                    end = self.last_end;
                }
                self.add(SymbolKind::Value, name, name.start, end, end, false);
            } else {
                self.skip_statement();
            }
        }
        self.type_members(false)
    }

    fn type_members(&mut self, _interface: bool) -> usize {
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                self.unclosed(token.start, token.end);
                return token.end;
            }
            if self.is_punct(b'}') {
                return self.bump().end;
            }
            if self.is_punct(b';') {
                self.bump();
                continue;
            }
            if self.take_trivia() {
                continue;
            }
            let before = token.start;
            self.member(SymbolKind::Class);
            if self.peek(0).start == before && self.peek(0).kind != TokenKind::Eof {
                self.bump();
            }
        }
    }

    fn member(&mut self, _enclosing_kind: SymbolKind) {
        self.skip_annotations();
        let start = self.peek(0).start;
        self.skip_modifiers();
        self.skip_annotations();
        if self.is_punct(b'{') {
            self.skip_brace_body();
            return;
        }
        if self.is_punct(b';') {
            self.bump();
            return;
        }
        let word = self.word_at(0).to_owned();
        if matches!(word.as_str(), "class" | "interface" | "enum" | "record") {
            self.type_decl(start, &word);
            return;
        }
        if self.is_punct(b'@') && self.word_at(1) == "interface" {
            self.bump();
            self.bump();
            self.type_body(start, "interface", true);
            return;
        }
        if self.is_word("static") && self.peek(1).kind == TokenKind::Punct(b'{') {
            self.bump();
            self.skip_brace_body();
            return;
        }
        if self.is_punct(b'<') {
            self.skip_angles();
        }
        self.member_declaration(start);
    }

    fn member_declaration(&mut self, start: usize) {
        let mut parens = 0usize;
        let mut brackets = 0usize;
        let mut braces = 0usize;
        let mut angles = 0usize;
        let mut seen_equals = false;
        let mut last_identifier = None;
        let mut method_name = None;
        let mut method_paren = false;
        let mut field_names: Vec<Token> = Vec::new();
        let mut segment_start = start;
        let mut segment_name = self.peek(0);
        let mut end = start;
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                if parens > 0 || brackets > 0 || braces > 0 {
                    self.unclosed(token.start, token.end);
                }
                return;
            }
            if token.kind == TokenKind::Identifier
                && !method_paren
                && parens == 0
                && brackets == 0
                && braces == 0
                && angles == 0
                && !seen_equals
                && !self.is_non_name_keyword(self.text(token))
            {
                last_identifier = Some(token);
            }
            if parens == 0 && brackets == 0 && braces == 0 && angles == 0 {
                if token.kind == TokenKind::Punct(b'(') && !seen_equals {
                    if let Some(prev) = last_identifier {
                        method_name = Some(prev);
                        method_paren = true;
                    }
                    parens += 1;
                    end = self.bump().end;
                    continue;
                }
                if token.kind == TokenKind::Punct(b'=')
                    && self.peek(1).kind != TokenKind::Punct(b'=')
                {
                    seen_equals = true;
                }
                if token.kind == TokenKind::Punct(b',') && !method_paren {
                    if let Some(name) =
                        self.field_candidate(segment_start, &mut segment_name, last_identifier)
                    {
                        field_names.push(name);
                    }
                    segment_start = token.end;
                    last_identifier = None;
                    end = self.bump().end;
                    continue;
                }
                if token.kind == TokenKind::Punct(b'{') && seen_equals {
                    self.skip_brace_body();
                    end = self.last_end;
                    continue;
                }
                if matches!(token.kind, TokenKind::Punct(b';' | b'{' | b'}')) {
                    break;
                }
            }
            match token.kind {
                TokenKind::Punct(b'(') => parens += 1,
                TokenKind::Punct(b')') => parens = parens.saturating_sub(1),
                TokenKind::Punct(b'[') => brackets += 1,
                TokenKind::Punct(b']') => brackets = brackets.saturating_sub(1),
                TokenKind::Punct(b'{') => braces += 1,
                TokenKind::Punct(b'}') => braces = braces.saturating_sub(1),
                TokenKind::Punct(b'<') if !seen_equals && braces == 0 => angles += 1,
                TokenKind::Punct(b'>') if !seen_equals && braces == 0 => {
                    angles = angles.saturating_sub(1)
                }
                _ => {}
            }
            end = self.bump().end;
        }
        let delimiter = self.peek(0);
        if method_paren {
            if let Some(name) = method_name {
                let final_sig = self.trim_end(end).max(name.end);
                let final_end = if delimiter.kind == TokenKind::Punct(b'{') {
                    self.skip_brace_body();
                    self.last_end
                } else if delimiter.kind == TokenKind::Punct(b';') {
                    self.bump().end
                } else {
                    end.max(name.end)
                };
                self.add(
                    SymbolKind::Function,
                    name,
                    start,
                    final_sig,
                    final_end,
                    false,
                );
            }
            return;
        }
        if let Some(name) = last_identifier
            && let Some(candidate) =
                self.field_candidate(segment_start, &mut segment_name, Some(name))
        {
            let _ = candidate;
        }
        let mut final_end = end;
        if delimiter.kind == TokenKind::Punct(b';') {
            final_end = self.bump().end;
        } else if delimiter.kind == TokenKind::Punct(b'{') {
            self.skip_brace_body();
            final_end = self.last_end;
        }
        let mut names = field_names;
        if let Some(candidate) =
            self.field_candidate(segment_start, &mut segment_name, last_identifier)
            && !names
                .iter()
                .any(|n| n.start == candidate.start && n.end == candidate.end)
        {
            names.push(candidate);
        }
        for name in names {
            let field_sig = self.find_field_sig_end(start, name);
            self.add(
                SymbolKind::Value,
                name,
                start,
                field_sig,
                final_end.max(name.end),
                false,
            );
        }
    }

    fn field_candidate(
        &self,
        _segment_start: usize,
        initial: &mut Token,
        last_identifier: Option<Token>,
    ) -> Option<Token> {
        if last_identifier.is_some_and(|token| token.start >= initial.start) {
            Some(last_identifier.unwrap())
        } else {
            None
        }
    }

    fn find_field_sig_end(&self, start: usize, name: Token) -> usize {
        name.end.max(start)
    }

    fn is_non_name_keyword(&self, text: &str) -> bool {
        matches!(
            text,
            "public"
                | "private"
                | "protected"
                | "static"
                | "final"
                | "abstract"
                | "synchronized"
                | "native"
                | "strictfp"
                | "transient"
                | "volatile"
                | "default"
                | "sealed"
                | "non"
                | "class"
                | "interface"
                | "enum"
                | "record"
                | "extends"
                | "implements"
                | "throws"
                | "return"
                | "new"
                | "void"
                | "boolean"
                | "byte"
                | "char"
                | "short"
                | "int"
                | "long"
                | "float"
                | "double"
                | "package"
                | "import"
        )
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

    fn skip_angles(&mut self) {
        if !self.is_punct(b'<') {
            return;
        }
        let open = self.bump();
        let mut depth = 1usize;
        while depth > 0 {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                self.unclosed(open.start, token.end);
                return;
            }
            self.bump();
            match token.kind {
                TokenKind::Punct(b'<') => depth += 1,
                TokenKind::Punct(b'>') => depth = depth.saturating_sub(1),
                _ => {}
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
        while self.peek(0).kind != TokenKind::Eof {
            let token = self.peek(0);
            if parens == 0 && brackets == 0 && braces == 0 {
                if token.kind == TokenKind::Punct(b';') {
                    self.bump();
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
                TokenKind::Punct(b'{') => braces += 1,
                TokenKind::Punct(b'}') => braces = braces.saturating_sub(1),
                _ => {}
            }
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
