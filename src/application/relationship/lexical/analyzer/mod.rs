//! Scope-aware lexical usage analysis with import/export extraction.

use std::collections::HashMap;

use crate::language::Language;

use super::super::types::{
    RelationshipDeclaration, RelationshipExport, RelationshipImport, RelationshipLimits,
};
use super::imports::scan_imports;
use super::syntax::{
    BindingToken, c_like_decl_name, catch_binding_name, go_short_binding_names, go_var_names,
    is_brace_language, is_js_like, is_keyword, js_declarator_names, parameter_names,
    python_assignment_names, python_for_names, rust_pattern_names,
};
use super::token::{Token, TokenKind, tokenize};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::application::relationship) enum RawHint {
    None,
    LocalBinding,
    ImportedCandidate,
    MemberOfLocal,
}

#[derive(Clone, Debug)]
pub(in crate::application::relationship) struct RawUsage<'a> {
    pub name: &'a str,
    pub start: u32,
    pub end: u32,
    pub qualified: bool,
    pub qualifier: Vec<&'a str>,
    pub call: bool,
    pub hint: RawHint,
}

pub(in crate::application::relationship) struct Analysis<'a> {
    pub usages: Vec<RawUsage<'a>>,
    pub imports: Vec<RelationshipImport>,
    pub exports: Vec<RelationshipExport>,
    pub imports_truncated: bool,
    pub exports_truncated: bool,
}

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
    declaration_names: Vec<(u32, u32)>,
    decl_ranges: Vec<(u32, u32)>,
    decl_order: Vec<(u32, u32, usize)>,
    decl_stack: Vec<usize>,
    decl_cursor: usize,
    usages: Vec<RawUsage<'s>>,
    round_depth: usize,
    square_depth: usize,
}

mod bindings;

impl<'s, 't> Analyzer<'s, 't> {
    fn new(
        source: &'s str,
        language: Language,
        tokens: &'t [Token],
        declarations: &[RelationshipDeclaration],
        mut skipped: Vec<bool>,
        import_bindings: HashMap<String, ()>,
    ) -> Self {
        let mut declaration_names: Vec<(u32, u32)> = declarations
            .iter()
            .map(|declaration| (declaration.name_range.start, declaration.name_range.end))
            .collect();
        declaration_names.sort_unstable();
        declaration_names.dedup();
        let decl_ranges: Vec<(u32, u32)> = declarations
            .iter()
            .map(|declaration| (declaration.range.start, declaration.range.end))
            .collect();
        let mut decl_order: Vec<(u32, u32, usize)> = declarations
            .iter()
            .enumerate()
            .map(|(index, declaration)| (declaration.range.start, declaration.range.end, index))
            .collect();
        decl_order.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.cmp(&a.1)));
        let mut decl_scopes: Vec<Vec<Binding>> =
            (0..declarations.len()).map(|_| Vec::new()).collect();
        let mut parameter_ranges: Vec<(u32, u32)> = Vec::new();
        for (index, declaration) in declarations.iter().enumerate() {
            for (name, start, end) in parameter_names(source, language, declaration) {
                decl_scopes[index].push(Binding {
                    name,
                    from: declaration.range.start,
                });
                parameter_ranges.push((start, end));
            }
        }
        parameter_ranges.sort_unstable();
        if !parameter_ranges.is_empty() {
            let mut cursor = 0usize;
            for (token_index, token) in tokens.iter().enumerate() {
                while cursor < parameter_ranges.len() && parameter_ranges[cursor].1 <= token.start {
                    cursor += 1;
                }
                if let Some(&(start, end)) = parameter_ranges.get(cursor)
                    && token.start < end
                    && token.end > start
                {
                    skipped[token_index] = true;
                }
            }
        }
        Self {
            source,
            language,
            tokens,
            skipped,
            import_bindings,
            decl_scopes,
            root_bindings: Vec::new(),
            brace_scopes: vec![Vec::new()],
            declaration_names,
            decl_ranges,
            decl_order,
            decl_stack: Vec::new(),
            decl_cursor: 0,
            usages: Vec::new(),
            round_depth: 0,
            square_depth: 0,
        }
    }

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
                        }
                        chain.clear();
                        expect_member = false;
                        at_statement_start = true;
                        index += 1;
                        continue;
                    }
                    _ if self.is_qualifier_separator(text) => {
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
                    self.add_binding(&binding);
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
                && !is_keyword(language, word)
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
            let call = tokens
                .get(index + 1)
                .is_some_and(|next| next.kind == TokenKind::Punct && next.text(source) == "(");
            self.usages.push(RawUsage {
                name: word,
                start: token.start,
                end: token.end,
                qualified,
                qualifier,
                call,
                hint,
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
    );
    analyzer.run();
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
    Analysis {
        usages,
        imports,
        exports,
        imports_truncated,
        exports_truncated,
    }
}
