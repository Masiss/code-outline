//! Lightweight, source-range-based code outline parsing.
//!
//! This crate is intentionally independent of the indexing engine. The first
//! experimental frontend is Rust; other languages fail explicitly until their
//! own lexer and grammar frontend are implemented.

#[cfg(feature = "analysis")]
pub mod analysis;
pub mod frontends;
#[cfg(feature = "analysis")]
pub mod unified;

mod c;
mod component;
mod cpp;
mod csharp;
mod go;
mod grammar;
mod java;
mod lexer;
mod python;
mod rust;
mod scan;
mod span;

use std::fmt;

/// Languages targeted by the eventual multi-language parser.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Language {
    C,
    Cpp,
    CSharp,
    Go,
    Java,
    JavaScript,
    Python,
    Rust,
    TypeScript,
    Vue,
    Svelte,
}

/// Broad declaration categories shared by indexing consumers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SymbolKind {
    Module,
    Class,
    Interface,
    Enum,
    Function,
    Value,
    Alias,
}

/// Half-open UTF-8 byte range into the original source.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TextRange {
    start: u32,
    end: u32,
}

impl TextRange {
    #[must_use]
    pub const fn start(self) -> u32 {
        self.start
    }

    #[must_use]
    pub const fn end(self) -> u32 {
        self.end
    }

    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.start == self.end
    }

    /// Borrow the text represented by this range, if it is valid for `source`.
    #[must_use]
    pub fn text(self, source: &str) -> Option<&str> {
        source.get(self.start as usize..self.end as usize)
    }

    pub(crate) fn from_usize(start: usize, end: usize) -> Self {
        // The public parser checks source length before constructing ranges.
        Self {
            start: start as u32,
            end: end as u32,
        }
    }
}

/// Index of the declaration that introduces an enclosing scope.
///
/// The index addresses [`ParseResult::declarations`], not a separate scope table.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ScopeId(u32);

impl ScopeId {
    #[must_use]
    pub const fn index(self) -> u32 {
        self.0
    }
}

/// A declaration discovered without constructing a syntax tree.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Declaration {
    pub kind: SymbolKind,
    pub name: TextRange,
    /// Range from the first modifier or declaration keyword through its body or `;`.
    /// Outer attributes are excluded.
    pub range: TextRange,
    /// Header range, including modifiers but excluding outer attributes and bodies.
    pub signature: TextRange,
    pub parent_scope: Option<ScopeId>,
    pub own_scope: Option<ScopeId>,
    /// Raw span of preceding comments. Doc attributes and owner-bound inner docs are
    /// represented separately in [`ParseResult::documentation_fragments`].
    pub documentation: Option<TextRange>,
}

/// Kind of a raw Rust documentation fragment.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DocumentationFragmentKind {
    /// Outer doc comment (`///` or `/** ... */`).
    OuterComment,
    /// Outer doc attribute (`#[doc = ...]`).
    DocAttribute,
    /// Owner-bound inner doc (`//!`, `/*! ... */`, or `#![doc = ...]`).
    InnerDoc,
}

/// A raw documentation fragment emitted by a frontend.
///
/// The range addresses the original source. Decoding comments, string literals,
/// escapes, or inner-doc placement belongs to the adapter layer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DocumentationFragment {
    /// Declaration that owns this fragment, or `None` for crate-level inner docs.
    pub declaration_index: Option<usize>,
    pub range: TextRange,
    pub kind: DocumentationFragmentKind,
}

/// A recoverable parser diagnostic.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Diagnostic {
    pub range: TextRange,
    pub kind: DiagnosticKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DiagnosticKind {
    UnclosedDelimiter,
}

/// Result of parsing one source file.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ParseResult {
    pub declarations: Vec<Declaration>,
    pub documentation_fragments: Vec<DocumentationFragment>,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParseError {
    SourceTooLarge,
    UnsupportedLanguage(Language),
}

impl fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SourceTooLarge => formatter.write_str("source exceeds the 4 GiB range limit"),
            Self::UnsupportedLanguage(language) => {
                write!(formatter, "{language:?} frontend is not implemented")
            }
        }
    }
}

