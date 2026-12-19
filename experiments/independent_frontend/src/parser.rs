//! Procedural recognizer for sprig.gr. Expressions use flat operator chains
//! at each precedence level; only grouping and blocks recurse.
use crate::spec::*;
use code_outline::engine::{
    budget::ParseBudget,
    diagnostics::{DiagnosticKind, ParseStatus},
    events::EventBuffer,
    frontend::{ItemParse, finish_single_node},
    lex::LosslessToken,
    parser_support::TokenCursor,
    schema::{FieldId, NodeFlags, NodeKindId, TOKEN_MISSING, TokenFlags, TokenKindId},
    source::EngineSpan,
};
use std::sync::Arc;

type Step = Result<(), &'static str>;

struct Parser<'a, 'b> {
    input: TokenCursor<'a>,
    events: EventBuffer,
    budget: &'b mut ParseBudget,
    depth: u32,
}

pub(crate) fn item(
    source: &str,
    tokens: &[LosslessToken],
    start: usize,
    budget: &mut ParseBudget,
) -> Result<ItemParse, &'static str> {
    let mut parser = Parser {
        input: TokenCursor::new(source, tokens, start),
        events: EventBuffer::new(),
        budget,
        depth: 0,
    };
    match parser.look() {
        Some(LET) => parser.binding()?,
        Some(FN) => parser.function()?,
        _ => parser.unexpected()?,
    }
    let mut node = finish_single_node(&parser.events).map_err(|_| "invalid_sprig_events")?;
    let status = parser.events.status().unwrap_or(ParseStatus::Complete);
    if status == ParseStatus::Recovered {
        // A missing token can depend on lookahead outside this item's span.
        Arc::make_mut(&mut node).flags |= NodeFlags::RECOVERED;
    }
    Ok(ItemParse {
        node,
        next_token: parser.input.source_pos(),
        diagnostics: parser.events.diagnostics().to_vec(),
        status,
    })
}

impl Parser<'_, '_> {
    fn look(&self) -> Option<TokenKindId> {
        self.input.peek(0).map(|token| token.kind)
    }

    fn open(&mut self, kind: NodeKindId, field: FieldId) -> Step {
        self.depth += 1;
        if !self.budget.node(self.depth) {
            return Err("node_limit");
        }
        let mut flags = if self.depth == 1 {
            NodeFlags::TOP_ITEM
        } else {
            NodeFlags::NONE
        };
        if kind == ERROR {
            flags |= NodeFlags::ERROR;
        }
        self.events.start_node(kind, field, flags);
        Ok(())
    }

    fn close(&mut self) {
        self.events.finish_node();
        self.depth -= 1;
    }

    fn bump(&mut self) -> Step {
        self.input
            .consume(&mut self.events, self.budget)
            .ok_or("cannot_consume")?;
        Ok(())
    }

    fn recover(&mut self, kind: DiagnosticKind, span: EngineSpan) -> Step {
        if !self.budget.recovery_attempt() || !self.budget.step() {
            return Err("recovery_limit");
        }
        // parse_lexed_module charges a diagnostic slot for each returned diagnostic.
        self.events.diagnostic(kind, span);
        self.events.mark_status(ParseStatus::Recovered);
        Ok(())
    }

    fn unexpected(&mut self) -> Step {
        self.open(ERROR, 0)?;
        self.recover(DiagnosticKind::UnexpectedToken, self.input.current_span())?;
        self.bump()?;
        self.close();
        Ok(())
    }

    fn missing(&mut self, kind: TokenKindId) -> Step {
        let at = self
            .input
            .tokens()
            .get(self.input.source_pos())
            .map_or(self.input.source().len() as u32, |token| token.span.start);
        self.recover(DiagnosticKind::MissingToken, EngineSpan::new(at, at))?;
        self.events
            .token(kind, 0, TokenFlags::SYNTHETIC | TokenFlags::MISSING);
        Ok(())
    }

    fn expect(&mut self, kind: TokenKindId) -> Step {
        if self.input.at_kind(kind) {
            self.bump()
        } else {
            self.missing(kind)
        }
    }

    fn named(&mut self, field: FieldId) -> Step {
        self.open(NAME, field)?;
        self.expect(IDENT)?;
        self.close();
        Ok(())
    }

    fn binding(&mut self) -> Step {
        self.open(BINDING, 0)?;
        self.bump()?;
        self.named(DECLARED_NAME)?;
        self.expect(ASSIGN)?;
        self.expression()?;
        self.expect(SEMI)?;
        self.close();
        Ok(())
    }

    fn function(&mut self) -> Step {
        self.open(FUNCTION, 0)?;
        self.bump()?;
        self.named(DECLARED_NAME)?;
        self.expect(LPAREN)?;
        if self.input.at_kind(IDENT) {
            self.named(PARAMETER)?;
        }
        self.expect(RPAREN)?;
        self.block()?;
        self.close();
        Ok(())
    }

    fn block(&mut self) -> Step {
        self.open(BLOCK, BODY)?;
        if !self.input.at_kind(LBRACE) {
            self.missing(LBRACE)?;
            self.missing(RBRACE)?;
        } else {
            self.bump()?;
            // A function can only start at module level. Never discard it
            // when synchronizing an unterminated block.
            loop {
                match self.look() {
                    None | Some(RBRACE | FN) => break,
                    Some(LET) => self.binding()?,
                    Some(IF_KW) => {
                        self.open(IF, 0)?;
                        self.bump()?;
                        self.expression()?;
                        self.block()?;
                        self.close();
                    }
                    Some(RETURN_KW) => {
                        self.open(RETURN, 0)?;
                        self.bump()?;
                        self.expression()?;
                        self.expect(SEMI)?;
                        self.close();
                    }
                    _ => self.unexpected()?,
                }
            }
            self.expect(RBRACE)?;
        }
        self.close();
        Ok(())
    }

    fn expression(&mut self) -> Step {
        self.open(SUM, VALUE)?;
        self.product()?;
        while self.input.at_kind(PLUS) {
            self.bump()?;
            self.product()?;
        }
        self.close();
        Ok(())
    }

    fn product(&mut self) -> Step {
        self.open(PRODUCT, 0)?;
        self.atom()?;
        while self.input.at_kind(STAR) {
            self.bump()?;
            self.atom()?;
        }
        self.close();
        Ok(())
    }

    fn atom(&mut self) -> Step {
        match self.look() {
            Some(IDENT) => return self.named(0),
            Some(NUMBER) => {
                self.open(INTEGER, 0)?;
                self.bump()?;
            }
            Some(LPAREN) => {
                self.open(GROUP, 0)?;
                self.bump()?;
                self.expression()?;
                self.expect(RPAREN)?;
            }
            _ => {
                self.open(ERROR, 0)?;
                self.missing(TOKEN_MISSING)?;
            }
        }
        self.close();
        Ok(())
    }
}
