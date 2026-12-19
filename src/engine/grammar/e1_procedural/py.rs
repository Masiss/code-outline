use super::*;

impl<'a> Parser<'a> {
    pub(super) fn py_statement(&mut self) -> Result<(), ()> {
        self.count_node();
        let terms = self.terms;
        if self.at(terms.at) {
            while self.at(terms.at) {
                self.take_any();
                self.py_expr(0)?;
                self.bump(terms.newline)?;
            }
            if self.at(terms.async_) {
                self.take_any();
            }
            if !self.at(terms.def) && !self.at(terms.class) {
                return Err(());
            }
            return self.py_statement();
        }
        if self.at(terms.async_) {
            self.take_any();
            if !self.at(terms.def) && !self.at(terms.with_) && !self.at(terms.for_) {
                return Err(());
            }
            return self.py_statement();
        }
        if self.at(terms.def) {
            self.take_any();
            self.bump(terms.ident)?;
            self.bump(terms.lparen)?;
            self.py_params()?;
            self.bump(terms.rparen)?;
            if self.at(terms.arrow) {
                self.take_any();
                self.py_expr(0)?;
            }
            self.bump(terms.colon)?;
            self.py_suite()
        } else if self.at(terms.class) {
            self.take_any();
            self.bump(terms.ident)?;
            if self.at(terms.lparen) {
                self.take_any();
                self.py_args()?;
                self.bump(terms.rparen)?;
            }
            self.bump(terms.colon)?;
            self.py_suite()
        } else if self.at(terms.if_) {
            self.take_any();
            self.py_expr(0)?;
            self.bump(terms.colon)?;
            self.py_suite()?;
            while self.at(terms.elif_) {
                self.take_any();
                self.py_expr(0)?;
                self.bump(terms.colon)?;
                self.py_suite()?;
            }
            if self.at(terms.else_) {
                self.take_any();
                self.bump(terms.colon)?;
                self.py_suite()?;
            }
            Ok(())
        } else if self.at(terms.while_) {
            self.take_any();
            self.py_expr(0)?;
            self.bump(terms.colon)?;
            self.py_suite()
        } else if self.at(terms.for_) {
            self.take_any();
            self.bump(terms.ident)?;
            self.bump(terms.in_)?;
            self.py_expr(0)?;
            self.bump(terms.colon)?;
            self.py_suite()
        } else if self.at(terms.return_) {
            self.take_any();
            if !self.at(terms.newline) {
                self.py_expr(0)?;
                while self.at(terms.comma) {
                    self.take_any();
                    self.py_expr(0)?;
                }
            }
            self.bump(terms.newline)
        } else if self.at(terms.pass) || self.at(terms.break_) || self.at(terms.continue_) {
            self.take_any();
            self.bump(terms.newline)
        } else if self.at(terms.raise_) {
            self.take_any();
            if !self.at(terms.newline) {
                self.py_expr(0)?;
            }
            self.bump(terms.newline)
        } else if self.at(terms.assert_) {
            self.take_any();
            self.py_expr(0)?;
            if self.at(terms.comma) {
                self.take_any();
                self.py_expr(0)?;
            }
            self.bump(terms.newline)
        } else if self.at(terms.with_) {
            self.take_any();
            loop {
                self.py_expr(0)?;
                if self.at(terms.as_) {
                    self.take_any();
                    self.bump(terms.ident)?;
                }
                if self.at(terms.comma) {
                    self.take_any();
                    continue;
                }
                break;
            }
            self.bump(terms.colon)?;
            self.py_suite()
        } else if self.at(terms.try_) {
            self.take_any();
            self.bump(terms.colon)?;
            self.py_suite()?;
            while self.at(terms.except_) {
                self.take_any();
                if !self.at(terms.colon) {
                    self.py_expr(0)?;
                    if self.at(terms.as_) {
                        self.take_any();
                        self.bump(terms.ident)?;
                    }
                }
                self.bump(terms.colon)?;
                self.py_suite()?;
            }
            if self.at(terms.else_) {
                self.take_any();
                self.bump(terms.colon)?;
                self.py_suite()?;
            }
            if self.at(terms.finally_) {
                self.take_any();
                self.bump(terms.colon)?;
                self.py_suite()?;
            }
            Ok(())
        } else if self.at(terms.global_) || self.at(terms.nonlocal_) {
            self.take_any();
            self.bump(terms.ident)?;
            while self.at(terms.comma) {
                self.take_any();
                self.bump(terms.ident)?;
            }
            self.bump(terms.newline)
        } else if self.at(terms.yield_) {
            self.take_any();
            if self.at(terms.from) {
                self.take_any();
                self.py_expr(0)?;
            } else if !self.at(terms.newline) {
                self.py_expr(0)?;
                while self.at(terms.comma) {
                    self.take_any();
                    self.py_expr(0)?;
                }
            }
            self.bump(terms.newline)
        } else if self.at(terms.type_)
            && self.peek_n(1) == Some(terms.ident)
            && self.peek_n(2) == Some(terms.assign)
        {
            self.take_any();
            self.take_any();
            self.take_any();
            self.py_expr(0)?;
            self.bump(terms.newline)
        } else if self.at(terms.import) {
            self.take_any();
            loop {
                self.py_dotted_name()?;
                if self.at(terms.as_) {
                    self.take_any();
                    self.bump(terms.ident)?;
                }
                if self.at(terms.comma) {
                    self.take_any();
                    continue;
                }
                break;
            }
            self.bump(terms.newline)
        } else if self.at(terms.from) {
            self.take_any();
            self.py_dotted_name()?;
            self.bump(terms.import)?;
            if self.at(terms.star) {
                self.take_any();
            } else if self.at(terms.lparen) {
                self.take_any();
                self.py_import_names()?;
                self.bump(terms.rparen)?;
            } else {
                self.py_import_names()?;
            }
            self.bump(terms.newline)
        } else {
            if self.py_assignment_ahead() {
                self.take_any();
                while self.at(terms.comma) {
                    self.take_any();
                    self.take_any();
                }
                self.bump(terms.assign)?;
                self.py_expr(0)?;
                while self.at(terms.comma) {
                    self.take_any();
                    self.py_expr(0)?;
                }
            } else if self.at(terms.ident) && self.is_augassign(self.peek_n(1)) {
                self.take_any();
                self.take_any();
                self.py_expr(0)?;
            } else {
                self.py_expr(0)?;
            }
            self.bump(terms.newline)
        }
    }

