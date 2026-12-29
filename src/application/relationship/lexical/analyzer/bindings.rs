//! Scope binding updates and lookup for the lexical analyzer.

use super::*;

impl<'s, 't, 'c> Analyzer<'s, 't, 'c> {
    pub(super) fn advance_declarations(&mut self, offset: u32) {
        while let Some(&index) = self.decl_stack.last() {
            if self.decl_ranges[index].1 <= offset {
                self.decl_stack.pop();
            } else {
                break;
            }
        }
        while self.decl_cursor < self.decl_order.len()
            && self.decl_order[self.decl_cursor].0 <= offset
        {
            let (start, end, index) = self.decl_order[self.decl_cursor];
            self.decl_cursor += 1;
            if end > offset && start <= offset {
                self.decl_stack.push(index);
            }
        }
        while let Some(&index) = self.decl_stack.last() {
            if self.decl_ranges[index].1 <= offset {
                self.decl_stack.pop();
            } else {
                break;
            }
        }
    }

    pub(super) fn is_declaration_name(&self, start: u32, end: u32) -> bool {
        self.declaration_names.binary_search(&(start, end)).is_ok()
    }

    pub(super) fn add_binding(&mut self, binding: &BindingToken) {
        self.add_binding_kind(binding, BindingKind::Local);
    }

    pub(super) fn add_binding_kind(&mut self, binding: &BindingToken, kind: BindingKind) {
        self.add_binding_kind_scoped(binding, kind, false);
    }

    pub(super) fn add_binding_kind_scoped(
        &mut self,
        binding: &BindingToken,
        kind: BindingKind,
        function_scoped: bool,
    ) {
        let token = self.tokens.at(binding.index);
        if token.kind != TokenKind::Ident
            || binding.name == "_"
            || is_keyword(self.language, &binding.name)
            || self.is_declaration_name(token.start, token.end)
        {
            return;
        }
        let mut target_scope = None;
        let scope_range = if self.language == Language::Python {
            if let Some(&declaration) = self.decl_stack.last() {
                if !self
                    .decl_scopes
                    .contains(declaration, self.source, &binding.name)
                {
                    self.decl_scopes.push_runtime(
                        declaration,
                        ByteRange {
                            start: token.start,
                            end: token.end,
                        },
                    );
                }
                let range = self.decl_ranges[declaration];
                Some(ByteRange {
                    start: range.0,
                    end: range.1,
                })
            } else {
                self.root_bindings.insert(binding.name.clone(), ());
                Some(ByteRange {
                    start: 0,
                    end: u32::try_from(self.source.len()).unwrap_or(u32::MAX),
                })
            }
        } else if function_scoped && is_js_like(self.language) {
            if let Some(scope_index) = self
                .brace_scope_functions
                .iter()
                .rposition(|function| *function)
            {
                if let Some(scope) = self.brace_scopes.get_mut(scope_index) {
                    scope.insert(binding.name.clone(), ());
                }
                target_scope = Some(scope_index);
                Some(ByteRange {
                    start: self
                        .brace_scope_starts
                        .get(scope_index)
                        .copied()
                        .unwrap_or(0),
                    end: u32::try_from(self.source.len()).unwrap_or(u32::MAX),
                })
            } else {
                self.root_bindings.insert(binding.name.clone(), ());
                Some(ByteRange {
                    start: 0,
                    end: u32::try_from(self.source.len()).unwrap_or(u32::MAX),
                })
            }
        } else {
            let scope_index = self.brace_scopes.len().saturating_sub(1);
            if let Some(scope) = self.brace_scopes.last_mut() {
                scope.insert(binding.name.clone(), ());
            }
            target_scope = Some(scope_index);
            Some(ByteRange {
                start: self
                    .brace_scope_starts
                    .get(scope_index)
                    .copied()
                    .unwrap_or(0),
                end: u32::try_from(self.source.len()).unwrap_or(u32::MAX),
            })
        };
        if let Some(scope_range) = scope_range {
            if self.bindings.len() < self.max_bindings && binding.name.len() <= self.max_name_bytes
            {
                let fact_index = self.bindings.len();
                self.bindings.push(RawBinding {
                    kind,
                    range: ByteRange {
                        start: token.start,
                        end: token.end,
                    },
                    scope_range,
                    type_name: None,
                    callable: None,
                });
                if self.language != Language::Python
                    && let Some(scope_index) = target_scope
                    && let Some(indices) = self.brace_scope_bindings.get_mut(scope_index)
                {
                    indices.push(fact_index);
                }
            } else {
                self.bindings_truncated = true;
            }
        }
        self.skipped.set(binding.index);
    }

    pub(super) fn is_locally_bound(&self, name: &str, _offset: u32) -> bool {
        // Bindings are inserted in scan order (or parameter setup for an
        // enclosing declaration), so every entry in an active scope is at or
        // before the current token. Name maps keep lookup O(active depth)
        // instead of scanning every binding in the scope.
        self.brace_scopes
            .iter()
            .rev()
            .any(|scope| scope.contains_key(name))
            || self
                .decl_stack
                .iter()
                .rev()
                .any(|&index| self.decl_scopes.contains(index, self.source, name))
            || self.root_bindings.contains_key(name)
    }

    pub(super) fn is_qualifier_separator(&self, text: &str) -> bool {
        match text {
            "." | "::" | "?." => true,
            "->" => matches!(self.language, Language::C | Language::Cpp),
            _ => false,
        }
    }
}
