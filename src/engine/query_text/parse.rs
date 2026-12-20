//! Parser and compiler for the textual S-expression query language.
//!
//! The grammar deliberately covers a useful, bounded subset of Tree-sitter
//! query syntax: named node/token patterns, field prefixes, string literal
//! token matches, wildcards, alternation, quantifiers, captures, and a small
//! set of dependency-free predicates. Unknown names and malformed syntax are
//! reported with source offsets instead of being silently ignored.

use super::{
    Atom, CompiledQuery, Elem, NodePattern, PredArg, Predicate, PredicateKind, Quantifier,
    QueryCompileError, TokenPattern,
};
use crate::engine::schema::LanguageSpec;

#[derive(Clone, Debug, Eq, PartialEq)]
enum Token {
    LParen,
    RParen,
    LBracket,
    RBracket,
    Colon,
    At(String),
    String(String),
    Ident(String),
    Predicate(String),
    Question,
    Star,
    Plus,
    Eof,
}

struct Lexer<'a> {
    source: &'a str,
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> Lexer<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            bytes: source.as_bytes(),
            offset: 0,
        }
    }

    fn skip_layout(&mut self) {
        loop {
            while self.offset < self.bytes.len()
                && self.source[self.offset..]
                    .chars()
                    .next()
                    .is_some_and(char::is_whitespace)
            {
                let ch = self.source[self.offset..].chars().next().unwrap();
                self.offset += ch.len_utf8();
            }
            if self.bytes.get(self.offset) == Some(&b';') {
                while self.offset < self.bytes.len() && self.bytes[self.offset] != b'\n' {
                    self.offset += 1;
                }
                continue;
            }
            break;
        }
    }

    fn next(&mut self) -> Result<(Token, usize), QueryCompileError> {
        self.skip_layout();
        let start = self.offset;
        let Some(&byte) = self.bytes.get(self.offset) else {
            return Ok((Token::Eof, start));
        };
        match byte {
            b'(' => {
                self.offset += 1;
                Ok((Token::LParen, start))
            }
            b')' => {
                self.offset += 1;
                Ok((Token::RParen, start))
            }
            b'[' => {
                self.offset += 1;
                Ok((Token::LBracket, start))
            }
            b']' => {
                self.offset += 1;
                Ok((Token::RBracket, start))
            }
            b':' => {
                self.offset += 1;
                Ok((Token::Colon, start))
            }
            b'?' => {
                self.offset += 1;
                Ok((Token::Question, start))
            }
            b'*' => {
                self.offset += 1;
                Ok((Token::Star, start))
            }
            b'+' => {
                self.offset += 1;
                Ok((Token::Plus, start))
            }
            b'@' => {
                self.offset += 1;
                let name = self.scan_name(start)?;
                Ok((Token::At(name), start))
            }
            b'#' => {
                self.offset += 1;
                let start_name = self.offset;
                while self.offset < self.bytes.len() && is_name_byte(self.bytes[self.offset]) {
                    self.offset += 1;
                }
                if self.offset == start_name {
                    return Err(QueryCompileError::at(
                        start,
                        "expected predicate name after '#'",
                    ));
                }
                let name_end = self.offset;
                if self.bytes.get(self.offset) == Some(&b'?') {
                    self.offset += 1;
                }
                Ok((
                    Token::Predicate(self.source[start_name..name_end].to_owned()),
                    start,
                ))
            }
            b'"' => {
                self.offset += 1;
                let mut out = String::new();
                let mut closed = false;
                while self.offset < self.bytes.len() {
                    let ch = self.source[self.offset..].chars().next().unwrap();
                    self.offset += ch.len_utf8();
                    match ch {
                        '"' => {
                            closed = true;
                            break;
                        }
                        '\\' => {
                            let Some(escaped) = self.source[self.offset..].chars().next() else {
                                return Err(QueryCompileError::at(
                                    self.offset,
                                    "unterminated string escape",
                                ));
                            };
                            self.offset += escaped.len_utf8();
                            match escaped {
                                'n' => out.push('\n'),
                                'r' => out.push('\r'),
                                't' => out.push('\t'),
                                '\\' => out.push('\\'),
                                '"' => out.push('"'),
                                '0' => out.push('\0'),
                                other => out.push(other),
                            }
                        }
                        other => out.push(other),
                    }
                }
                if !closed {
                    return Err(QueryCompileError::at(start, "unterminated string"));
                }
                Ok((Token::String(out), start))
            }
            _ if is_name_byte(byte) => {
                while self.offset < self.bytes.len() && is_name_byte(self.bytes[self.offset]) {
                    self.offset += 1;
                }
                Ok((
                    Token::Ident(self.source[start..self.offset].to_owned()),
                    start,
                ))
            }
            _ => Err(QueryCompileError::at(
                start,
                format!(
                    "unexpected character {:?} in query",
                    self.source[start..].chars().next().unwrap()
                ),
            )),
        }
    }

    fn scan_name(&mut self, start: usize) -> Result<String, QueryCompileError> {
        let name_start = self.offset;
        while self.offset < self.bytes.len() && is_name_byte(self.bytes[self.offset]) {
            self.offset += 1;
        }
        if self.offset == name_start {
            return Err(QueryCompileError::at(
                start,
                "expected capture name after '@'",
            ));
        }
        Ok(self.source[name_start..self.offset].to_owned())
    }
}

fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.')
}

struct Parser<'a> {
    lexer: Lexer<'a>,
    spec: &'a LanguageSpec,
    lookahead: Vec<(Token, usize)>,
}

impl<'a> Parser<'a> {
    fn new(spec: &'a LanguageSpec, source: &'a str) -> Self {
        Self {
            lexer: Lexer::new(source),
            spec,
            lookahead: Vec::new(),
        }
    }

    fn peek_n(&mut self, index: usize) -> Result<&Token, QueryCompileError> {
        while self.lookahead.len() <= index {
            let token = self.lexer.next()?;
            self.lookahead.push(token);
        }
        Ok(&self.lookahead[index].0)
    }

    fn peek(&mut self) -> Result<&Token, QueryCompileError> {
        self.peek_n(0)
    }

    fn peek_offset(&mut self) -> Result<usize, QueryCompileError> {
        self.peek_n(0)?;
        Ok(self.lookahead[0].1)
    }

    fn take(&mut self) -> Result<(Token, usize), QueryCompileError> {
        self.peek_n(0)?;
        Ok(self.lookahead.remove(0))
    }

    fn parse_query(mut self) -> Result<CompiledQuery, QueryCompileError> {
        let mut roots = Vec::new();
        while self.peek()? != &Token::Eof {
            let elem = self.parse_elem(true)?;
            roots.push(elem);
        }
        if roots.is_empty() {
            return Err(QueryCompileError::at(0, "query must contain a pattern"));
        }
        Ok(CompiledQuery { roots })
    }

    fn parse_elem(&mut self, top_level: bool) -> Result<Elem, QueryCompileError> {
        let field = self.parse_field_prefix()?;
        let atom = self.parse_atom()?;
        let mut captures = Vec::new();
        let mut quantifier = Quantifier::One;
        let mut has_quantifier = false;
        loop {
            match self.peek()? {
                Token::At(_) => {
                    let (Token::At(name), _) = self.take()? else {
                        unreachable!();
                    };
                    captures.push(name);
                }
                Token::Question | Token::Star | Token::Plus => {
                    let offset = self.peek_offset()?;
                    if has_quantifier {
                        return Err(QueryCompileError::at(
                            offset,
                            "multiple quantifiers on one pattern",
                        ));
                    }
                    let (token, _) = self.take()?;
                    quantifier = match token {
                        Token::Question => Quantifier::Optional,
                        Token::Star => Quantifier::ZeroOrMore,
                        Token::Plus => Quantifier::OneOrMore,
                        _ => unreachable!(),
                    };
                    has_quantifier = true;
                }
                _ => break,
            }
        }
        if top_level && quantifier != Quantifier::One {
            let offset = self.peek_offset()?;
            return Err(QueryCompileError::at(
                offset,
                "quantifiers are only valid on child patterns, not top-level roots",
            ));
        }
        Ok(Elem {
            field,
            captures,
            quantifier,
            atom,
        })
    }

