//! Scope-aware lexical usage analysis with import/export extraction.

use std::collections::{HashMap, VecDeque};

use crate::application::types::ByteRange;
use crate::engine::cancel::CancelToken;
use crate::language::Language;

use super::super::types::{BindingKind, RelationshipDeclaration, RelationshipLimits};
use super::imports::scan_imports;
use super::syntax::{
    BindingToken, c_like_decl_name, catch_binding_name, go_short_binding_names, go_var_names,
    is_brace_language, is_js_like, is_keyword, is_primitive_type, js_brace_starts_function_body,
    js_declarator_names, parameter_names_for_declaration_in_range_into,
    parameter_names_for_declaration_into, python_assignment_names, python_for_names,
    rust_pattern_names,
};
use super::token::{TokenKind, TokenSlice, TokenStream};

/// Compact token-skip mask (one bit per relationship token) replacing a
/// byte-per-token `Vec<bool>`.
pub(super) struct SkippedMask {
    bits: Vec<u64>,
    len: usize,
}

impl SkippedMask {
    pub(super) fn new(len: usize) -> Self {
        Self {
            bits: vec![0; len.div_ceil(64)],
            len,
        }
    }

    pub(super) fn get(&self, index: usize) -> bool {
        self.bits
            .get(index / 64)
            .is_some_and(|word| word & (1u64 << (index % 64)) != 0)
    }

    pub(super) fn set(&mut self, index: usize) {
        if index < self.len
            && let Some(word) = self.bits.get_mut(index / 64)
        {
            *word |= 1u64 << (index % 64);
        }
    }

    pub(super) fn set_range(&mut self, start: usize, end: usize) {
        let end = end.min(self.len);
        for index in start.min(end)..end {
            self.set(index);
        }
    }
}

/// Span-derived declaration-scope name ranges. Keeps one flat range arena and
/// fixed per-declaration offsets instead of a heap allocation per declaration.
/// Runtime-discovered names (Python assignment bindings) go to a small sparse
/// side map so the initial contiguous layout is never rebuilt.
#[derive(Default)]
struct DeclScopeRanges {
    ranges: Vec<ByteRange>,
    decls: Vec<(u32, u32)>,
    extra: HashMap<usize, Vec<ByteRange>>,
}

impl DeclScopeRanges {
    fn with_declarations(count: usize) -> Self {
        Self {
            ranges: Vec::new(),
            decls: vec![(0, 0); count],
            extra: HashMap::new(),
        }
    }

    fn push_initial(&mut self, declaration: usize, range: ByteRange) {
        let start = u32::try_from(self.ranges.len()).unwrap_or(u32::MAX);
        self.ranges.push(range);
        if let Some(slot) = self.decls.get_mut(declaration) {
            if slot.1 == 0 {
                slot.0 = start;
            }
            slot.1 = slot.1.saturating_add(1);
        }
    }

    fn contains_in_decl_slice(&self, declaration: usize, source: &str, name: &str) -> bool {
        let Some(&(start, len)) = self.decls.get(declaration) else {
            return false;
        };
        let start = start as usize;
        let end = start.saturating_add(len as usize).min(self.ranges.len());
        self.ranges[start..end]
            .iter()
            .any(|range| source.get(range.start as usize..range.end as usize) == Some(name))
    }

    fn contains(&self, declaration: usize, source: &str, name: &str) -> bool {
        self.contains_in_decl_slice(declaration, source, name)
            || self.extra.get(&declaration).is_some_and(|ranges| {
                ranges
                    .iter()
                    .any(|range| source.get(range.start as usize..range.end as usize) == Some(name))
            })
    }

    fn push_runtime(&mut self, declaration: usize, range: ByteRange) {
        self.extra.entry(declaration).or_default().push(range);
    }
}

