//! Grammar-aware top-level item boundary scanning for generated JavaScript.
//!
//! The generated LR grammar keeps statement terminators explicit; parser-state
//! ASI supplies zero-width semicolons, while this scanner uses line breaks only
//! to find safe top-level item boundaries. Compound statements can end at a
//! closing brace (including `do ... while (...) ;`, `try ... catch ... finally`,
//! and `if ... else` chains) or contain nested blocks (for example arrow bodies
//! in variable declarations). A flat brace/semicolon heuristic splits those
//! items incorrectly, so this scanner follows statement structure and stops
//! right after the statement's final syntax token without consuming following
//! trivia.

use super::super::{TOK_IDENT, TOK_NUMBER, TOK_REGEX, TOK_STRING, TOK_TEMPLATE};
use crate::engine::lex::LosslessToken;
use crate::engine::schema::TokenFlags;

struct CutDetector<'a> {
    brace_contexts: Vec<bool>,
    function_parens: Vec<bool>,
    pending_class: bool,
    prev: Option<&'a str>,
    prev2: Option<&'a str>,
    last_closed_function_paren: bool,
    cut_depth: Option<i32>,
    cut_open: Option<usize>,
    cuts: Vec<(usize, usize)>,
}

impl<'a> CutDetector<'a> {
    fn new() -> Self {
        Self {
            brace_contexts: Vec::new(),
            function_parens: Vec::new(),
            pending_class: false,
            prev: None,
            prev2: None,
            last_closed_function_paren: false,
            cut_depth: None,
            cut_open: None,
            cuts: Vec::new(),
        }
    }

    fn observe(&mut self, index: usize, text: &'a str) {
        if let Some(depth) = self.cut_depth.as_mut() {
            if text == "{" {
                *depth += 1;
            } else if text == "}" {
                *depth -= 1;
                if *depth == 0 {
                    let open = self.cut_open.take().unwrap_or(index);
                    self.cuts.push((open + 1, index));
                    self.cut_depth = None;
                    self.function_parens.clear();
                    self.prev = Some("}");
                    self.prev2 = None;
                }
            }
            return;
        }
        let just_closed_function_paren = self.last_closed_function_paren;
        self.last_closed_function_paren = false;
        match text {
            "class" => self.pending_class = true,
            "(" => {
                let is_function = self.prev2 == Some("function")
                    && self.prev.is_some_and(|name| !name.is_empty());
                self.function_parens.push(is_function);
            }
            ")" => {
                self.last_closed_function_paren = self.function_parens.pop().unwrap_or(false);
            }
            "{" => {
                let function_header = self.prev == Some(")") && just_closed_function_paren;
                let class_method =
                    self.brace_contexts.last().copied() == Some(true) && self.prev == Some(")");
                if function_header || class_method {
                    self.cut_depth = Some(1);
                    self.cut_open = Some(index);
                    self.function_parens.clear();
                    return;
                }
                self.brace_contexts.push(self.pending_class);
                self.pending_class = false;
            }
            "}" => {
                self.brace_contexts.pop();
            }
            _ => {}
        }
        self.prev2 = self.prev;
        self.prev = Some(text);
    }
}

fn can_end_simple_statement(text: &str) -> bool {
    !matches!(
        text,
        "=" | "+="
            | "-="
            | "*="
            | "/="
            | "%="
            | "??="
            | "=>"
            | ","
            | "."
            | "?."
            | ":"
            | "?"
            | "+"
            | "-"
            | "*"
            | "/"
            | "%"
            | "&&"
            | "||"
            | "??"
            | "&"
            | "|"
            | "^"
            | "=="
            | "!="
            | "==="
            | "!=="
            | "<"
            | ">"
            | "<="
            | ">="
            | "in"
            | "instanceof"
            | "of"
            | "new"
            | "typeof"
            | "void"
            | "await"
            | "throw"
    )
}