    fn parse_field_prefix(&mut self) -> Result<Option<u16>, QueryCompileError> {
        let Token::Ident(_) = self.peek_n(0)?.clone() else {
            return Ok(None);
        };
        if self.peek_n(1)? != &Token::Colon {
            return Ok(None);
        }
        let offset = self.peek_offset()?;
        let (Token::Ident(name), _) = self.take()? else {
            unreachable!();
        };
        self.take()?; // colon
        let field = self
            .spec
            .fields
            .iter()
            .find(|field| field.name == name)
            .map(|field| field.id)
            .ok_or_else(|| QueryCompileError::at(offset, format!("unknown field '{name}'")))?;
        Ok(Some(field))
    }

    fn parse_atom(&mut self) -> Result<Atom, QueryCompileError> {
        let offset = self.peek_offset()?;
        match self.peek()?.clone() {
            Token::LParen => {
                self.take()?;
                // Predicate groups are only parsed in node bodies. A root
                // predicate list is not a matchable pattern.
                if matches!(self.peek()?, Token::Predicate(_)) {
                    return Err(QueryCompileError::at(
                        offset,
                        "predicates must be placed inside a node pattern",
                    ));
                }
                self.parse_node_after_lparen()
            }
            Token::LBracket => {
                self.take()?;
                let mut alternatives = Vec::new();
                while self.peek()? != &Token::RBracket {
                    if self.peek()? == &Token::Eof {
                        return Err(QueryCompileError::at(offset, "unclosed '[' group"));
                    }
                    let mut alt = self.parse_elem(false)?;
                    if alt.quantifier != Quantifier::One {
                        return Err(QueryCompileError::at(
                            offset,
                            "quantifiers are not supported inside alternation groups",
                        ));
                    }
                    alt.quantifier = Quantifier::One;
                    alternatives.push(alt);
                }
                self.take()?;
                if alternatives.is_empty() {
                    return Err(QueryCompileError::at(
                        offset,
                        "alternation group must not be empty",
                    ));
                }
                Ok(Atom::Alt(alternatives))
            }
            Token::Ident(name) => {
                self.take()?;
                if name == "_" {
                    return Ok(Atom::Any);
                }
                if let Some(kind) = self
                    .spec
                    .node_kinds
                    .iter()
                    .find(|kind| kind.name == name)
                    .map(|kind| kind.id)
                {
                    Ok(Atom::Node(NodePattern {
                        kind: Some(kind),
                        children: Vec::new(),
                        predicates: Vec::new(),
                    }))
                } else if let Some(kind) = self
                    .spec
                    .token_kinds
                    .iter()
                    .find(|kind| kind.name == name)
                    .map(|kind| kind.id)
                {
                    Ok(Atom::Token(TokenPattern { kind }))
                } else {
                    Err(QueryCompileError::at(
                        offset,
                        format!("unknown node or token kind '{name}'"),
                    ))
                }
            }
            Token::String(text) => {
                self.take()?;
                if text.is_empty() {
                    return Err(QueryCompileError::at(
                        offset,
                        "anonymous token text must not be empty",
                    ));
                }
                Ok(Atom::Text(text))
            }
            other => Err(QueryCompileError::at(
                offset,
                format!("expected pattern, found {other:?}"),
            )),
        }
    }

