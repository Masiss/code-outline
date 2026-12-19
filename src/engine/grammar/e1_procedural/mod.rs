//! Hand-written recursive-descent/Pratt comparators for the same JS and
//! Python subset grammars. They are used only by the dev-only E1 benchmark and
//! recovery comparison so both backends receive identical terminal streams.

mod rules;
use rules::{is_js_sync, is_py_sync, js_binary_bp, py_binary_bp};

use super::Grammar;
use super::e1_models::E1Language;
use super::runtime::{LrDiagnostic, LrDiagnosticKind, LrLimits, LrStatus, RuntimeToken};
use crate::span::Span;

const ABSENT: u16 = 65_000;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProceduralOutcome {
    pub status: LrStatus,
    pub diagnostics: Vec<LrDiagnostic>,
    pub steps: u64,
    pub nodes: u64,
    pub skipped_tokens: u64,
    pub skipped_bytes: u64,
    pub recovery_attempts: u64,
}

#[derive(Clone, Copy)]
struct Terms {
    ident: u16,
    number: u16,
    string: u16,
    template: u16,
    template_head: u16,
    template_middle: u16,
    template_tail: u16,
    fstring_head: u16,
    fstring_middle: u16,
    fstring_tail: u16,
    regex: u16,
    true_: u16,
    false_: u16,
    null: u16,
    none: u16,
    this: u16,
    var: u16,
    let_: u16,
    const_: u16,
    function: u16,
    return_: u16,
    if_: u16,
    else_: u16,
    elif_: u16,
    while_: u16,
    for_: u16,
    in_: u16,
    class: u16,
    extends: u16,
    new: u16,
    pass: u16,
    import: u16,
    export_: u16,
    from: u16,
    of_: u16,
    async_: u16,
    await_: u16,
    ellipsis: u16,
    def: u16,
    lparen: u16,
    rparen: u16,
    lbrace: u16,
    rbrace: u16,
    lbracket: u16,
    rbracket: u16,
    semi: u16,
    comma: u16,
    dot: u16,
    colon: u16,
    assign: u16,
    plus: u16,
    minus: u16,
    star: u16,
    slash: u16,
    percent: u16,
    bang: u16,
    not: u16,
    eq: u16,
    neq: u16,
    lt: u16,
    gt: u16,
    le: u16,
    ge: u16,
    and_and: u16,
    or_or: u16,
    and: u16,
    or: u16,
    newline: u16,
    indent: u16,
    dedent: u16,
    do_: u16,
    break_: u16,
    continue_: u16,
    switch_: u16,
    case_: u16,
    default_: u16,
    throw_: u16,
    try_: u16,
    catch_: u16,
    finally_: u16,
    typeof_: u16,
    void_: u16,
    question: u16,
    arrow: u16,
    plus_assign: u16,
    minus_assign: u16,
    star_assign: u16,
    slash_assign: u16,
    percent_assign: u16,
    inc: u16,
    dec: u16,
    raise_: u16,
    assert_: u16,
    with_: u16,
    except_: u16,
    as_: u16,
    is_: u16,
    slash_slash: u16,
    star_star: u16,
    amp: u16,
    pipe: u16,
    caret: u16,
    shift_left: u16,
    shift_right: u16,
    tilde: u16,
    at: u16,
    slash_slash_assign: u16,
    star_star_assign: u16,
    amp_assign: u16,
    pipe_assign: u16,
    caret_assign: u16,
    shift_left_assign: u16,
    shift_right_assign: u16,
    at_assign: u16,
    lambda: u16,
    global_: u16,
    nonlocal_: u16,
    yield_: u16,
    type_: u16,
}

