use super::Parser;
use crate::lexer::{Token, TokenKind};

impl Parser<'_> {
    pub(super) fn collect_plain_declarators(&mut self) -> Vec<Token> {
        let mut names = Vec::new();
        let mut name = None;
        let mut last_identifier = None;
        let mut parens = 0usize;
        let mut brackets = 0usize;
        let mut seen_equals = false;
        let mut seen_colon = false;
        let mut declarator_group = false;
        let mut group_closed = false;
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                break;
            }
            if parens == 0 && brackets == 0 {
                if matches!(token.kind, TokenKind::Punct(b';' | b'{' | b'}')) {
                    break;
                }
                if token.kind == TokenKind::Punct(b',') {
                    if let Some(candidate) = name.or(last_identifier) {
                        names.push(candidate);
                    }
                    name = None;
                    last_identifier = None;
                    seen_equals = false;
                    seen_colon = false;
                    declarator_group = false;
                    group_closed = false;
                    self.bump();
                    continue;
                }
            }
            match token.kind {
                TokenKind::Punct(b'(') if parens == 0 && brackets == 0 => {
                    if matches!(self.peek(1).kind, TokenKind::Punct(b'*' | b'(')) {
                        declarator_group = true;
                    }
                    parens += 1;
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
                TokenKind::Punct(b'=') if parens == 0 && brackets == 0 => {
                    if self.peek(1).kind != TokenKind::Punct(b'=') {
                        seen_equals = true;
                    }
                }
                TokenKind::Punct(b':') if parens == 0 && brackets == 0 => seen_colon = true,
                TokenKind::Identifier => {
                    let text = self.text(token);
                    if !self.is_keyword(text)
                        && !seen_equals
                        && !seen_colon
                        && !group_closed
                        && ((parens == 0 && brackets == 0) || (declarator_group && parens == 1))
                    {
                        last_identifier = Some(token);
                        name = Some(token);
                    }
                }
                _ => {}
            }
            self.bump();
        }
        if let Some(candidate) = name.or(last_identifier) {
            names.push(candidate);
        }
        names
    }

    pub(super) fn collect_typedef_names(
        &mut self,
        _close_end: usize,
        _after_body: bool,
    ) -> Vec<Token> {
        self.collect_plain_declarators()
    }
}
