use super::*;

impl<'a> Parser<'a> {
    fn js_function_decl(&mut self, is_async: bool) -> Result<(), ()> {
        if is_async {
            self.bump(self.terms.async_)?;
        }
        self.bump(self.terms.function)?;
        self.bump(self.terms.ident)?;
        self.bump(self.terms.lparen)?;
        self.js_params()?;
        self.bump(self.terms.rparen)?;
        self.js_block()
    }

    fn js_class_body(&mut self) -> Result<(), ()> {
        self.bump(self.terms.lbrace)?;
        while !self.at(self.terms.rbrace) && self.peek().is_some() {
            self.count_node();
            self.bump(self.terms.ident)?;
            if self.at(self.terms.lparen) {
                self.take_any();
                self.js_params()?;
                self.bump(self.terms.rparen)?;
                self.js_block()?;
            } else {
                self.bump(self.terms.semi)?;
            }
        }
        self.bump(self.terms.rbrace)
    }

    fn js_class_decl(&mut self) -> Result<(), ()> {
        self.bump(self.terms.class)?;
        self.bump(self.terms.ident)?;
        if self.at(self.terms.extends) {
            self.take_any();
            self.bump(self.terms.ident)?;
        }
        self.js_class_body()
    }

    fn js_spec_braces(&mut self) -> Result<(), ()> {
        self.bump(self.terms.lbrace)?;
        if !self.at(self.terms.rbrace) {
            self.bump(self.terms.ident)?;
            if self.at(self.terms.as_) {
                self.take_any();
                self.bump(self.terms.ident)?;
            }
            while self.at(self.terms.comma) {
                self.take_any();
                self.bump(self.terms.ident)?;
                if self.at(self.terms.as_) {
                    self.take_any();
                    self.bump(self.terms.ident)?;
                }
            }
        }
        self.bump(self.terms.rbrace)
    }

    fn js_import_stmt(&mut self) -> Result<(), ()> {
        self.bump(self.terms.import)?;
        if self.at(self.terms.string) {
            self.take_any();
            return self.bump(self.terms.semi);
        }
        if self.at(self.terms.ident) {
            self.take_any();
            if self.at(self.terms.comma) {
                self.take_any();
                if self.at(self.terms.star) {
                    self.take_any();
                    self.bump(self.terms.as_)?;
                    self.bump(self.terms.ident)?;
                } else {
                    self.js_spec_braces()?;
                }
            }
        } else if self.at(self.terms.star) {
            self.take_any();
            self.bump(self.terms.as_)?;
            self.bump(self.terms.ident)?;
        } else if self.at(self.terms.lbrace) {
            self.js_spec_braces()?;
        } else {
            return Err(());
        }
        self.bump(self.terms.from)?;
        self.bump(self.terms.string)?;
        self.bump(self.terms.semi)
    }

    fn js_export_stmt(&mut self) -> Result<(), ()> {
        self.bump(self.terms.export_)?;
        if self.at(self.terms.var) || self.at(self.terms.let_) || self.at(self.terms.const_) {
            self.take_any();
            self.js_binding_list()?;
            return self.bump(self.terms.semi);
        }
        if self.at(self.terms.async_) {
            return self.js_function_decl(true);
        }
        if self.at(self.terms.function) {
            return self.js_function_decl(false);
        }
        if self.at(self.terms.class) {
            return self.js_class_decl();
        }
        if self.at(self.terms.default_) {
            self.take_any();
            self.js_expr(0)?;
            return self.bump(self.terms.semi);
        }
        if self.at(self.terms.lbrace) {
            self.js_spec_braces()?;
            return self.bump(self.terms.semi);
        }
        if self.at(self.terms.star) {
            self.take_any();
            self.bump(self.terms.from)?;
            self.bump(self.terms.string)?;
            return self.bump(self.terms.semi);
        }
        Err(())
    }