impl std::error::Error for ParseError {}

/// Parse indexable declarations, retaining byte spans rather than owned text.
///
/// No fallback parser is invoked.
pub fn parse_outline(source: &str, language: Language) -> Result<ParseResult, ParseError> {
    if source.len() > u32::MAX as usize {
        return Err(ParseError::SourceTooLarge);
    }
    match language {
        Language::Rust => Ok(rust::parse(source)),
        Language::C => Ok(c::parse(source)),
        Language::Cpp => Ok(cpp::parse(source)),
        Language::CSharp => Ok(csharp::parse(source)),
        Language::Go => Ok(go::parse(source)),
        Language::Java => Ok(java::parse(source)),
        Language::Python => Ok(python::parse(source)),
        Language::JavaScript | Language::TypeScript => Ok(frontends::js_ts::outline::parse(source)),
        Language::Vue | Language::Svelte => Ok(component::parse(source)),
    }
}

#[cfg(test)]
mod tests {
    use super::{Language, SymbolKind, parse_outline};

    #[test]
    fn rust_outline_preserves_nested_scope_and_spans() {
        let source = r#"
/// docs for module
pub mod api {
    pub trait Service {
        fn call(&self, input: &str) -> Result<(), Error>;
    }

    impl Service for Client {
        /// sends a request
        pub fn call(&self, input: &str) -> Result<(), Error> {
            let text = "fn fake() { }";
            if input.is_empty() { return Ok(()); }
            Ok(())
        }
    }

    pub type ResultAlias = Result<(), Error>;
    pub const LIMIT: usize = 4;
}
"#;
        let parsed = parse_outline(source, Language::Rust).expect("Rust parse");
        let named = parsed
            .declarations
            .iter()
            .map(|item| (item.kind, item.name.text(source).unwrap_or("")))
            .collect::<Vec<_>>();
        assert!(named.contains(&(SymbolKind::Module, "api")));
        assert!(named.contains(&(SymbolKind::Interface, "Service")));
        assert!(named.contains(&(SymbolKind::Class, "Client")));
        assert!(named.contains(&(SymbolKind::Function, "call")));
        assert!(named.contains(&(SymbolKind::Alias, "ResultAlias")));
        assert!(named.contains(&(SymbolKind::Value, "LIMIT")));
        let module_index = parsed
            .declarations
            .iter()
            .position(|item| item.name.text(source) == Some("api"))
            .unwrap() as u32;
        let trait_index = parsed
            .declarations
            .iter()
            .position(|item| item.name.text(source) == Some("Service"))
            .unwrap() as u32;
        let call = parsed
            .declarations
            .iter()
            .find(|item| item.name.text(source) == Some("call") && item.parent_scope.is_some())
            .unwrap();
        assert_eq!(
            call.parent_scope.map(super::ScopeId::index),
            Some(trait_index)
        );
        assert_eq!(
            parsed
                .declarations
                .iter()
                .find(|item| item.name.text(source) == Some("LIMIT"))
                .unwrap()
                .parent_scope
                .map(super::ScopeId::index),
            Some(module_index)
        );
        assert!(parsed.diagnostics.is_empty());
        assert!(parsed.declarations.iter().all(|item| {
            item.range.end() as usize <= source.len()
                && item.signature.end() <= item.range.end()
                && item.name.text(source).is_some()
        }));
    }

    #[test]
    fn rust_comments_and_literal_contents_do_not_create_declarations() {
        let source = r####"
/* outer /* fn hidden() {} */ still comment */
fn visible() {
    let raw = r###" impl Hidden { fn ghost() {} } "###;
    let cooked = "struct Phantom;";
}
"####;
        let parsed = parse_outline(source, Language::Rust).expect("Rust parse");
        let names = parsed
            .declarations
            .iter()
            .filter_map(|item| item.name.text(source))
            .collect::<Vec<_>>();
        assert_eq!(names, ["visible"]);
    }

