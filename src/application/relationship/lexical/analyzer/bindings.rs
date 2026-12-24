//! Scope binding updates and lookup for the lexical analyzer.

use super::*;

impl<'s, 't> Analyzer<'s, 't> {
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
        let token = self.tokens[binding.index];
        if token.kind != TokenKind::Ident
            || binding.name == "_"
            || is_keyword(self.language, &binding.name)
            || self.is_declaration_name(token.start, token.end)
        {
            return;
        }
        let entry = Binding {
            name: binding.name.clone(),
            from: token.start,
        };
        let scope_range = if self.language == Language::Python {
            if let Some(&declaration) = self.decl_stack.last() {
                self.decl_scopes[declaration].push(entry);
                let range = self.decl_ranges[declaration];
                Some(ByteRange {
                    start: range.0,
                    end: range.1,
                })
            } else {
                self.root_bindings.push(entry);
                Some(ByteRange {
                    start: 0,
                    end: u32::try_from(self.source.len()).unwrap_or(u32::MAX),
                })
            }
        } else {
            let scope_index = self.brace_scopes.len().saturating_sub(1);
            if let Some(scope) = self.brace_scopes.last_mut() {
                scope.push(entry);
            }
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
                    name: binding.name.clone(),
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
                    && let Some(indices) = self.brace_scope_bindings.last_mut()
                {
                    indices.push(fact_index);
                }
            } else {
                self.bindings_truncated = true;
            }
        }
        if let Some(skip) = self.skipped.get_mut(binding.index) {
            *skip = true;
        }
    }

    pub(super) fn is_locally_bound(&self, name: &str, offset: u32) -> bool {
        for scope in self.brace_scopes.iter().rev() {
            if scope
                .iter()
                .rev()
                .any(|binding| binding.name == name && binding.from <= offset)
            {
                return true;
            }
        }
        for &index in self.decl_stack.iter().rev() {
            if self.decl_scopes[index]
                .iter()
                .rev()
                .any(|binding| binding.name == name && binding.from <= offset)
            {
                return true;
            }
        }
        self.root_bindings
            .iter()
            .rev()
            .any(|binding| binding.name == name && binding.from <= offset)
    }

    pub(super) fn is_qualifier_separator(&self, text: &str) -> bool {
        match text {
            "." | "::" | "?." => true,
            "->" => matches!(self.language, Language::C | Language::Cpp),
            _ => false,
        }
    }
}
