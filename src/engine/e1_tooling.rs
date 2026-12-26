//! Frontend-backed token mapping and standard exactness cases for E1 model
//! grammars. Kept outside `grammar` so grammar internals never depend on
//! frontends (which in turn depend on grammar tables/bindings).

use crate::engine::frontend::Frontend;
use crate::engine::frontends::javascript::generated::GeneratedJsFrontend;
use crate::engine::grammar::e1_models::{
    E1Language, GLR_AMBIGUOUS_EXPR_SOURCE, GLR_DANGLING_ELSE_SOURCE, INVALID_TERMINAL,
    malformed_corpus, model_grammar, valid_corpus,
};
use crate::engine::grammar::lr::{TableAlgorithm, build_table};
use crate::engine::grammar::parse_grammar;
use crate::engine::grammar::runtime::contract::{ExactnessCase, verify_state_contract_case};
use crate::engine::grammar::runtime::{LrLimits, RuntimeToken};
use crate::engine::grammar::{Grammar, TerminalId};
use crate::engine::schema::TokenFlags;
use crate::span::Span;

#[derive(Clone, Copy)]
struct TerminalLookup<'a> {
    grammar: &'a Grammar,
}

impl<'a> TerminalLookup<'a> {
    fn id(&self, name: &str) -> TerminalId {
        self.grammar.terminal_id(name).unwrap_or(INVALID_TERMINAL)
    }
}

fn is_trivia(flags: TokenFlags) -> bool {
    flags.contains(TokenFlags::TRIVIA)
}

fn token_text(source: &str, span: Span) -> &str {
    source
        .get(span.start as usize..span.end as usize)
        .unwrap_or("")
}