    #[test]
    fn rust_impl_generics_and_local_items_keep_source_ranges() {
        let source = r#"
impl<T> Box<T> where T: Copy {
    fn outer() {
        fn local() {}
        let closure = || { fn nested() {} };
        macro_rules! generated { () => { fn fake() {} } }
        generated!();
    }
}
impl<T> From<T> for Box<T> where T: Copy {
    fn from(value: T) -> Self { Self(value) }
}
"#;
        let parsed = parse_outline(source, Language::Rust).expect("Rust parse");
        let names = parsed
            .declarations
            .iter()
            .filter_map(|item| item.name.text(source))
            .collect::<Vec<_>>();
        assert!(names.contains(&"Box<T>"));
        assert!(names.contains(&"local"));
        assert!(names.contains(&"nested"));
        assert!(names.contains(&"from"));
        assert!(!names.contains(&"fake"));
        for (index, item) in parsed.declarations.iter().enumerate() {
            if let Some(scope) = item.own_scope {
                assert_eq!(scope.index(), index as u32);
            }
        }
    }

    #[test]
    fn rust_lifetimes_unicode_names_and_docs_are_spans() {
        let source = "/// documentation\npub fn café<'a>(value: &'a str) -> &'a str { value }\n";
        let parsed = parse_outline(source, Language::Rust).expect("Rust parse");
        let Some(function) = parsed.declarations.first() else {
            panic!("expected one function declaration");
        };
        assert_eq!(function.name.text(source), Some("café"));
        assert_eq!(
            function.documentation.and_then(|range| range.text(source)),
            Some("/// documentation")
        );
        assert!(parsed.diagnostics.is_empty());
    }

    #[test]
    fn rust_literals_macros_extern_blocks_and_signature_spans() {
        let source = r###"
#[inline]
pub unsafe extern "C" fn exported() {
    let byte = b'\x7b';
    let escaped = '\'';
    let scalar = '\u{7b}';
    let escaped_text = "\x66n fake_escaped() {}";
    let c_raw = cr##"fn fake_c() {}"##;
    let byte_raw = br#"fn fake_byte() {}"#;
    macro_rules! make { ($name:ident) => {{ fn fake_macro() {} }} }
    make!(ignored);
}
extern "C" {
    pub fn foreign_call(value: u32);
}
"###;
        let parsed = parse_outline(source, Language::Rust).expect("Rust parse");
        let named = parsed
            .declarations
            .iter()
            .filter_map(|item| item.name.text(source))
            .collect::<Vec<_>>();
        assert!(named.contains(&"exported"));
        assert!(named.contains(&"foreign_call"));
        assert!(!named.iter().any(|name| name.starts_with("fake_")));
        let exported = parsed
            .declarations
            .iter()
            .find(|item| item.name.text(source) == Some("exported"))
            .unwrap();
        assert_eq!(
            exported.signature.text(source),
            Some("pub unsafe extern \"C\" fn exported()")
        );
        assert!(exported.range.text(source).is_some_and(|text| {
            text.starts_with("pub unsafe extern \"C\" fn exported()") && text.ends_with('}')
        }));
        assert!(parsed.diagnostics.is_empty());
    }

    #[test]
    fn rust_outer_comment_spans_attach_but_inner_docs_do_not_attach_forward() {
        let source = "// ordinary line\n/* ordinary block */\n/// outer doc\n//// four-slash comment\nfn documented() {}\n//! crate inner doc\nfn after_inner() {}\nmod owner {\n    //! owner inner doc\n    fn nested() {}\n}\n";
        let parsed = parse_outline(source, Language::Rust).expect("Rust parse");
        let documented = parsed
            .declarations
            .iter()
            .find(|item| item.name.text(source) == Some("documented"))
            .unwrap();
        assert_eq!(
            documented
                .documentation
                .and_then(|range| range.text(source)),
            Some("// ordinary line\n/* ordinary block */\n/// outer doc\n//// four-slash comment")
        );
        for name in ["after_inner", "owner", "nested"] {
            let item = parsed
                .declarations
                .iter()
                .find(|item| item.name.text(source) == Some(name))
                .unwrap();
            assert_eq!(
                item.documentation, None,
                "inner docs must not attach to {name}"
            );
        }
    }