    fn parse_node_after_lparen(&mut self) -> Result<Atom, QueryCompileError> {
        let offset = self.peek_offset()?;
        let (name_token, _) = self.take()?;
        let Token::Ident(name) = name_token else {
            return Err(QueryCompileError::at(
                offset,
                "expected node name or '_' after '('",
            ));
        };
        let kind = if name == "_" {
            None
        } else if let Some(kind) = self
            .spec
            .node_kinds
            .iter()
            .find(|kind| kind.name == name)
            .map(|kind| kind.id)
        {
            Some(kind)
        } else {
            return Err(QueryCompileError::at(
                offset,
                format!("unknown node kind '{name}'"),
            ));
        };
        let mut children = Vec::new();
        let mut predicates = Vec::new();
        while self.peek()? != &Token::RParen {
            if self.peek()? == &Token::Eof {
                return Err(QueryCompileError::at(
                    offset,
                    "unclosed '(' on node pattern",
                ));
            }
            if self.peek()? == &Token::LParen && matches!(self.peek_n(1)?, Token::Predicate(_)) {
                self.take()?; // '('
                predicates.push(self.parse_predicate_body()?);
            } else {
                children.push(self.parse_elem(false)?);
            }
        }
        self.take()?; // ')'
        Ok(Atom::Node(NodePattern {
            kind,
            children,
            predicates,
        }))
    }

    fn parse_predicate_body(&mut self) -> Result<Predicate, QueryCompileError> {
        let offset = self.peek_offset()?;
        let (Token::Predicate(name), _) = self.take()? else {
            return Err(QueryCompileError::at(offset, "expected predicate"));
        };
        let kind = match name.as_str() {
            "eq" => PredicateKind::Eq,
            "not-eq" => PredicateKind::NotEq,
            "starts-with" => PredicateKind::StartsWith,
            "ends-with" => PredicateKind::EndsWith,
            "contains" => PredicateKind::Contains,
            "not-contains" => PredicateKind::NotContains,
            "any-of" => PredicateKind::AnyOf,
            _ => {
                return Err(QueryCompileError::at(
                    offset,
                    format!("unsupported predicate '#{name}'"),
                ));
            }
        };
        let mut args = Vec::new();
        while self.peek()? != &Token::RParen {
            let arg_offset = self.peek_offset()?;
            match self.take()? {
                (Token::At(name), _) => args.push(PredArg::Capture(name)),
                (Token::String(text), _) => args.push(PredArg::Text(text)),
                (other, _) => {
                    return Err(QueryCompileError::at(
                        arg_offset,
                        format!("predicate arguments must be captures or strings, found {other:?}"),
                    ));
                }
            }
        }
        self.take()?;
        validate_predicate_arity(kind, &args, offset)?;
        Ok(Predicate { kind, args })
    }
}

fn validate_predicate_arity(
    kind: PredicateKind,
    args: &[PredArg],
    offset: usize,
) -> Result<(), QueryCompileError> {
    let valid = match kind {
        PredicateKind::Eq | PredicateKind::NotEq => {
            args.len() == 2 && args.iter().any(|arg| matches!(arg, PredArg::Capture(_)))
        }
        PredicateKind::StartsWith
        | PredicateKind::EndsWith
        | PredicateKind::Contains
        | PredicateKind::NotContains => {
            args.len() == 2
                && matches!(args.first(), Some(PredArg::Capture(_)))
                && matches!(args.get(1), Some(PredArg::Text(_)))
        }
        PredicateKind::AnyOf => {
            args.len() >= 2
                && matches!(args.first(), Some(PredArg::Capture(_)))
                && args[1..].iter().all(|arg| matches!(arg, PredArg::Text(_)))
        }
    };
    if valid {
        Ok(())
    } else {
        Err(QueryCompileError::at(
            offset,
            format!("invalid arguments for #{kind:?} predicate"),
        ))
    }
}

pub fn compile(spec: &LanguageSpec, source: &str) -> Result<CompiledQuery, QueryCompileError> {
    Parser::new(spec, source).parse_query()
}