/// Convert JavaScript source into the subset grammar terminal stream using the
/// existing canonical JS/TS scanner (trivia is skipped; unknown tokens map to
/// an explicit invalid terminal so the runtime rejects/reports them).
#[must_use]
pub fn map_js_tokens(grammar: &Grammar, source: &str) -> Vec<RuntimeToken> {
    let lookup = TerminalLookup { grammar };
    let lexed = GeneratedJsFrontend::new().tokenize(source);
    let mut out = Vec::new();
    for token in &lexed.tokens {
        if is_trivia(token.flags) || token.width() == 0 {
            continue;
        }
        let text = token_text(source, token.span);
        let terminal = match text {
            "var" => lookup.id("VAR"),
            "let" => lookup.id("LET"),
            "const" => lookup.id("CONST"),
            "function" => lookup.id("FUNCTION"),
            "return" => lookup.id("RETURN"),
            "del" => lookup.id("DEL"),
            "if" => lookup.id("IF"),
            "else" => lookup.id("ELSE"),
            "while" => lookup.id("WHILE"),
            "class" => lookup.id("CLASS"),
            "extends" => lookup.id("EXTENDS"),
            "new" => lookup.id("NEW"),
            "for" => lookup.id("FOR"),
            "do" => lookup.id("DO"),
            "break" => lookup.id("BREAK"),
            "continue" => lookup.id("CONTINUE"),
            "switch" => lookup.id("SWITCH"),
            "case" => lookup.id("CASE"),
            "default" => lookup.id("DEFAULT"),
            "throw" => lookup.id("THROW"),
            "try" => lookup.id("TRY"),
            "catch" => lookup.id("CATCH"),
            "finally" => lookup.id("FINALLY"),
            "typeof" => lookup.id("TYPEOF"),
            "void" => lookup.id("VOID"),
            "import" => lookup.id("IMPORT"),
            "export" => lookup.id("EXPORT"),
            "from" => lookup.id("FROM"),
            "as" => lookup.id("AS"),
            "of" => lookup.id("OF"),
            "in" => lookup.id("IN"),
            "instanceof" => lookup.id("INSTANCEOF"),
            "delete" => lookup.id("DELETE"),
            "yield" => lookup.id("YIELD"),
            "static" => lookup.id("STATIC"),
            "get" => lookup.id("GET"),
            "set" => lookup.id("SET"),
            "async" => lookup.id("ASYNC"),
            "await" => lookup.id("AWAIT"),
            "true" => lookup.id("TRUE"),
            "false" => lookup.id("FALSE"),
            "null" => lookup.id("NULL"),
            "this" => lookup.id("THIS"),
            "+" => lookup.id("PLUS"),
            "-" => lookup.id("MINUS"),
            "*" => lookup.id("STAR"),
            "/" => lookup.id("SLASH"),
            "%" => lookup.id("PERCENT"),
            "!" => lookup.id("BANG"),
            "=" => lookup.id("ASSIGN"),
            "+=" => lookup.id("PLUS_ASSIGN"),
            "-=" => lookup.id("MINUS_ASSIGN"),
            "*=" => lookup.id("STAR_ASSIGN"),
            "**" => lookup.id("STAR_STAR"),
            "**=" => lookup.id("STAR_STAR_ASSIGN"),
            "/=" => lookup.id("SLASH_ASSIGN"),
            "%=" => lookup.id("PERCENT_ASSIGN"),
            "&" => lookup.id("AMP"),
            "|" => lookup.id("PIPE"),
            "^" => lookup.id("CARET"),
            "~" => lookup.id("TILDE"),
            "<<" => lookup.id("SHIFT_LEFT"),
            ">>" => lookup.id("SHIFT_RIGHT"),
            ">>>" => lookup.id("UNSIGNED_SHIFT"),
            "&=" => lookup.id("AMP_ASSIGN"),
            "|=" => lookup.id("PIPE_ASSIGN"),
            "^=" => lookup.id("CARET_ASSIGN"),
            "<<=" => lookup.id("SHIFT_LEFT_ASSIGN"),
            ">>=" => lookup.id("SHIFT_RIGHT_ASSIGN"),
            ">>>=" => lookup.id("UNSIGNED_SHIFT_ASSIGN"),
            "&&=" => lookup.id("AND_ASSIGN"),
            "||=" => lookup.id("OR_ASSIGN"),
            "++" => lookup.id("INC"),
            "--" => lookup.id("DEC"),
            "?" => lookup.id("QUESTION"),
            "?." => lookup.id("QUESTION_DOT"),
            "??" => lookup.id("NULLISH"),
            "??=" => lookup.id("NULLISH_ASSIGN"),
            "=>" => lookup.id("ARROW"),
            "..." => lookup.id("ELLIPSIS"),
            "==" => lookup.id("EQ"),
            "!=" => lookup.id("NEQ"),
            "<" => lookup.id("LT"),
            ">" => lookup.id("GT"),
            "<=" => lookup.id("LE"),
            ">=" => lookup.id("GE"),
            "&&" => lookup.id("AND_AND"),
            "||" => lookup.id("OR_OR"),
            "(" => lookup.id("LPAREN"),
            ")" => lookup.id("RPAREN"),
            "{" => lookup.id("LBRACE"),
            "}" => lookup.id("RBRACE"),
            "[" => lookup.id("LBRACKET"),
            "]" => lookup.id("RBRACKET"),
            ";" => lookup.id("SEMI"),
            "," => lookup.id("COMMA"),
            "." => lookup.id("DOT"),
            ":" => lookup.id("COLON"),
            _ => {
                let kind = token.kind;
                // Token kind constants from the JS frontend: identifiers,
                // numbers and strings are mapped by their frontend kind.
                if kind == crate::engine::frontends::javascript::TOK_IDENT {
                    lookup.id("IDENT")
                } else if kind == crate::engine::frontends::javascript::TOK_NUMBER {
                    lookup.id("NUMBER")
                } else if kind == crate::engine::frontends::javascript::TOK_STRING {
                    lookup.id("STRING")
                } else if kind == crate::engine::frontends::javascript::TOK_TEMPLATE {
                    let text = token.text(source);
                    if text.starts_with('`') && text.ends_with("${") {
                        lookup.id("TEMPLATE_HEAD")
                    } else if text.starts_with('}') && text.ends_with("${") {
                        lookup.id("TEMPLATE_MIDDLE")
                    } else if text.starts_with('}') && text.ends_with('`') {
                        lookup.id("TEMPLATE_TAIL")
                    } else {
                        lookup.id("TEMPLATE")
                    }
                } else if kind == crate::engine::frontends::javascript::TOK_REGEX {
                    lookup.id("REGEX")
                } else {
                    INVALID_TERMINAL
                }
            }
        };
        out.push(RuntimeToken {
            terminal,
            span: token.span,
        });
    }
    out
}