    #[test]
    fn rust_comment_inside_function_body_does_not_leak_to_following_docs() {
        let source = "fn first() {\n    // body comment\n}\n// preceding line\nfn second() {}\n";
        let parsed = parse_outline(source, Language::Rust).expect("Rust parse");
        let second = parsed
            .declarations
            .iter()
            .find(|item| item.name.text(source) == Some("second"))
            .unwrap();
        assert_eq!(
            second.documentation.and_then(|range| range.text(source)),
            Some("// preceding line")
        );
        assert!(
            parsed
                .documentation_fragments
                .iter()
                .all(|fragment| fragment.kind != super::DocumentationFragmentKind::OuterComment)
        );
    }

    #[test]
    fn rust_documentation_fragments_cover_outer_attrs_inner_docs_and_escapes() {
        let source = r####"//! crate inner
//! second line
/// outer one
/** outer two */
#[doc = "escaped \"quoted\" \u{1F980}"]
#[doc = r#"raw "doc""#]
#[doc(hidden)]
pub fn documented() {}

mod owner {
    //! module inner
    #![doc = "module attr"]
    /*! block inner */
    /// nested outer
    fn nested() {}
}

fn body() {
    //! ignored function inner
    #![doc = "ignored function attr"]
    /// local outer
    fn local() {}
}
"####;
        let parsed = parse_outline(source, Language::Rust).expect("Rust parse");
        let index_of = |name: &str| {
            parsed
                .declarations
                .iter()
                .position(|item| item.name.text(source) == Some(name))
                .unwrap_or_else(|| panic!("missing {name}"))
        };
        let documented = index_of("documented");
        let owner = index_of("owner");
        let nested = index_of("nested");
        let local = index_of("local");
        let fragments = parsed
            .documentation_fragments
            .iter()
            .map(|fragment| {
                (
                    fragment.declaration_index,
                    fragment.kind,
                    fragment.range.text(source).unwrap_or(""),
                )
            })
            .collect::<Vec<_>>();
        assert!(fragments.contains(&(
            None,
            super::DocumentationFragmentKind::InnerDoc,
            "//! crate inner"
        )));
        assert!(fragments.contains(&(
            None,
            super::DocumentationFragmentKind::InnerDoc,
            "//! second line"
        )));
        assert!(fragments.contains(&(
            Some(documented),
            super::DocumentationFragmentKind::OuterComment,
            "/// outer one"
        )));
        assert!(fragments.contains(&(
            Some(documented),
            super::DocumentationFragmentKind::OuterComment,
            "/** outer two */"
        )));
        assert!(fragments.contains(&(
            Some(documented),
            super::DocumentationFragmentKind::DocAttribute,
            "#[doc = \"escaped \\\"quoted\\\" \\u{1F980}\"]"
        )));
        assert!(fragments.iter().any(|(owner_index, kind, text)| {
            *owner_index == Some(documented)
                && *kind == super::DocumentationFragmentKind::DocAttribute
                && text.starts_with("#[doc = r#")
        }));
        assert!(
            !fragments
                .iter()
                .any(|(_, _, text)| text.contains("doc(hidden)"))
        );
        assert!(fragments.contains(&(
            Some(owner),
            super::DocumentationFragmentKind::InnerDoc,
            "//! module inner"
        )));
        assert!(fragments.contains(&(
            Some(owner),
            super::DocumentationFragmentKind::InnerDoc,
            "/*! block inner */"
        )));
        assert!(fragments.contains(&(
            Some(owner),
            super::DocumentationFragmentKind::InnerDoc,
            "#![doc = \"module attr\"]"
        )));
        assert!(fragments.contains(&(
            Some(nested),
            super::DocumentationFragmentKind::OuterComment,
            "/// nested outer"
        )));
        assert!(
            !fragments
                .iter()
                .any(|(_, _, text)| text.contains("ignored function"))
        );
        assert!(fragments.contains(&(
            Some(local),
            super::DocumentationFragmentKind::OuterComment,
            "/// local outer"
        )));
        // Existing documentation spans stay comment-based and do not absorb attributes.
        let function = &parsed.declarations[documented];
        assert_eq!(
            function.documentation.and_then(|range| range.text(source)),
            Some("/// outer one\n/** outer two */")
        );
        assert!(parsed.diagnostics.is_empty());
    }

