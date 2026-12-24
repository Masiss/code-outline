//! Scope-aware lexical usage analysis with import/export extraction.

use std::collections::HashMap;

use crate::application::types::ByteRange;
use crate::language::Language;

use super::super::types::{BindingKind, RelationshipDeclaration, RelationshipLimits};
use super::imports::scan_imports;
use super::syntax::{
    BindingToken, c_like_decl_name, catch_binding_name, go_short_binding_names, go_var_names,
    is_brace_language, is_js_like, is_keyword, is_primitive_type, js_declarator_names,
    parameter_names, python_assignment_names, python_for_names, rust_pattern_names,
};
use super::token::{Token, TokenKind, tokenize};

struct Binding {
    name: String,
    from: u32,
}

struct Analyzer<'s, 't> {
    source: &'s str,
    language: Language,
    tokens: &'t [Token],
    skipped: Vec<bool>,
    import_bindings: HashMap<String, ()>,
    decl_scopes: Vec<Vec<Binding>>,
    root_bindings: Vec<Binding>,
    brace_scopes: Vec<Vec<Binding>>,
    brace_scope_starts: Vec<u32>,
    brace_scope_bindings: Vec<Vec<usize>>,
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
    round_depth: usize,
    square_depth: usize,
    nested_ranges: Vec<ByteRange>,
}

mod annotations;
mod args;
mod bindings;
mod control;
mod facts;
mod heritage;
mod nested;
mod returns;
mod setup;
mod values;

use args::call_argument_shape;
pub(in crate::application::relationship) use facts::{Analysis, RawBinding, RawHint, RawUsage};