    fn py_assignment_ahead(&self) -> bool {
        let terms = self.terms;
        let Some(first) = self.peek() else {
            return false;
        };
        if first != terms.ident && first != terms.type_ {
            return false;
        }
        let mut offset = 1usize;
        while self.peek_n(offset) == Some(terms.comma) {
            offset += 1;
            let Some(next) = self.peek_n(offset) else {
                return false;
            };
            if next != terms.ident && next != terms.type_ {
                return false;
            }
            offset += 1;
        }
        self.peek_n(offset) == Some(terms.assign)
    }

    fn is_augassign(&self, terminal: Option<u16>) -> bool {
        let Some(terminal) = terminal else {
            return false;
        };
        let t = self.terms;
        terminal == t.plus_assign
            || terminal == t.minus_assign
            || terminal == t.star_assign
            || terminal == t.slash_assign
            || terminal == t.percent_assign
            || terminal == t.slash_slash_assign
            || terminal == t.star_star_assign
            || terminal == t.amp_assign
            || terminal == t.pipe_assign
            || terminal == t.caret_assign
            || terminal == t.shift_left_assign
            || terminal == t.shift_right_assign
            || terminal == t.at_assign
    }

    fn py_dotted_name(&mut self) -> Result<(), ()> {
        self.bump(self.terms.ident)?;
        while self.at(self.terms.dot) {
            self.take_any();
            self.bump(self.terms.ident)?;
        }
        Ok(())
    }

    fn py_import_names(&mut self) -> Result<(), ()> {
        loop {
            self.bump(self.terms.ident)?;
            if self.at(self.terms.as_) {
                self.take_any();
                self.bump(self.terms.ident)?;
            }
            if self.at(self.terms.comma) {
                self.take_any();
                continue;
            }
            break;
        }
        Ok(())
    }

    fn py_params(&mut self) -> Result<(), ()> {
        if self.at(self.terms.ident) || self.at(self.terms.type_) {
            loop {
                self.take_any();
                if self.at(self.terms.colon) {
                    self.take_any();
                    self.py_expr(0)?;
                }
                if self.at(self.terms.assign) {
                    self.take_any();
                    self.py_expr(0)?;
                }
                if self.at(self.terms.comma) {
                    self.take_any();
                    if !self.at(self.terms.ident) && !self.at(self.terms.type_) {
                        return Err(());
                    }
                    continue;
                }
                break;
            }
        }
        Ok(())
    }

    fn py_suite(&mut self) -> Result<(), ()> {
        self.bump(self.terms.newline)?;
        self.bump(self.terms.indent)?;
        while !self.at(self.terms.dedent) && self.peek().is_some() {
            self.py_statement()?;
        }
        self.bump(self.terms.dedent)
    }