/// Convert Python source into the subset grammar terminal stream using the
/// existing lossless Python lexer (INDENT/DEDENT/NEWLINE layout tokens plus
/// words, numbers, strings and punctuation).
#[must_use]
pub fn map_python_tokens(grammar: &Grammar, source: &str) -> Vec<RuntimeToken> {
    let lookup = TerminalLookup { grammar };
    let lexed = crate::engine::frontends::python::generated::frontend().tokenize(source);
    let mut out: Vec<RuntimeToken> = Vec::new();
    let mut indent_depth = 0i64;
    let newline_term = lookup.id("NEWLINE");
    for token in &lexed.tokens {
        if is_trivia(token.flags) {
            continue;
        }
        if token.kind == crate::engine::frontends::python::generated::layout_newline_token_kind() {
            if out.last().map(|value| value.terminal) != Some(newline_term) {
                out.push(RuntimeToken {
                    terminal: newline_term,
                    span: token.span,
                });
            }
            continue;
        }
        if token.kind == crate::engine::frontends::python::TOK_INDENT {
            if out.last().map(|value| value.terminal) != Some(newline_term) {
                out.push(RuntimeToken {
                    terminal: newline_term,
                    span: Span::new(token.span.start, token.span.start),
                });
            }
            out.push(RuntimeToken {
                terminal: lookup.id("INDENT"),
                span: token.span,
            });
            indent_depth += 1;
            continue;
        }
        if token.kind == crate::engine::frontends::python::TOK_DEDENT {
            let previous = out.last().map(|value| value.terminal);
            let indent_term = lookup.id("INDENT");
            let dedent_term = lookup.id("DEDENT");
            if !out.is_empty()
                && previous != Some(newline_term)
                && previous != Some(indent_term)
                && previous != Some(dedent_term)
            {
                out.push(RuntimeToken {
                    terminal: newline_term,
                    span: Span::new(token.span.start, token.span.start),
                });
            }
            out.push(RuntimeToken {
                terminal: dedent_term,
                span: token.span,
            });
            indent_depth = (indent_depth - 1).max(0);
            continue;
        }
        let line_break = token.flags.contains(TokenFlags::LINE_BREAK_BEFORE);
        let previous = out.last().map(|value| value.terminal);
        let indent_term = lookup.id("INDENT");
        let dedent_term = lookup.id("DEDENT");
        if line_break
            && !out.is_empty()
            && previous != Some(newline_term)
            && previous != Some(indent_term)
            && previous != Some(dedent_term)
        {
            out.push(RuntimeToken {
                terminal: newline_term,
                span: Span::new(token.span.start, token.span.start),
            });
        }
        let text = token_text(source, token.span);
        let terminal = match text {
            "def" => lookup.id("DEF"),
            "class" => lookup.id("CLASS"),
            "if" => lookup.id("IF"),
            "elif" => lookup.id("ELIF"),
            "else" => lookup.id("ELSE"),
            "while" => lookup.id("WHILE"),
            "for" => lookup.id("FOR"),
            "in" => lookup.id("IN"),
            "return" => lookup.id("RETURN"),
            "del" => lookup.id("DEL"),
            "pass" => lookup.id("PASS"),
            "break" => lookup.id("BREAK"),
            "continue" => lookup.id("CONTINUE"),
            "raise" => lookup.id("RAISE"),
            "assert" => lookup.id("ASSERT"),
            "with" => lookup.id("WITH"),
            "try" => lookup.id("TRY"),
            "except" => lookup.id("EXCEPT"),
            "finally" => lookup.id("FINALLY"),
            "as" => lookup.id("AS"),
            "is" => lookup.id("IS"),
            "import" => lookup.id("IMPORT"),
            "from" => lookup.id("FROM"),
            "True" => lookup.id("TRUE"),
            "False" => lookup.id("FALSE"),
            "None" => lookup.id("NONE"),
            "and" => lookup.id("AND"),
            "or" => lookup.id("OR"),
            "not" => lookup.id("NOT"),
            "lambda" => lookup.id("LAMBDA"),
            "async" => lookup.id("ASYNC"),
            "await" => lookup.id("AWAIT"),
            "global" => lookup.id("GLOBAL"),
            "nonlocal" => lookup.id("NONLOCAL"),
            "yield" => lookup.id("YIELD"),
            "type" => lookup.id("TYPE"),
            "match" => lookup.id("MATCH"),
            "case" => lookup.id("CASE"),
            "+" => lookup.id("PLUS"),
            "-" => lookup.id("MINUS"),
            "*" => lookup.id("STAR"),
            "/" => lookup.id("SLASH"),
            "//" => lookup.id("SLASH_SLASH"),
            "%" => lookup.id("PERCENT"),
            "**" => lookup.id("STAR_STAR"),
            "&" => lookup.id("AMP"),
            "|" => lookup.id("PIPE"),
            "^" => lookup.id("CARET"),
            "<<" => lookup.id("SHIFT_LEFT"),
            ">>" => lookup.id("SHIFT_RIGHT"),
            "~" => lookup.id("TILDE"),
            "@" => lookup.id("AT"),
            "==" => lookup.id("EQ"),
            "!=" => lookup.id("NEQ"),
            "<" => lookup.id("LT"),
            ">" => lookup.id("GT"),
            "<=" => lookup.id("LE"),
            ">=" => lookup.id("GE"),
            "(" => lookup.id("LPAREN"),
            ")" => lookup.id("RPAREN"),
            "[" => lookup.id("LBRACKET"),
            "]" => lookup.id("RBRACKET"),
            "{" => lookup.id("LBRACE"),
            "}" => lookup.id("RBRACE"),
            "," => lookup.id("COMMA"),
            ":" => lookup.id("COLON"),
            "." => lookup.id("DOT"),
            "=" => lookup.id("ASSIGN"),
            "+=" => lookup.id("PLUS_ASSIGN"),
            "-=" => lookup.id("MINUS_ASSIGN"),
            "*=" => lookup.id("STAR_ASSIGN"),
            "/=" => lookup.id("SLASH_ASSIGN"),
            "%=" => lookup.id("PERCENT_ASSIGN"),
            "//=" => lookup.id("SLASH_SLASH_ASSIGN"),
            "**=" => lookup.id("STAR_STAR_ASSIGN"),
            "&=" => lookup.id("AMP_ASSIGN"),
            "|=" => lookup.id("PIPE_ASSIGN"),
            "^=" => lookup.id("CARET_ASSIGN"),
            "<<=" => lookup.id("SHIFT_LEFT_ASSIGN"),
            ">>=" => lookup.id("SHIFT_RIGHT_ASSIGN"),
            "@=" => lookup.id("AT_ASSIGN"),
            ":=" => lookup.id("COLON_EQUAL"),
            "->" => lookup.id("ARROW"),
            ";" => lookup.id("SEMI"),
            "..." => lookup.id("ELLIPSIS"),
            _ => {
                if token.kind == crate::engine::frontends::python::TOK_IDENT {
                    lookup.id("IDENT")
                } else if token.kind == crate::engine::frontends::python::TOK_NUMBER {
                    lookup.id("NUMBER")
                } else if token.kind == crate::engine::frontends::python::TOK_STRING {
                    let text = token_text(source, token.span);
                    if text.starts_with('}') || text.starts_with(':') || text.starts_with('!') {
                        if text.ends_with('{') {
                            lookup.id("FSTRING_MIDDLE")
                        } else {
                            lookup.id("FSTRING_TAIL")
                        }
                    } else if let Some(quote) =
                        text.bytes().position(|byte| byte == b'\'' || byte == b'"')
                    {
                        let prefix = &text[..quote];
                        if prefix.bytes().any(|byte| byte == b'f' || byte == b'F')
                            && text.ends_with('{')
                        {
                            lookup.id("FSTRING_HEAD")
                        } else {
                            lookup.id("STRING")
                        }
                    } else {
                        lookup.id("STRING")
                    }
                } else {
                    INVALID_TERMINAL
                }
            }
        };
        out.push(RuntimeToken {
            terminal,
            span: token.span,
        });
    }
    let last = out.last().map(|value| value.terminal);
    let indent_term = lookup.id("INDENT");
    let dedent_term = lookup.id("DEDENT");
    if !out.is_empty()
        && last != Some(newline_term)
        && last != Some(indent_term)
        && last != Some(dedent_term)
    {
        out.push(RuntimeToken {
            terminal: newline_term,
            span: Span::new(source.len() as u32, source.len() as u32),
        });
    }
    for _ in 0..indent_depth {
        out.push(RuntimeToken {
            terminal: dedent_term,
            span: Span::new(source.len() as u32, source.len() as u32),
        });
    }
    out
}