impl Terms {
    fn from_grammar(grammar: &Grammar) -> Self {
        let t = |name: &str| grammar.terminal_id(name).unwrap_or(ABSENT);
        Self {
            ident: t("IDENT"),
            number: t("NUMBER"),
            string: t("STRING"),
            template: t("TEMPLATE"),
            template_head: t("TEMPLATE_HEAD"),
            template_middle: t("TEMPLATE_MIDDLE"),
            template_tail: t("TEMPLATE_TAIL"),
            fstring_head: t("FSTRING_HEAD"),
            fstring_middle: t("FSTRING_MIDDLE"),
            fstring_tail: t("FSTRING_TAIL"),
            regex: t("REGEX"),
            true_: t("TRUE"),
            false_: t("FALSE"),
            null: t("NULL"),
            none: t("NONE"),
            this: t("THIS"),
            var: t("VAR"),
            let_: t("LET"),
            const_: t("CONST"),
            function: t("FUNCTION"),
            return_: t("RETURN"),
            if_: t("IF"),
            else_: t("ELSE"),
            elif_: t("ELIF"),
            while_: t("WHILE"),
            for_: t("FOR"),
            in_: t("IN"),
            class: t("CLASS"),
            extends: t("EXTENDS"),
            new: t("NEW"),
            pass: t("PASS"),
            import: t("IMPORT"),
            export_: t("EXPORT"),
            from: t("FROM"),
            of_: t("OF"),
            async_: t("ASYNC"),
            await_: t("AWAIT"),
            ellipsis: t("ELLIPSIS"),
            def: t("DEF"),
            lparen: t("LPAREN"),
            rparen: t("RPAREN"),
            lbrace: t("LBRACE"),
            rbrace: t("RBRACE"),
            lbracket: t("LBRACKET"),
            rbracket: t("RBRACKET"),
            semi: t("SEMI"),
            comma: t("COMMA"),
            dot: t("DOT"),
            colon: t("COLON"),
            assign: t("ASSIGN"),
            plus: t("PLUS"),
            minus: t("MINUS"),
            star: t("STAR"),
            slash: t("SLASH"),
            percent: t("PERCENT"),
            bang: t("BANG"),
            not: t("NOT"),
            eq: t("EQ"),
            neq: t("NEQ"),
            lt: t("LT"),
            gt: t("GT"),
            le: t("LE"),
            ge: t("GE"),
            and_and: t("AND_AND"),
            or_or: t("OR_OR"),
            and: t("AND"),
            or: t("OR"),
            newline: t("NEWLINE"),
            indent: t("INDENT"),
            dedent: t("DEDENT"),
            do_: t("DO"),
            break_: t("BREAK"),
            continue_: t("CONTINUE"),
            switch_: t("SWITCH"),
            case_: t("CASE"),
            default_: t("DEFAULT"),
            throw_: t("THROW"),
            try_: t("TRY"),
            catch_: t("CATCH"),
            finally_: t("FINALLY"),
            typeof_: t("TYPEOF"),
            void_: t("VOID"),
            question: t("QUESTION"),
            arrow: t("ARROW"),
            plus_assign: t("PLUS_ASSIGN"),
            minus_assign: t("MINUS_ASSIGN"),
            star_assign: t("STAR_ASSIGN"),
            slash_assign: t("SLASH_ASSIGN"),
            percent_assign: t("PERCENT_ASSIGN"),
            inc: t("INC"),
            dec: t("DEC"),
            raise_: t("RAISE"),
            assert_: t("ASSERT"),
            with_: t("WITH"),
            except_: t("EXCEPT"),
            as_: t("AS"),
            is_: t("IS"),
            slash_slash: t("SLASH_SLASH"),
            star_star: t("STAR_STAR"),
            amp: t("AMP"),
            pipe: t("PIPE"),
            caret: t("CARET"),
            shift_left: t("SHIFT_LEFT"),
            shift_right: t("SHIFT_RIGHT"),
            tilde: t("TILDE"),
            at: t("AT"),
            slash_slash_assign: t("SLASH_SLASH_ASSIGN"),
            star_star_assign: t("STAR_STAR_ASSIGN"),
            amp_assign: t("AMP_ASSIGN"),
            pipe_assign: t("PIPE_ASSIGN"),
            caret_assign: t("CARET_ASSIGN"),
            shift_left_assign: t("SHIFT_LEFT_ASSIGN"),
            shift_right_assign: t("SHIFT_RIGHT_ASSIGN"),
            at_assign: t("AT_ASSIGN"),
            lambda: t("LAMBDA"),
            global_: t("GLOBAL"),
            nonlocal_: t("NONLOCAL"),
            yield_: t("YIELD"),
            type_: t("TYPE"),
        }
    }
}

struct Parser<'a> {
    tokens: &'a [RuntimeToken],
    pos: usize,
    terms: Terms,
    steps: u64,
    nodes: u64,
    skipped_tokens: u64,
    skipped_bytes: u64,
    recovery_attempts: u64,
    limits: LrLimits,
    eof_pos: u32,
}

impl<'a> Parser<'a> {
    fn new(tokens: &'a [RuntimeToken], terms: Terms, limits: LrLimits, eof_pos: u32) -> Self {
        Self {
            tokens,
            pos: 0,
            terms,
            steps: 0,
            nodes: 0,
            skipped_tokens: 0,
            skipped_bytes: 0,
            recovery_attempts: 0,
            limits,
            eof_pos,
        }
    }

    fn peek(&self) -> Option<u16> {
        self.tokens.get(self.pos).map(|token| token.terminal)
    }

    fn peek_n(&self, offset: usize) -> Option<u16> {
        self.tokens
            .get(self.pos + offset)
            .map(|token| token.terminal)
    }