struct Analyzer<'s, 't, 'c> {
    source: &'s str,
    language: Language,
    tokens: TokenSlice<'t>,
    skipped: SkippedMask,
    import_bindings: HashMap<String, ()>,
    decl_scopes: DeclScopeRanges,
    root_bindings: HashMap<String, ()>,
    brace_scopes: Vec<HashMap<String, ()>>,
    brace_scope_starts: Vec<u32>,
    brace_scope_bindings: Vec<Vec<usize>>,
    brace_scope_functions: Vec<bool>,
    bindings: Vec<RawBinding>,
    bindings_truncated: bool,
    max_bindings: usize,
    max_name_bytes: usize,
    declaration_names: Vec<(u32, u32)>,
    decl_ranges: Vec<(u32, u32)>,
    decl_order: Vec<(u32, u32, usize)>,
    decl_stack: Vec<usize>,
    decl_cursor: usize,
    usages: Vec<RawUsage<'s>>,
    site_usages: VecDeque<RawUsage<'s>>,
    usage_consumer: Option<&'c mut dyn FnMut(RawUsage<'s>)>,
    round_depth: usize,
    square_depth: usize,
    nested_ranges: Vec<ByteRange>,
    compute_argument_shape: bool,
    cancel: Option<CancelToken>,
}

mod annotations;
mod args;
mod bindings;
mod control;
mod facts;
mod heritage;
mod nested;
mod nullable;
mod returns;
mod setup;
mod values;

use args::call_argument_shape;
pub(in crate::application::relationship) use facts::{Analysis, RawBinding, RawHint, RawUsage};