    pub(super) fn js_statement(&mut self) -> Result<(), ()> {
        self.count_node();
        let terms = self.terms;
        if self.at(terms.var) || self.at(terms.let_) || self.at(terms.const_) {
            self.take_any();
            self.js_binding_list()?;
            self.bump(terms.semi)
        } else if self.at(terms.async_) && self.peek_n(1) == Some(terms.function) {
            self.js_function_decl(true)
        } else if self.at(terms.function) {
            self.js_function_decl(false)
        } else if self.at(terms.import) {
            self.js_import_stmt()
        } else if self.at(terms.export_) {
            self.js_export_stmt()
        } else if self.at(terms.class) {
            self.js_class_decl()
        } else if self.at(terms.if_) {
            self.take_any();
            self.bump(terms.lparen)?;
            self.js_expr(0)?;
            self.bump(terms.rparen)?;
            self.js_statement()?;
            if self.at(terms.else_) {
                self.take_any();
                self.js_statement()?;
            }
            Ok(())
        } else if self.at(terms.while_) {
            self.take_any();
            self.bump(terms.lparen)?;
            self.js_expr(0)?;
            self.bump(terms.rparen)?;
            self.js_statement()
        } else if self.at(terms.for_) {
            self.take_any();
            self.bump(terms.lparen)?;
            if self.at(terms.semi) {
                self.take_any();
            } else if self.at(terms.var) || self.at(terms.let_) || self.at(terms.const_) {
                self.take_any();
                self.js_binding_list()?;
                if self.at(terms.of_) {
                    self.take_any();
                    self.js_expr(0)?;
                    self.bump(terms.rparen)?;
                    return self.js_statement();
                }
                self.bump(terms.semi)?;
            } else {
                self.js_expr(0)?;
                self.bump(terms.semi)?;
            }
            if !self.at(terms.semi) {
                self.js_expr(0)?;
            }
            self.bump(terms.semi)?;
            if !self.at(terms.rparen) {
                self.js_expr(0)?;
            }
            self.bump(terms.rparen)?;
            self.js_statement()
        } else if self.at(terms.do_) {
            self.take_any();
            self.js_statement()?;
            self.bump(terms.while_)?;
            self.bump(terms.lparen)?;
            self.js_expr(0)?;
            self.bump(terms.rparen)?;
            self.bump(terms.semi)
        } else if self.at(terms.switch_) {
            self.take_any();
            self.bump(terms.lparen)?;
            self.js_expr(0)?;
            self.bump(terms.rparen)?;
            self.bump(terms.lbrace)?;
            while !self.at(terms.rbrace) && self.peek().is_some() {
                if self.at(terms.case_) {
                    self.take_any();
                    self.js_expr(0)?;
                    self.bump(terms.colon)?;
                } else if self.at(terms.default_) {
                    self.take_any();
                    self.bump(terms.colon)?;
                } else {
                    self.js_statement()?;
                }
            }
            self.bump(terms.rbrace)
        } else if self.at(terms.break_) || self.at(terms.continue_) {
            self.take_any();
            self.bump(terms.semi)
        } else if self.at(terms.throw_) {
            self.take_any();
            self.js_expr(0)?;
            self.bump(terms.semi)
        } else if self.at(terms.try_) {
            self.take_any();
            self.js_block()?;
            while self.at(terms.catch_) {
                self.take_any();
                self.bump(terms.lparen)?;
                self.bump(terms.ident)?;
                self.bump(terms.rparen)?;
                self.js_block()?;
            }
            if self.at(terms.finally_) {
                self.take_any();
                self.js_block()?;
            }
            Ok(())
        } else if self.at(terms.return_) {
            self.take_any();
            if !self.at(terms.semi) {
                self.js_expr(0)?;
            }
            self.bump(terms.semi)
        } else if self.at(terms.lbrace) {
            self.js_block()
        } else if self.at(terms.semi) {
            self.take_any();
            Ok(())
        } else {
            self.js_expr(0)?;
            self.bump(terms.semi)
        }
    }

    fn js_binding_list(&mut self) -> Result<(), ()> {
        self.js_binding()?;
        while self.at(self.terms.comma) {
            self.take_any();
            self.js_binding()?;
        }
        Ok(())
    }

    fn js_binding(&mut self) -> Result<(), ()> {
        self.count_node();
        self.bump(self.terms.ident)?;
        if self.at(self.terms.assign) {
            self.take_any();
            self.js_expr(0)?;
        }
        Ok(())
    }

    fn js_params(&mut self) -> Result<(), ()> {
        if self.at(self.terms.ident) {
            self.take_any();
            while self.at(self.terms.comma) {
                self.take_any();
                self.bump(self.terms.ident)?;
            }
        }
        Ok(())
    }

    fn js_block(&mut self) -> Result<(), ()> {
        self.bump(self.terms.lbrace)?;
        while !self.at(self.terms.rbrace) && self.peek().is_some() {
            self.js_statement()?;
        }
        self.bump(self.terms.rbrace)
    }

    fn js_arrow_body(&mut self) -> Result<(), ()> {
        if self.at(self.terms.lbrace) {
            self.js_block()
        } else {
            self.js_expr(0)
        }
    }

    fn js_paren_followed_by_arrow(&self) -> bool {
        let terms = self.terms;
        if !self.at(terms.lparen) {
            return false;
        }
        let mut depth = 0i32;
        let mut offset = 0usize;
        while let Some(terminal) = self.peek_n(offset) {
            if terminal == terms.lparen {
                depth += 1;
            } else if terminal == terms.rparen {
                depth -= 1;
                if depth == 0 {
                    return self.peek_n(offset + 1) == Some(terms.arrow);
                }
            }
            offset += 1;
        }
        false
    }