    fn at(&self, terminal: u16) -> bool {
        terminal != ABSENT && self.peek() == Some(terminal)
    }

    fn bump(&mut self, terminal: u16) -> Result<(), ()> {
        if self.at(terminal) {
            self.pos += 1;
            self.steps += 1;
            Ok(())
        } else {
            Err(())
        }
    }

    fn take_any(&mut self) -> Option<u16> {
        let terminal = self.peek()?;
        self.pos += 1;
        self.steps += 1;
        Some(terminal)
    }

    fn count_node(&mut self) {
        self.nodes += 1;
    }
}

mod js;
mod py;

fn diagnostic_span(tokens: &[RuntimeToken], index: usize, eof_pos: u32) -> Span {
    tokens
        .get(index)
        .map_or(Span::new(eof_pos, eof_pos), |token| token.span)
}

pub fn parse_procedural(
    language: E1Language,
    grammar: &Grammar,
    tokens: &[RuntimeToken],
    limits: LrLimits,
) -> ProceduralOutcome {
    let terms = Terms::from_grammar(grammar);
    let eof_pos = tokens.last().map_or(0, |token| token.span.end);
    Parser::new(tokens, terms, limits, eof_pos).parse(language)
}

impl<'a> Parser<'a> {
    fn parse(mut self, language: E1Language) -> ProceduralOutcome {
        let terms = self.terms;
        let mut diagnostics: Vec<LrDiagnostic> = Vec::new();
        let mut recovered = false;
        let mut status = LrStatus::Complete;
        let mut failed = false;
        let mut sync_failed = false;
        while self.peek().is_some() {
            let before = self.pos;
            if self.steps >= self.limits.max_steps {
                status = LrStatus::ResourceExceeded("max_steps");
                failed = true;
                break;
            }
            let result = match language {
                E1Language::JsSubset => self.js_statement(),
                E1Language::PythonSubset => self.py_statement(),
            };
            if result.is_ok() {
                sync_failed = false;
                continue;
            }
            if self.pos == before && sync_failed {
                self.take_any();
                self.skipped_tokens += 1;
                if let Some(token) = self.tokens.get(self.pos.saturating_sub(1)) {
                    self.skipped_bytes += u64::from(token.span.len());
                }
                continue;
            }
            sync_failed = true;
            recovered = true;
            self.recovery_attempts += 1;
            if self.recovery_attempts > u64::from(self.limits.max_recovery_attempts) {
                status = LrStatus::ResourceExceeded("max_recovery_attempts");
                failed = true;
                break;
            }
            diagnostics.push(LrDiagnostic {
                kind: LrDiagnosticKind::SyntaxError,
                span: diagnostic_span(self.tokens, self.pos, self.eof_pos),
            });
            let error_pos = self.pos;
            if error_pos < self.tokens.len() {
                let current = self.tokens[error_pos].terminal;
                let is_sync = match language {
                    E1Language::JsSubset => is_js_sync(current, terms),
                    E1Language::PythonSubset => is_py_sync(current, terms),
                };
                if !(is_sync && error_pos > before) {
                    while self.pos < self.tokens.len() {
                        let terminal = self.tokens[self.pos].terminal;
                        let sync = match language {
                            E1Language::JsSubset => is_js_sync(terminal, terms),
                            E1Language::PythonSubset => is_py_sync(terminal, terms),
                        };
                        if sync && self.pos > error_pos {
                            break;
                        }
                        let token = self.tokens[self.pos];
                        self.pos += 1;
                        self.skipped_tokens += 1;
                        self.skipped_bytes += u64::from(token.span.len());
                        if sync && self.pos > error_pos {
                            break;
                        }
                    }
                    if self.pos == error_pos {
                        let token = self.tokens[self.pos];
                        self.pos += 1;
                        self.skipped_tokens += 1;
                        self.skipped_bytes += u64::from(token.span.len());
                    }
                }
            } else {
                // Error at EOF with no tokens left.
                failed = true;
                break;
            }
            if self.pos == before && self.pos < self.tokens.len() {
                let token = self.tokens[self.pos];
                self.pos += 1;
                self.skipped_tokens += 1;
                self.skipped_bytes += u64::from(token.span.len());
            }
        }
        if !failed {
            status = if recovered {
                LrStatus::Recovered
            } else {
                LrStatus::Complete
            };
        } else if status == LrStatus::Complete && recovered {
            status = LrStatus::Rejected;
        }
        ProceduralOutcome {
            status,
            diagnostics,
            steps: self.steps,
            nodes: self.nodes,
            skipped_tokens: self.skipped_tokens,
            skipped_bytes: self.skipped_bytes,
            recovery_attempts: self.recovery_attempts,
        }
    }
}