impl<'s, 't, 'c> Analyzer<'s, 't, 'c> {
    fn run(&mut self) {
        let language = self.language;
        let source = self.source;
        let tokens = self.tokens;
        let mut at_statement_start = true;
        let mut chain: Vec<&'s str> = Vec::new();
        let mut expect_member = false;
        let mut index = 0usize;
        while index < tokens.len() {
            if index & 1023 == 0 && self.cancel.as_ref().is_some_and(CancelToken::is_cancelled) {
                break;
            }
            let token = tokens.at(index);
            self.advance_declarations(token.start);
            if self.skipped.get(index) {
                chain.clear();
                expect_member = false;
                index += 1;
                continue;
            }
            if token.has_line_break_before() {
                at_statement_start = true;
            }
            if token.kind == TokenKind::Directive {
                chain.clear();
                expect_member = false;
                at_statement_start = true;
                index += 1;
                continue;
            }
            if token.kind == TokenKind::Punct {
                let text = token.text(source);
                match text {
                    "(" => self.round_depth += 1,
                    ")" => self.round_depth = self.round_depth.saturating_sub(1),
                    "[" => self.square_depth += 1,
                    "]" => self.square_depth = self.square_depth.saturating_sub(1),
                    "{" => {
                        if is_brace_language(language) {
                            self.brace_scopes.push(HashMap::new());
                            self.brace_scope_starts.push(token.start);
                            self.brace_scope_bindings.push(Vec::new());
                            self.brace_scope_functions.push(
                                is_js_like(language)
                                    && js_brace_starts_function_body(tokens, source, index),
                            );
                        }
                        chain.clear();
                        expect_member = false;
                        at_statement_start = true;
                        index += 1;
                        continue;
                    }
                    "}" => {
                        if is_brace_language(language) && self.brace_scopes.len() > 1 {
                            self.brace_scopes.pop();
                            self.brace_scope_starts.pop();
                            self.brace_scope_functions.pop();
                            if let Some(indices) = self.brace_scope_bindings.pop() {
                                for index in indices {
                                    if let Some(binding) = self.bindings.get_mut(index) {
                                        binding.scope_range.end = token.end;
                                    }
                                }
                            }
                        }
                        chain.clear();
                        expect_member = false;
                        at_statement_start = true;
                        index += 1;
                        continue;
                    }
                    _ if self.is_qualifier_separator(text) => {
                        if chain.is_empty()
                            && index > 0
                            && let Some(previous) = tokens.get(index - 1)
                            && previous.kind == TokenKind::Punct
                            && matches!(previous.text(source), ")" | "]" | "}")
                        {
                            chain.push("<expr>");
                        }
                        expect_member = !chain.is_empty();
                        index += 1;
                        continue;
                    }
                    _ => {}
                }
                chain.clear();
                expect_member = false;
                at_statement_start = text == ";"
                    || (text == "("
                        && matches!(
                            language,
                            Language::C | Language::Cpp | Language::Java | Language::CSharp
                        ));
                index += 1;
                continue;
            }
            if token.kind != TokenKind::Ident {
                chain.clear();
                expect_member = false;
                at_statement_start = false;
                index += 1;
                continue;
            }
            let word = token.text(source);
            if word == "package" && matches!(language, Language::Go | Language::Java) {
                let mut cursor = index + 1;
                while cursor < tokens.len() {
                    let current = tokens.at(cursor);
                    if current.kind == TokenKind::Punct && current.text(source) == ";" {
                        self.skipped.set(cursor);
                        break;
                    }
                    if cursor > index + 1 && current.has_line_break_before() {
                        break;
                    }
                    self.skipped.set(cursor);
                    cursor += 1;
                }
                chain.clear();
                expect_member = false;
                at_statement_start = false;
                index += 1;
                continue;
            }
            if is_js_like(language) && matches!(word, "let" | "const" | "var") {
                let function_scoped = word == "var";
                let bindings = js_declarator_names(tokens, source, index + 1);
                for binding in &bindings {
                    self.add_binding_kind_scoped(binding, BindingKind::Local, function_scoped);
                }
                if bindings.is_empty() {
                    // No declarators; still skip the keyword as reserved.
                }
                chain.clear();
                expect_member = false;
                at_statement_start = false;
                index += 1;
                continue;
            }
            if language == Language::Rust && matches!(word, "let" | "for") {
                let stop_at_in = word == "for";
                let bindings = rust_pattern_names(tokens, source, index + 1, stop_at_in);
                for binding in &bindings {
                    self.add_binding(binding);
                }
                chain.clear();
                expect_member = false;
                at_statement_start = false;
                index += 1;
                continue;
            }
            if language == Language::Go && matches!(word, "var" | "const") {
                let bindings = go_var_names(tokens, source, index + 1);
                for binding in &bindings {
                    self.add_binding(binding);
                }
                chain.clear();
                expect_member = false;
                at_statement_start = false;
                index += 1;
                continue;
            }
            if language == Language::Go
                && !is_keyword(language, word)
                && let Some(bindings) = go_short_binding_names(tokens, source, index)
            {
                for binding in &bindings {
                    self.add_binding(binding);
                }
                chain.clear();
                expect_member = false;
                at_statement_start = false;
                index += 1;
                continue;
            }
            if language == Language::Python && word == "for" {
                let bindings = python_for_names(tokens, source, index + 1);
                for binding in &bindings {
                    self.add_binding(binding);
                }
                chain.clear();
                expect_member = false;
                at_statement_start = false;
                index += 1;
                continue;
            }
            if language == Language::Python
                && word == "as"
                && let Some(next) = tokens.get(index + 1)
                && next.kind == TokenKind::Ident
            {
                let binding = BindingToken {
                    index: index + 1,
                    name: next.text(source).to_owned(),
                };
                self.add_binding(&binding);
                chain.clear();
                expect_member = false;
                at_statement_start = false;
                index += 1;
                continue;
            }
            if language == Language::Python
                && !is_keyword(language, word)
                && self.round_depth == 0
                && self.square_depth == 0
                && (token.has_line_break_before()
                    || index == 0
                    || tokens.get(index.saturating_sub(1)).is_some_and(|previous| {
                        previous.kind == TokenKind::Punct && previous.text(source) == ";"
                    }))
            {
                let bindings = python_assignment_names(tokens, source, index, true);
                if !bindings.is_empty() {
                    for binding in &bindings {
                        self.add_binding(binding);
                    }
                    chain.clear();
                    expect_member = false;
                    at_statement_start = false;
                    index += 1;
                    continue;
                }
            }
            if language == Language::Python
                && !is_keyword(language, word)
                && tokens
                    .get(index + 1)
                    .is_some_and(|next| next.kind == TokenKind::Punct && next.text(source) == ":=")
            {
                let binding = BindingToken {
                    index,
                    name: word.to_owned(),
                };
                self.add_binding(&binding);
                chain.clear();
                expect_member = false;
                at_statement_start = false;
                index += 1;
                continue;
            }
            if word == "catch" {
                if let Some(binding_index) = catch_binding_name(tokens, source, index, language) {
                    let binding_token = tokens.at(binding_index);
                    let binding = BindingToken {
                        index: binding_index,
                        name: binding_token.text(source).to_owned(),
                    };
                    self.add_binding_kind(&binding, BindingKind::Catch);
                }
                chain.clear();
                expect_member = false;
                at_statement_start = false;
                index += 1;
                continue;
            }
            if matches!(
                language,
                Language::C | Language::Cpp | Language::Java | Language::CSharp
            ) && at_statement_start
                && (!is_keyword(language, word) || is_primitive_type(word))
                && let Some(name_index) = c_like_decl_name(tokens, source, index, language)
            {
                let name_token = tokens.at(name_index);
                let binding = BindingToken {
                    index: name_index,
                    name: name_token.text(source).to_owned(),
                };
                self.add_binding(&binding);
            }
            if is_keyword(language, word) {
                if matches!(word, "self" | "this" | "Self")
                    && matches!(
                        language,
                        Language::Python
                            | Language::Rust
                            | Language::JavaScript
                            | Language::TypeScript
                            | Language::Vue
                            | Language::Svelte
                            | Language::Java
                            | Language::CSharp
                            | Language::Cpp
                    )
                {
                    chain.clear();
                    chain.push(word);
                    expect_member = false;
                    at_statement_start = false;
                    index += 1;
                    continue;
                }
                chain.clear();
                expect_member = false;
                at_statement_start = false;
                index += 1;
                continue;
            }
            let qualified = expect_member && !chain.is_empty();
            let qualifier = if qualified { chain.clone() } else { Vec::new() };
            let qualifier_local = qualified
                && qualifier
                    .first()
                    .is_some_and(|name| self.is_locally_bound(name, token.start));
            let bare_local = !qualified && self.is_locally_bound(word, token.start);
            let qualifier_import = qualified
                && qualifier
                    .first()
                    .is_some_and(|name| self.import_bindings.contains_key(*name));
            let hint = if qualifier_local {
                RawHint::MemberOfLocal
            } else if bare_local {
                RawHint::LocalBinding
            } else if qualifier_import || (!qualified && self.import_bindings.contains_key(word)) {
                RawHint::ImportedCandidate
            } else {
                RawHint::None
            };
            let call = tokens.get(index + 1).is_some_and(|next| {
                next.kind == TokenKind::Punct
                    && next.text(source) == "("
                    && !(language == Language::Python
                        && next.has_line_break_before()
                        && self.round_depth == 0
                        && self.square_depth == 0)
            });
            let (argument_count, argument_literals, argument_spans) =
                if call && self.compute_argument_shape {
                    call_argument_shape(tokens, source, index + 1, language).map_or(
                        (
                            None,
                            crate::application::relationship::types::ArgumentLiterals::empty(),
                            Vec::new(),
                        ),
                        |(count, literals, spans)| (Some(count), literals, spans),
                    )
                } else {
                    (
                        None,
                        crate::application::relationship::types::ArgumentLiterals::empty(),
                        Vec::new(),
                    )
                };
            self.push_usage(RawUsage {
                name: word,
                start: token.start,
                end: token.end,
                qualified,
                qualifier,
                call,
                hint,
                argument_count,
                argument_literals,
                argument_spans,
            });
            if qualified {
                chain.push(word);
            } else {
                chain.clear();
                chain.push(word);
            }
            expect_member = false;
            at_statement_start = false;
            index += 1;
        }
    }
}

mod run;
pub(in crate::application::relationship) use run::analyze;