fn starts_simple_statement(token: &LosslessToken, text: &str) -> bool {
    matches!(token.kind, TOK_IDENT | TOK_NUMBER | TOK_STRING | TOK_REGEX)
        || matches!(
            text,
            "var"
                | "let"
                | "const"
                | "function"
                | "class"
                | "import"
                | "export"
                | "if"
                | "while"
                | "for"
                | "do"
                | "switch"
                | "try"
                | "throw"
                | "return"
                | "break"
                | "continue"
                | "async"
                | "await"
                | "new"
                | "typeof"
                | "void"
                | "!"
                | "~"
                | "++"
                | "--"
                | "{"
        )
}

struct StatementScanner<'a> {
    source: &'a str,
    tokens: &'a [LosslessToken],
    pos: usize,
    end: usize,
    detector: CutDetector<'a>,
    collect_cuts: bool,
    template_depth: i32,
}

impl<'a> StatementScanner<'a> {
    fn new(source: &'a str, tokens: &'a [LosslessToken], start: usize, collect_cuts: bool) -> Self {
        Self {
            source,
            tokens,
            pos: start,
            end: start,
            detector: CutDetector::new(),
            collect_cuts,
            template_depth: 0,
        }
    }

    fn peek(&self) -> Option<(usize, &'a str)> {
        (self.pos..self.tokens.len()).find_map(|index| {
            let token = &self.tokens[index];
            (!token.is_trivia()).then(|| (index, token.text(self.source)))
        })
    }

    fn take(&mut self) -> Option<(usize, &'a str)> {
        let (index, text) = self.peek()?;
        let inside_template = self.template_depth > 0;
        let is_template = self.tokens[index].kind == TOK_TEMPLATE;
        if is_template {
            if text.starts_with('`') && text.ends_with("${") {
                self.template_depth += 1;
            } else if text.starts_with('}') && text.ends_with('`') {
                self.template_depth = (self.template_depth - 1).max(0);
            }
        }
        if self.collect_cuts && !inside_template && !is_template {
            self.detector.observe(index, text);
        }
        self.pos = index + 1;
        self.end = self.pos;
        Some((index, text))
    }

    fn take_structural(&mut self) -> Option<(usize, &'a str)> {
        let (index, text) = self.peek()?;
        let inside_template = self.template_depth > 0;
        let is_template = self.tokens[index].kind == TOK_TEMPLATE;
        self.take()?;
        let structural = !inside_template && !is_template;
        Some((index, if structural { text } else { "" }))
    }

    fn peek_is(&self, expected: &str) -> bool {
        self.peek().is_some_and(|(_, text)| text == expected)
    }

    fn skip_delimited(&mut self, open: &str, close: &str) {
        let mut depth = 0i32;
        while let Some((_, text)) = self.take() {
            if text == open {
                depth += 1;
            } else if text == close {
                depth -= 1;
                if depth == 0 {
                    return;
                }
            }
        }
    }

    fn skip_paren_group(&mut self) {
        if self.peek_is("(") {
            self.skip_delimited("(", ")");
        }
    }

    fn skip_bracket_group(&mut self) {
        if self.peek_is("[") {
            self.skip_delimited("[", "]");
        }
    }

    fn skip_block(&mut self) {
        if self.peek_is("{") {
            self.skip_delimited("{", "}");
        }
    }