#[must_use]
pub fn map_tokens(language: E1Language, grammar: &Grammar, source: &str) -> Vec<RuntimeToken> {
    match language {
        E1Language::JsSubset => map_js_tokens(grammar, source),
        E1Language::PythonSubset => map_python_tokens(grammar, source),
    }
}

/// Map a synthetic token text stream through the JS scanner for pathological
/// grammar tests whose terminals are named JS keywords/operators or numbers.
#[must_use]
pub fn map_tokens_for_tests(
    _language: E1Language,
    grammar: &Grammar,
    source: &str,
) -> Vec<RuntimeToken> {
    map_js_tokens(grammar, source)
}

#[must_use]
pub fn standard_exactness_cases() -> Vec<ExactnessCase> {
    let mut cases = Vec::new();
    for (language, units) in [
        (E1Language::JsSubset, 1usize),
        (E1Language::PythonSubset, 1usize),
    ] {
        let grammar = model_grammar(language);
        let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("model table");
        let source = valid_corpus(language, units);
        let tokens = map_tokens(language, &grammar, &source);
        let eof_pos = source.len() as u32;
        cases.push(ExactnessCase::new(
            format!("{}_valid_u{}", language.name(), units),
            table.clone(),
            tokens.clone(),
            eof_pos,
            LrLimits::default(),
        ));

        let empty_table = table.clone();
        cases.push(ExactnessCase::new(
            format!("{}_empty", language.name()),
            empty_table.clone(),
            Vec::new(),
            0,
            LrLimits::default(),
        ));

        let mut bad_terminal = tokens.clone();
        if let Some(token) = bad_terminal.get_mut(tokens.len() / 2) {
            token.terminal = table.terminal_count;
        }
        cases.push(ExactnessCase::new(
            format!("{}_invalid_terminal", language.name()),
            table.clone(),
            bad_terminal,
            eof_pos,
            LrLimits::default(),
        ));

        for (name, source) in malformed_corpus(language) {
            let tokens = map_tokens(language, &grammar, &source);
            let eof_pos = source.len() as u32;
            cases.push(ExactnessCase::new(
                format!("{}_malformed_{name}", language.name()),
                table.clone(),
                tokens.clone(),
                eof_pos,
                LrLimits::default(),
            ));
            cases.push(ExactnessCase::new(
                format!("{}_malformed_{name}_no_recovery", language.name()),
                table.clone(),
                tokens,
                eof_pos,
                LrLimits {
                    max_recovery_attempts: 0,
                    ..LrLimits::default()
                },
            ));
        }
        for (label, limits) in [
            (
                "max_steps_3",
                LrLimits {
                    max_steps: 3,
                    ..LrLimits::default()
                },
            ),
            (
                "max_stack_2",
                LrLimits {
                    max_stack_entries: 2,
                    ..LrLimits::default()
                },
            ),
            (
                "max_recovery_0",
                LrLimits {
                    max_recovery_attempts: 0,
                    ..LrLimits::default()
                },
            ),
        ] {
            cases.push(ExactnessCase::new(
                format!("{}_limits_{label}", language.name()),
                table.clone(),
                tokens.clone(),
                eof_pos,
                limits,
            ));
        }
    }

    let dangling = parse_grammar(GLR_DANGLING_ELSE_SOURCE).expect("dangling grammar");
    let dangling_table = build_table(&dangling, TableAlgorithm::Lalr1).expect("dangling table");
    for (name, source) in [
        ("deterministic", "if (x) a;\n"),
        ("ambiguous", "if (x) if (y) a; else b;\n"),
    ] {
        let tokens = map_tokens_for_tests(E1Language::JsSubset, &dangling, source);
        cases.push(ExactnessCase::new(
            format!("glr_dangling_{name}"),
            dangling_table.clone(),
            tokens,
            source.len() as u32,
            LrLimits::default(),
        ));
    }

    let ambiguous = parse_grammar(GLR_AMBIGUOUS_EXPR_SOURCE).expect("ambiguous grammar");
    let ambiguous_table = build_table(&ambiguous, TableAlgorithm::Lalr1).expect("ambiguous table");
    let source = "1 + 2 + 3;\n";
    let tokens = map_tokens_for_tests(E1Language::JsSubset, &ambiguous, source);
    cases.push(ExactnessCase::new(
        "glr_ambiguous",
        ambiguous_table.clone(),
        tokens.clone(),
        source.len() as u32,
        LrLimits::default(),
    ));
    cases.push(ExactnessCase::new(
        "glr_ambiguous_branch_cap",
        ambiguous_table,
        tokens,
        source.len() as u32,
        LrLimits {
            max_glr_branches: 1,
            ..LrLimits::default()
        },
    ));
    cases
}

/// Run the state contract checks over all standard cases.
pub fn verify_standard_state_contract() -> Result<(), String> {
    for case in &standard_exactness_cases() {
        verify_state_contract_case(case)?;
    }
    Ok(())
}