impl<'s, 't> Analyzer<'s, 't> {
    fn run(&mut self) {
        let language = self.language;
        let source = self.source;
        let tokens = self.tokens;
        let mut at_statement_start = true;
        let mut chain: Vec<&'s str> = Vec::new();
        let mut expect_member = false;
        let mut index = 0usize;
        while index < tokens.len() {
            let token = tokens[index];
            self.advance_declarations(token.start);
            if self.skipped[index] {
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
                            self.brace_scopes.push(Vec::new());
                            self.brace_scope_starts.push(token.start);
                            self.brace_scope_bindings.push(Vec::new());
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
                    let current = tokens[cursor];
                    if current.kind == TokenKind::Punct && current.text(source) == ";" {
                        self.skipped[cursor] = true;
                        break;
                    }
                    if cursor > index + 1 && current.has_line_break_before() {
                        break;
                    }
                    self.skipped[cursor] = true;
                    cursor += 1;
                }
                chain.clear();
                expect_member = false;
                at_statement_start = false;
                index += 1;
                continue;
            }
            if is_js_like(language) && matches!(word, "let" | "const" | "var") {
                let bindings = js_declarator_names(tokens, source, index + 1);
                for binding in &bindings {
                    self.add_binding(binding);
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
                    let binding_token = tokens[binding_index];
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
                let name_token = tokens[name_index];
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
            let (argument_count, argument_literals, argument_spans) = if call {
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
            self.usages.push(RawUsage {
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

pub(in crate::application::relationship) fn analyze<'a>(
    source: &'a str,
    language: Language,
    declarations: &[RelationshipDeclaration],
    limits: RelationshipLimits,
    annotate_semantics: bool,
) -> Analysis<'a> {
    let stream = tokenize(source, language);
    let tokens = &stream.tokens;
    let import_scan = scan_imports(source, language, &stream);
    let mut import_bindings: HashMap<String, ()> = HashMap::new();
    for import in &import_scan.imports {
        if let Some(local) = &import.local_name {
            import_bindings.insert(local.clone(), ());
        }
    }
    let mut imports = Vec::new();
    let mut imports_truncated = false;
    for import in &import_scan.imports {
        if imports.len() >= limits.max_imports_per_file {
            imports_truncated = true;
            break;
        }
        let long_name = import.specifier.len() > limits.max_name_bytes
            || import
                .imported_name
                .as_ref()
                .is_some_and(|name| name.len() > limits.max_name_bytes)
            || import
                .local_name
                .as_ref()
                .is_some_and(|name| name.len() > limits.max_name_bytes);
        if long_name {
            imports_truncated = true;
            continue;
        }
        if import.kind == super::super::types::RelationshipImportKind::SideEffect
            || import.local_name.is_none()
        {
            // Still retained as a side-effect/include fact below.
        }
        imports.push(import.clone());
    }
    let mut exports = Vec::new();
    let mut exports_truncated = false;
    for export in &import_scan.exports {
        if exports.len() >= limits.max_exports_per_file {
            exports_truncated = true;
            break;
        }
        let long_name = export.exported_name.len() > limits.max_name_bytes
            || export
                .name
                .as_ref()
                .is_some_and(|name| name.len() > limits.max_name_bytes)
            || export
                .specifier
                .as_ref()
                .is_some_and(|specifier| specifier.len() > limits.max_name_bytes);
        if long_name {
            exports_truncated = true;
            continue;
        }
        exports.push(export.clone());
    }
    let mut skipped = vec![false; tokens.len()];
    for (start, end) in &import_scan.skipped {
        let start = (*start).min(skipped.len());
        let end = (*end).min(skipped.len());
        for slot in &mut skipped[start..end] {
            *slot = true;
        }
    }
    let mut analyzer = Analyzer::new(
        source,
        language,
        tokens,
        declarations,
        skipped,
        import_bindings,
        limits,
    );
    analyzer.run();
    let mut nested_ranges = std::mem::take(&mut analyzer.nested_ranges);
    nested::collect_closure_ranges(source, language, tokens, declarations, &mut nested_ranges);
    let (returns, return_expressions, returns_truncated) = if annotate_semantics {
        returns::collect_returns(source, language, tokens, declarations, &nested_ranges)
    } else {
        (Vec::new(), Vec::new(), false)
    };
    let mut site_usages = Vec::new();
    for import in &imports {
        if let Some(range) = import.name_range
            && let Some(name) = source.get(range.start as usize..range.end as usize)
            && !name.is_empty()
            && name.len() <= limits.max_name_bytes
        {
            site_usages.push(RawUsage {
                name,
                start: range.start,
                end: range.end,
                qualified: false,
                qualifier: Vec::new(),
                call: false,
                hint: RawHint::ImportedCandidate,
                argument_count: None,
                argument_literals: crate::application::relationship::types::ArgumentLiterals::empty(
                ),
                argument_spans: Vec::new(),
            });
        }
    }
    site_usages.sort_by_key(|usage| usage.start);
    let mut main = analyzer.usages.into_iter().peekable();
    let mut site = site_usages.into_iter().peekable();
    let mut usages = Vec::with_capacity(main.len() + site.len());
    while let (Some(left), Some(right)) = (main.peek(), site.peek()) {
        if left.start <= right.start {
            usages.push(main.next().expect("peeked"));
        } else {
            usages.push(site.next().expect("peeked"));
        }
    }
    usages.extend(main);
    usages.extend(site);
    let mut bindings = analyzer.bindings;
    bindings.sort_by_key(|binding| (binding.range.start, binding.range.end));
    annotations::annotate_bindings(source, language, tokens, &mut bindings);
    let declaration_types =
        annotations::annotate_declarations(source, language, tokens, declarations);
    let variables =
        annotations::collect_variable_facts(source, language, tokens, &bindings, declarations);
    let (flow, unreachable, assignments, heritage, semantics_truncated) = if annotate_semantics {
        let (assignments, assignments_truncated) =
            values::collect_assignments(source, language, tokens, &bindings, declarations);
        let control = control::collect_control_flow(source, language, tokens, declarations);
        let (heritage, heritage_truncated) =
            heritage::collect_heritage(source, language, tokens, declarations);
        values::infer_argument_types(
            source,
            tokens,
            &bindings,
            declarations,
            &variables,
            &assignments,
            &mut usages,
        );
        (
            control.flow,
            control.unreachable,
            assignments,
            heritage,
            returns_truncated || control.truncated || assignments_truncated || heritage_truncated,
        )
    } else {
        (
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            returns_truncated,
        )
    };
    Analysis {
        usages,
        imports,
        exports,
        bindings,
        returns,
        return_expressions,
        declaration_types,
        variables,
        flow,
        unreachable,
        assignments,
        heritage,
        imports_truncated,
        exports_truncated,
        bindings_truncated: analyzer.bindings_truncated,
        semantics_truncated,
    }
}