    fn scan_statement(&mut self) -> bool {
        let Some((_, head)) = self.peek() else {
            return false;
        };
        match head {
            "{" => {
                self.skip_block();
                true
            }
            "function" | "class" => {
                self.take();
                while let Some((_, text)) = self.peek() {
                    match text {
                        "(" => self.skip_paren_group(),
                        "[" => self.skip_bracket_group(),
                        "{" => {
                            self.skip_block();
                            return true;
                        }
                        _ => {
                            self.take();
                        }
                    }
                }
                false
            }
            "if" => {
                self.take();
                self.skip_paren_group();
                self.scan_statement();
                if self.peek_is("else") {
                    self.take();
                    self.scan_statement();
                }
                true
            }
            "while" | "for" => {
                self.take();
                self.skip_paren_group();
                self.scan_statement();
                true
            }
            "do" => {
                self.take();
                self.scan_statement();
                if self.peek_is("while") {
                    self.take();
                    self.skip_paren_group();
                    if self.peek_is(";") {
                        self.take();
                    }
                }
                true
            }
            "switch" => {
                self.take();
                self.skip_paren_group();
                self.skip_block();
                true
            }
            "try" => {
                self.take();
                self.skip_block();
                while self.peek_is("catch") {
                    self.take();
                    self.skip_paren_group();
                    self.skip_block();
                }
                if self.peek_is("finally") {
                    self.take();
                    self.skip_block();
                }
                true
            }
            "import" => {
                // Import clauses can contain named-specifier braces followed
                // by `from "..."`; the item ends at its explicit semicolon or
                // before a line-broken top-level declaration.
                let mut previous_can_end = false;
                while let Some((index, text)) = self.peek() {
                    if previous_can_end
                        && self.tokens[index]
                            .flags
                            .contains(TokenFlags::LINE_BREAK_BEFORE)
                        && starts_simple_statement(&self.tokens[index], text)
                    {
                        return true;
                    }
                    let _ = self.take();
                    if text == ";" {
                        return true;
                    }
                    previous_can_end = can_end_simple_statement(text);
                }
                false
            }
            _ => self.scan_simple_statement(),
        }
    }

    fn scan_simple_statement(&mut self) -> bool {
        let mut parens = 0i32;
        let mut brackets = 0i32;
        let mut braces = 0i32;
        let mut previous_can_end = false;
        while let Some((index, text)) = self.peek() {
            if parens == 0
                && brackets == 0
                && braces == 0
                && previous_can_end
                && self.tokens[index]
                    .flags
                    .contains(TokenFlags::LINE_BREAK_BEFORE)
                && starts_simple_statement(&self.tokens[index], text)
            {
                return true;
            }
            let Some((_, text)) = self.take_structural() else {
                return true;
            };
            previous_can_end = can_end_simple_statement(text);
            match text {
                "(" => parens += 1,
                ")" => parens -= 1,
                "[" => brackets += 1,
                "]" => brackets -= 1,
                "{" => braces += 1,
                "}" => {
                    braces -= 1;
                    if parens == 0 && brackets == 0 && braces == 0 {
                        let next = self.peek().map(|(_, token)| token);
                        // Continue through an object literal/arrow body that is
                        // followed by its semicolon. A destructuring pattern is
                        // followed by `=` or another declarator comma, so it
                        // must not terminate the item at the pattern `}`.
                        if self.peek_is(";") || matches!(next, Some("=" | ",")) {
                            continue;
                        }
                        // Let the next loop iteration split only at a safe
                        // line-broken statement start; same-line tokens must
                        // stay in this item and be validated by the parser.
                    }
                }
                ";" if parens == 0 && brackets == 0 && braces == 0 => return true,
                _ => {}
            }
        }
        true
    }
}

pub(super) struct ItemStructure {
    pub(super) end: usize,
    pub(super) cuts: Vec<(usize, usize)>,
}

pub(super) fn scan_item_structure(
    source: &str,
    tokens: &[LosslessToken],
    start: usize,
    collect_cuts: bool,
) -> ItemStructure {
    let mut scanner = StatementScanner::new(source, tokens, start, collect_cuts);
    let Some((first, text)) = scanner.peek() else {
        return ItemStructure {
            end: tokens.len(),
            cuts: Vec::new(),
        };
    };
    let end = if matches!(text, ")" | "]" | "}") {
        first + 1
    } else if scanner.scan_statement() && scanner.end > start {
        scanner.end
    } else {
        tokens.len()
    };
    ItemStructure {
        end,
        cuts: scanner.detector.cuts,
    }
}

pub(super) fn raw_item_end_at(source: &str, tokens: &[LosslessToken], start: usize) -> usize {
    scan_item_structure(source, tokens, start, false).end
}

pub(super) fn cut_ranges(source: &str, tokens: &[LosslessToken]) -> Vec<(usize, usize)> {
    let mut detector = CutDetector::new();
    for (index, token) in tokens.iter().enumerate() {
        if token.is_trivia() {
            continue;
        }
        detector.observe(index, token.text(source));
    }
    detector.cuts
}
