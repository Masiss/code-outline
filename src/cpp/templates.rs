use super::{Parser, Token, TokenKind};

impl Parser<'_> {
    pub(super) fn skip_angles(&mut self) {
        let mut depth = 0i32;
        let mut paren = 0i32;
        let mut previous: Option<Token> = None;
        let mut first_ident = None;
        let mut last_ident = None;
        let mut qualified_type = false;
        let mut default_started = false;

        while self.peek(0).kind != TokenKind::Eof {
            let token = self.peek(0);
            let next = self.peek(1);
            let outer_close =
                template_angle_close(token, next, previous, paren, depth) && depth == 1;
            let parameter_comma = depth == 1 && paren == 0 && token.kind == TokenKind::Punct(b',');
            if outer_close || parameter_comma {
                self.collect_template_value_param(first_ident, last_ident, qualified_type);
                first_ident = None;
                last_ident = None;
                qualified_type = false;
                default_started = false;
            } else if depth == 1 && paren == 0 {
                if token.kind == TokenKind::Punct(b'=')
                    && plain_equals(self.source, token, previous, next)
                {
                    default_started = true;
                }
                if token.kind == TokenKind::Punct(b':') {
                    qualified_type = true;
                }
                if !default_started && token.kind == TokenKind::Identifier {
                    first_ident.get_or_insert(token);
                    last_ident = Some(token);
                }
            }

            let value_parameter =
                previous.is_some_and(|prev| self.is_template_value_parameter(prev));
            if template_angle_open(token, next, previous, paren, value_parameter) {
                depth += 1;
            } else if template_angle_close(token, next, previous, paren, depth) {
                depth -= 1;
            }
            match token.kind {
                TokenKind::Punct(b'(') => paren += 1,
                TokenKind::Punct(b')') => paren = (paren - 1).max(0),
                _ => {}
            }
            previous = Some(self.bump());
            if depth <= 0 {
                break;
            }
        }
    }
    fn collect_template_value_param(
        &mut self,
        first: Option<Token>,
        last: Option<Token>,
        qualified_type: bool,
    ) {
        let (Some(first), Some(last)) = (first, last) else {
            return;
        };
        let first_text = first.text(self.source).unwrap_or("");
        let builtin_type = matches!(
            first_text,
            "auto"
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
        );
        if first.start != last.start
            && !matches!(first_text, "class" | "typename" | "template")
            && (builtin_type || qualified_type)
        {
            self.template_value_params.push(last);
        }
    }
    pub(super) fn is_template_value_parameter(&self, token: Token) -> bool {
        let Some(name) = token.text(self.source) else {
            return false;
        };
        self.template_value_params
            .iter()
            .any(|param| param.text(self.source) == Some(name))
    }
}

pub(super) fn template_angle_open(
    token: Token,
    next: Token,
    previous: Option<Token>,
    paren: i32,
    value_parameter: bool,
) -> bool {
    token.kind == TokenKind::Punct(b'<')
        && paren == 0
        && !value_parameter
        && !(token.end == next.start && matches!(next.kind, TokenKind::Punct(b'=' | b'<')))
        && !previous
            .is_some_and(|prev| prev.kind == TokenKind::Punct(b'<') && prev.end == token.start)
}

pub(super) fn template_angle_close(
    token: Token,
    next: Token,
    previous: Option<Token>,
    paren: i32,
    depth: i32,
) -> bool {
    token.kind == TokenKind::Punct(b'>')
        && paren == 0
        && depth > 0
        && !(token.end == next.start && next.kind == TokenKind::Punct(b'='))
        && !previous
            .is_some_and(|prev| prev.kind == TokenKind::Punct(b'=') && prev.end == token.start)
}

pub(super) fn plain_equals(
    source: &str,
    token: Token,
    previous: Option<Token>,
    next: Token,
) -> bool {
    let operator_chars = b"=!<>+-*/%&|^";
    token.kind == TokenKind::Punct(b'=')
        && !(token.end == next.start && next.kind == TokenKind::Punct(b'='))
        && !previous.is_some_and(|prev| {
            prev.end == token.start
                && source
                    .as_bytes()
                    .get(prev.start..prev.end)
                    .and_then(|bytes| bytes.last())
                    .is_some_and(|byte| operator_chars.contains(byte))
        })
}