    fn py_expr(&mut self, min_bp: u8) -> Result<(), ()> {
        self.count_node();
        let terms = self.terms;
        if min_bp == 0 && self.at(terms.lambda) {
            self.take_any();
            self.py_params()?;
            self.bump(terms.colon)?;
            self.py_expr(0)?;
            return Ok(());
        }
        if self.at(terms.not)
            || self.at(terms.minus)
            || self.at(terms.tilde)
            || self.at(terms.await_)
        {
            self.take_any();
            self.py_expr(21)?;
        } else {
            self.py_postfix()?;
        }
        while let Some(terminal) = self.peek() {
            if (terminal == terms.not && self.peek_n(1) == Some(terms.in_))
                || (terminal == terms.is_ && self.peek_n(1) == Some(terms.not))
            {
                if 6 < min_bp {
                    break;
                }
                self.take_any();
                self.take_any();
                self.py_expr(7)?;
                self.count_node();
                continue;
            }
            let Some((left_bp, right_bp)) = py_binary_bp(terminal, terms) else {
                break;
            };
            if left_bp < min_bp {
                break;
            }
            self.take_any();
            self.py_expr(right_bp)?;
            self.count_node();
        }
        Ok(())
    }

    fn py_postfix(&mut self) -> Result<(), ()> {
        self.py_primary()?;
        loop {
            if self.at(self.terms.lparen) {
                self.take_any();
                self.py_args()?;
                self.bump(self.terms.rparen)?;
                self.count_node();
            } else if self.at(self.terms.dot) {
                self.take_any();
                if !self.at(self.terms.ident) && !self.at(self.terms.type_) {
                    return Err(());
                }
                self.take_any();
                self.count_node();
            } else if self.at(self.terms.lbracket) {
                self.take_any();
                self.py_expr(0)?;
                if self.at(self.terms.comma) {
                    self.take_any();
                    if !self.at(self.terms.rbracket) {
                        self.py_expr(0)?;
                        while self.at(self.terms.comma) {
                            self.take_any();
                            self.py_expr(0)?;
                        }
                    }
                }
                self.bump(self.terms.rbracket)?;
                self.count_node();
            } else {
                break;
            }
        }
        Ok(())
    }

    fn py_args(&mut self) -> Result<(), ()> {
        if !self.at(self.terms.rparen) {
            self.py_arg()?;
            while self.at(self.terms.comma) {
                self.take_any();
                self.py_arg()?;
            }
        }
        Ok(())
    }

    fn py_arg(&mut self) -> Result<(), ()> {
        if self.at(self.terms.ident) && self.peek_n(1) == Some(self.terms.assign) {
            self.take_any();
            self.take_any();
            self.py_expr(0)
        } else {
            self.py_expr(0)
        }
    }

    fn py_primary(&mut self) -> Result<(), ()> {
        let terms = self.terms;
        if self.at(terms.ident)
            || self.at(terms.type_)
            || self.at(terms.number)
            || self.at(terms.string)
            || self.at(terms.true_)
            || self.at(terms.false_)
            || self.at(terms.none)
        {
            self.take_any();
            self.count_node();
            Ok(())
        } else if self.at(terms.fstring_head) {
            self.take_any();
            loop {
                self.py_expr(0)?;
                if self.at(terms.fstring_middle) {
                    self.take_any();
                } else if self.at(terms.fstring_tail) {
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
            self.py_expr(0)?;
            if self.at(terms.comma) {
                self.take_any();
                if !self.at(terms.rparen) {
                    self.py_expr(0)?;
                    while self.at(terms.comma) {
                        self.take_any();
                        self.py_expr(0)?;
                    }
                }
            } else if self.at(terms.for_) {
                while self.at(terms.for_) || self.at(terms.if_) {
                    if self.at(terms.for_) {
                        self.take_any();
                        self.bump(terms.ident)?;
                        self.bump(terms.in_)?;
                        self.py_expr(0)?;
                    } else {
                        self.take_any();
                        self.py_expr(0)?;
                    }
                }
            }
            self.bump(terms.rparen)?;
            self.count_node();
            Ok(())
        } else if self.at(terms.lbracket) {
            self.take_any();
            if !self.at(terms.rbracket) {
                self.py_expr(0)?;
                if self.at(terms.for_) {
                    while self.at(terms.for_) || self.at(terms.if_) {
                        if self.at(terms.for_) {
                            self.take_any();
                            self.bump(terms.ident)?;
                            self.bump(terms.in_)?;
                            self.py_expr(0)?;
                        } else {
                            self.take_any();
                            self.py_expr(0)?;
                        }
                    }
                } else {
                    while self.at(terms.comma) {
                        self.take_any();
                        self.py_expr(0)?;
                    }
                }
            }
            self.bump(terms.rbracket)?;
            self.count_node();
            Ok(())
        } else if self.at(terms.lbrace) {
            self.take_any();
            if !self.at(terms.rbrace) {
                loop {
                    if self.at(terms.star_star) {
                        self.take_any();
                        self.py_expr(0)?;
                    } else {
                        self.py_expr(0)?;
                        self.bump(terms.colon)?;
                        self.py_expr(0)?;
                    }
                    if self.at(terms.comma) {
                        self.take_any();
                        if self.at(terms.rbrace) {
                            break;
                        }
                        continue;
                    }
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