    #[test]
    fn malformed_rust_returns_partial_outline_and_diagnostic() {
        let parsed =
            parse_outline("mod broken { fn visible() {", Language::Rust).expect("Rust parse");
        assert!(
            parsed
                .declarations
                .iter()
                .any(|item| item.name.text("mod broken { fn visible() {") == Some("visible"))
        );
        assert!(
            parsed
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.kind == super::DiagnosticKind::UnclosedDelimiter)
        );
    }

    #[test]
    fn c_postfix_attributes_do_not_create_bogus_aliases() {
        let source = "struct S { int x; } __attribute__((packed));";
        let parsed = parse_outline(source, Language::C).expect("C parse");
        let names = parsed
            .declarations
            .iter()
            .map(|item| item.name.text(source).unwrap_or(""))
            .collect::<Vec<_>>();
        assert_eq!(names, ["S", "x"]);
    }

    #[test]
    fn go_interface_method_keeps_interface_literal_return_range() {
        let go = "package p\ntype Reader interface {\nApply(fn func()) interface{}\n}\n";
        let parsed = parse_outline(go, Language::Go).expect("Go parse");
        let apply = parsed
            .declarations
            .iter()
            .find(|item| item.name.text(go) == Some("Apply"))
            .expect("Apply method");
        assert_eq!(apply.range.text(go), Some("Apply(fn func()) interface{}"));
    }

    #[test]
    fn c_struct_and_union_declarations_attach_preceding_comments() {
        let source = "/** Searchable documentation. */\nstruct Service {};\n/** Union docs. */\ntypedef union { int a; float b; } Value;\n";
        let parsed = parse_outline(source, Language::C).expect("C parse");
        let doc = |name: &str| {
            parsed
                .declarations
                .iter()
                .find(|item| item.name.text(source) == Some(name))
                .and_then(|item| item.documentation)
                .and_then(|range| range.text(source))
        };
        assert_eq!(doc("Service"), Some("/** Searchable documentation. */"));
        assert_eq!(doc("Value"), Some("/** Union docs. */"));
    }

    #[test]
    fn rust_const_initializers_with_angle_tokens_and_static_mut_do_not_swallow_items() {
        let source = r#"
pub const SHIFTED: usize = 2 << 20;
pub const BLOCKED: &str = {
    let mut i = 0;
    while i < 4 { i += 1; }
    "ok"
};
pub static mut EXTENSION: Option<usize> = None;
pub fn after() -> Option<usize> { EXTENSION }
"#;
        let parsed = parse_outline(source, Language::Rust).expect("Rust parse");
        let names = parsed
            .declarations
            .iter()
            .filter_map(|item| item.name.text(source))
            .collect::<Vec<_>>();
        assert_eq!(names, ["SHIFTED", "BLOCKED", "EXTENSION", "after"]);
        assert!(parsed.diagnostics.is_empty());
    }

    #[test]
    fn supported_languages_all_parse() {
        for (language, source) in [
            (Language::C, "int main(void) { return 0; }"),
            (Language::Cpp, "int main() { return 0; }"),
            (Language::CSharp, "class C {}"),
            (Language::Go, "package main\nfunc main() {}"),
            (Language::Java, "class J {}"),
            (Language::JavaScript, "function f() {}"),
            (Language::Python, "def f():\n    pass\n"),
            (Language::Rust, "fn main() {}"),
            (Language::TypeScript, "function f(): void {}"),
            (Language::Vue, "<script>function f() {}</script>"),
            (Language::Svelte, "<script>function f() {}</script>"),
        ] {
            assert!(parse_outline(source, language).is_ok(), "{language:?}");
        }
    }
}