    fn js_expr(&mut self, min_bp: u8) -> Result<(), ()> {
        self.count_node();
        let terms = self.terms;
        if self.at(terms.async_) {
            self.take_any();
            if self.at(terms.function) {
                self.take_any();
                self.bump(terms.lparen)?;
                self.js_params()?;
                self.bump(terms.rparen)?;
                self.js_block()?;
            } else {
                if self.at(terms.ident) {
                    self.take_any();
                } else if self.at(terms.lparen) {
                    self.take_any();
                    self.js_args()?;
                    self.bump(terms.rparen)?;
                } else {
                    return Err(());
                }
                self.bump(terms.arrow)?;
                self.js_arrow_body()?;
            }
        } else if self.at(terms.function) {
            self.take_any();
            self.bump(terms.lparen)?;
            self.js_params()?;
            self.bump(terms.rparen)?;
            self.js_block()?;
        } else if self.at(terms.class) {
            self.take_any();
            if self.at(terms.extends) {
                self.take_any();
                self.bump(terms.ident)?;
            }
            self.js_class_body()?;
        } else if self.at(terms.ident) && self.peek_n(1) == Some(terms.arrow) {
            self.take_any();
            self.take_any();
            self.js_arrow_body()?;
        } else if self.js_paren_followed_by_arrow() {
            self.take_any();
            self.js_args()?;
            self.bump(terms.rparen)?;
            self.bump(terms.arrow)?;
            self.js_arrow_body()?;
        } else if self.at(terms.minus)
            || self.at(terms.bang)
            || self.at(terms.typeof_)
            || self.at(terms.void_)
            || self.at(terms.await_)
            || self.at(terms.inc)
            || self.at(terms.dec)
        {
            self.take_any();
            self.js_expr(16)?;
        } else {
            self.js_postfix()?;
        }
        while let Some(terminal) = self.peek() {
            if terminal == terms.question {
                if 1 < min_bp {
                    break;
                }
                self.take_any();
                self.js_expr(0)?;
                self.bump(terms.colon)?;
                self.js_expr(min_bp)?;
                self.count_node();
                continue;
            }
            let Some((left_bp, right_bp)) = js_binary_bp(terminal, terms) else {
                break;
            };
            if left_bp < min_bp {
                break;
            }
            self.take_any();
            self.js_expr(right_bp)?;
            self.count_node();
        }
        Ok(())
    }

    fn js_postfix(&mut self) -> Result<(), ()> {
        self.js_primary()?;
        loop {
            if self.at(self.terms.lparen) {
                self.take_any();
                self.js_args()?;
                self.bump(self.terms.rparen)?;
                self.count_node();
            } else if self.at(self.terms.dot) {
                self.take_any();
                self.bump(self.terms.ident)?;
                self.count_node();
            } else if self.at(self.terms.lbracket) {
                self.take_any();
                self.js_expr(0)?;
                self.bump(self.terms.rbracket)?;
                self.count_node();
            } else if self.at(self.terms.inc) || self.at(self.terms.dec) {
                self.take_any();
                self.count_node();
            } else {
                break;
            }
        }
        Ok(())
    }

    fn js_args(&mut self) -> Result<(), ()> {
        if !self.at(self.terms.rparen) {
            self.js_expr(0)?;
            while self.at(self.terms.comma) {
                self.take_any();
                self.js_expr(0)?;
            }
        }
        Ok(())
    }

    fn js_primary(&mut self) -> Result<(), ()> {
        let terms = self.terms;
        if self.at(terms.ident)
            || self.at(terms.number)
            || self.at(terms.string)
            || self.at(terms.template)
            || self.at(terms.regex)
            || self.at(terms.true_)
            || self.at(terms.false_)
            || self.at(terms.null)
            || self.at(terms.this)
        {
            self.take_any();
            self.count_node();
            Ok(())
        } else if self.at(terms.template_head) {
            self.take_any();
            loop {
                self.js_expr(0)?;
                if self.at(terms.template_middle) {
                    self.take_any();
                } else if self.at(terms.template_tail) {
                    self.take_any();
                    break;
                } else {
                    return Err(());
                }
            }
            self.count_node();
            Ok(())
        } else if self.at(terms.lparen) {
            self.take_any();
            self.js_args()?;
            self.bump(terms.rparen)?;
            self.count_node();
            Ok(())
        } else if self.at(terms.new) {
            self.take_any();
            self.bump(terms.ident)?;
            self.bump(terms.lparen)?;
            self.js_args()?;
            self.bump(terms.rparen)?;
            self.count_node();
            Ok(())
        } else if self.at(terms.lbracket) {
            self.take_any();
            while !self.at(terms.rbracket) && self.peek().is_some() {
                if self.at(terms.ellipsis) {
                    self.take_any();
                }
                self.js_expr(0)?;
                if self.at(terms.comma) {
                    self.take_any();
                } else {
                    break;
                }
            }
            self.bump(terms.rbracket)?;
            self.count_node();
            Ok(())
        } else if self.at(terms.lbrace) {
            self.take_any();
            while !self.at(terms.rbrace) && self.peek().is_some() {
                if self.at(terms.ellipsis) {
                    self.take_any();
                    self.js_expr(0)?;
                } else if self.at(terms.string) || self.at(terms.number) {
                    self.take_any();
                    self.bump(terms.colon)?;
                    self.js_expr(0)?;
                } else if self.at(terms.ident) {
                    self.take_any();
                    if self.at(terms.colon) {
                        self.take_any();
                        self.js_expr(0)?;
                    }
                } else {
                    return Err(());
                }
                if self.at(terms.comma) {
                    self.take_any();
                } else {
                    break;
                }
            }
            self.bump(terms.rbrace)?;
            self.count_node();
            Ok(())
        } else {
            Err(())
        }
    }
}
