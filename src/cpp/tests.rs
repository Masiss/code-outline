use super::parse;
use crate::{ParseResult, ScopeId, SymbolKind};

fn parse_cpp(source: &str) -> ParseResult {
    parse(source)
}

#[test]
fn templates_scopes_ranges_and_function_body_skip() {
    let source = "namespace n { template<class T> struct Box { void f(std::vector<std::vector<T>> x) { struct Local {}; } }; }";
    let parsed = parse_cpp(source);
    let get = |name| {
        parsed
            .declarations
            .iter()
            .find(|item| item.name.text(source) == Some(name))
            .unwrap()
    };
    let ns = get("n");
    let class = get("Box");
    let function = get("f");
    assert_eq!(ns.range.text(source), Some(source));
    assert_eq!(
        class.signature.text(source),
        Some("template<class T> struct Box")
    );
    assert_eq!(
        function.signature.text(source),
        Some("void f(std::vector<std::vector<T>> x)")
    );
    assert_eq!(
        function.range.text(source),
        Some("void f(std::vector<std::vector<T>> x) { struct Local {}; }")
    );
    assert!(
        !parsed
            .declarations
            .iter()
            .any(|item| item.name.text(source) == Some("Local"))
    );
    assert_eq!(
        function.parent_scope.map(ScopeId::index),
        parsed
            .declarations
            .iter()
            .position(|item| item.name.text(source) == Some("Box"))
            .map(|index| index as u32)
    );
    assert_invariants(source, &parsed);
}

#[test]
fn export_macro_names_and_class_access_labels() {
    let source = "class FMT_API file { public: void f(); protected: int value; private: void g(); }; struct FMT_API pipe {};";
    let parsed = parse_cpp(source);
    let file = parsed
        .declarations
        .iter()
        .find(|item| item.name.text(source) == Some("file"))
        .unwrap();
    let pipe = parsed
        .declarations
        .iter()
        .find(|item| item.name.text(source) == Some("pipe"))
        .unwrap();
    let function = parsed
        .declarations
        .iter()
        .find(|item| item.name.text(source) == Some("f"))
        .unwrap();
    assert_eq!(file.kind, SymbolKind::Class);
    assert_eq!(pipe.kind, SymbolKind::Class);
    assert_eq!(function.signature.text(source), Some("void f()"));
    assert_eq!(function.range.text(source), Some("void f();"));
    assert_eq!(
        function.parent_scope.map(ScopeId::index),
        parsed
            .declarations
            .iter()
            .position(|item| item.name.text(source) == Some("file"))
            .map(|index| index as u32)
    );
}

#[test]
fn initializer_call_and_noexcept_do_not_misclassify_function_name() {
    let source = "struct X { int value = make(); void f() noexcept(noexcept(0)) {} };";
    let parsed = parse_cpp(source);
    assert!(
        !parsed
            .declarations
            .iter()
            .any(|item| item.name.text(source) == Some("make"))
    );
    let function = parsed
        .declarations
        .iter()
        .find(|item| item.name.text(source) == Some("f"))
        .unwrap();
    assert_eq!(
        function.signature.text(source),
        Some("void f() noexcept(noexcept(0))")
    );
    assert_eq!(
        function.range.text(source),
        Some("void f() noexcept(noexcept(0)) {}")
    );
}

#[test]
fn raw_prefixed_literals_directives_and_aliases_are_opaque() {
    let source = "#if A\nnamespace n { const char* a=R\"tag(struct Fake { })tag\"; auto b=u8\"class Ghost {}\"; auto c=L'{'; using Alias = std::vector<int>; using namespace std; using X; }\n#endif";
    let parsed = parse_cpp(source);
    assert!(
        parsed
            .declarations
            .iter()
            .any(|item| item.name.text(source) == Some("Alias"))
    );
    assert!(
        !parsed
            .declarations
            .iter()
            .any(|item| matches!(item.name.text(source), Some("Fake" | "Ghost" | "std" | "X")))
    );
    assert!(parsed.diagnostics.is_empty());
}

#[test]
fn attributed_enum_is_not_a_scope_and_root_close_recovers() {
    let source = "enum class [[=fmt::as_identifiers]] named { first, second }; } struct Later {};";
    let parsed = parse_cpp(source);
    let enumeration = parsed
        .declarations
        .iter()
        .find(|item| item.kind == SymbolKind::Enum)
        .unwrap();
    assert_eq!(enumeration.name.text(source), Some("named"));
    assert_eq!(
        enumeration.range.text(source),
        Some("enum class [[=fmt::as_identifiers]] named { first, second };")
    );
    assert_eq!(
        enumeration.signature.text(source),
        Some("enum class [[=fmt::as_identifiers]] named")
    );
    assert_eq!(enumeration.own_scope, None);
    assert!(
        parsed
            .declarations
            .iter()
            .any(|item| item.name.text(source) == Some("Later"))
    );
    let anonymous = parse_cpp("namespace { enum class [[attr]] { one, two }; struct Named {}; }");
    assert!(anonymous.declarations.iter().any(|item| {
        item.name
            .text("namespace { enum class [[attr]] { one, two }; struct Named {}; }")
            == Some("Named")
    }));
    let names = anonymous
        .declarations
        .iter()
        .filter_map(|item| {
            item.name
                .text("namespace { enum class [[attr]] { one, two }; struct Named {}; }")
        })
        .collect::<Vec<_>>();
    assert_eq!(names, ["Named"]);
    assert!(anonymous.diagnostics.is_empty());
}

#[test]
fn malformed_scope_reports_eof() {
    assert!(!parse_cpp("namespace n { struct T {").diagnostics.is_empty());
}

fn assert_invariants(source: &str, parsed: &ParseResult) {
    for (index, item) in parsed.declarations.iter().enumerate() {
        let name = item.name;
        let signature = item.signature;
        let range = item.range;
        assert!(name.text(source).is_some());
        for span in [name, signature, range] {
            assert!(span.start() <= span.end());
            assert!(span.end() as usize <= source.len());
            assert!(source.is_char_boundary(span.start() as usize));
            assert!(source.is_char_boundary(span.end() as usize));
        }
        assert!(range.start() <= name.start() && name.end() <= range.end());
        assert!(range.start() <= signature.start() && signature.end() <= range.end());
        if let Some(scope) = item.own_scope {
            assert_eq!(scope.index(), index as u32);
        }
    }
}

#[test]
fn all_ranges_have_valid_boundaries() {
    let source = "struct S { public: void f(); };";
    assert_invariants(source, &parse_cpp(source));
}

#[test]
fn uppercase_declaration_names_are_not_export_macros() {
    let source = "namespace API { struct HTTP {}; enum class HTTP_CODE { Ok }; }";
    let parsed = parse_cpp(source);
    let names = parsed
        .declarations
        .iter()
        .filter_map(|item| item.name.text(source))
        .collect::<Vec<_>>();
    assert_eq!(names, ["API", "HTTP", "HTTP_CODE"]);
}

// The parser intentionally skips executable bodies and does not expand macros.

#[test]
fn static_assert_destructor_and_parenthesized_function_declarator() {
    let source = "static_assert([] { struct Fake {}; return true; }()); struct X { ~X(); }; int (fileno)(FILE*);";
    let parsed = parse_cpp(source);
    let names = parsed
        .declarations
        .iter()
        .map(|item| (item.kind, item.name.text(source).unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(
        names,
        [
            (SymbolKind::Class, "X"),
            (SymbolKind::Function, "~X"),
            (SymbolKind::Function, "fileno"),
        ]
    );
    assert!(!names.iter().any(|(_, name)| *name == "Fake"));
    assert_invariants(source, &parsed);
}

#[test]
fn standalone_function_like_macros_are_not_indexed_as_functions() {
    let source = "FMT_BEGIN_NAMESPACE template <typename T> using Wrapped = T; FMT_END_NAMESPACE FMT_PRAGMA_CLANG(diagnostic push) FMT_FORMAT_AS(signed char, int); __attribute__((visibility(\"default\"))) int visible(); TEST(Suite, Case) { void fake(); } FMT_API class Public {}; struct Kept {}; class X { X(); ~X(); FMT_METHOD(value); }; class FMT_TYPE { FMT_TYPE(); };";
    let parsed = parse_cpp(source);
    let names = parsed
        .declarations
        .iter()
        .map(|item| (item.kind, item.name.text(source).unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(
        names,
        [
            (SymbolKind::Alias, "Wrapped"),
            (SymbolKind::Function, "visible"),
            (SymbolKind::Class, "Public"),
            (SymbolKind::Class, "Kept"),
            (SymbolKind::Class, "X"),
            (SymbolKind::Function, "X"),
            (SymbolKind::Function, "~X"),
            (SymbolKind::Class, "FMT_TYPE"),
            (SymbolKind::Function, "FMT_TYPE"),
        ]
    );
    assert_invariants(source, &parsed);
}

#[test]
fn namespace_scope_functions_with_return_types_are_kept() {
    let source = "void f(); auto g() -> int; DWORD GetFileSize(); DWORD_PTR GetFileSizePointer(); namespace N { int h(); }";
    let parsed = parse_cpp(source);
    let names = parsed
        .declarations
        .iter()
        .map(|item| (item.kind, item.name.text(source).unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(
        names,
        [
            (SymbolKind::Function, "f"),
            (SymbolKind::Function, "g"),
            (SymbolKind::Function, "GetFileSize"),
            (SymbolKind::Function, "GetFileSizePointer"),
            (SymbolKind::Module, "N"),
            (SymbolKind::Function, "h"),
        ]
    );
}

#[test]
fn non_type_template_comparisons_do_not_swallow_following_declarations() {
    let source = "template <long long Num, long long Den, int N = 0, bool Enabled = (N < 19) && (Num <= max_value<long long>() / 10)> struct count_fractional_digits {}; template <long long Num, long long Den, int N> struct count_fractional_digits<Num, Den, N, false> {}; class tm_writer {};";
    let parsed = parse_cpp(source);
    let names = parsed
        .declarations
        .iter()
        .map(|item| (item.kind, item.name.text(source).unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(
        names,
        [
            (SymbolKind::Class, "count_fractional_digits"),
            (SymbolKind::Class, "count_fractional_digits"),
            (SymbolKind::Class, "tm_writer"),
        ]
    );
    assert_invariants(source, &parsed);
}

#[test]
fn operator_declarators_are_outline_functions() {
    let source = "struct A { friend auto operator==(A a, A b) -> bool; auto operator++() -> A&; explicit operator bool() const; auto operator()(int) -> bool; A& operator=(const A&) = delete; };";
    let parsed = parse_cpp(source);
    let functions = parsed
        .declarations
        .iter()
        .filter(|item| item.kind == SymbolKind::Function)
        .map(|item| item.name.text(source).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        functions,
        [
            "operator==",
            "operator++",
            "operator bool",
            "operator()",
            "operator="
        ]
    );
    assert_invariants(source, &parsed);
}

#[test]
fn operator_calls_in_initializers_are_not_declaration_names() {
    let source = "int operator+(int a, int b); struct A { A& operator=(const A&) = delete; }; auto x = operator+(1, 2); auto y = object.operator+(1, 2);";
    let parsed = parse_cpp(source);
    let functions = parsed
        .declarations
        .iter()
        .filter(|item| item.kind == SymbolKind::Function)
        .map(|item| item.name.text(source).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(functions, ["operator+", "operator="]);
    assert_invariants(source, &parsed);
}

#[test]
fn annotated_enums_use_the_declarator_name_not_attribute_name() {
    let source = "enum class [[=fmt::as_identifiers]] color { red, green, blue }; enum class [[=fmt::as_underlying]] flags { red = 1, blue = 2 };";
    let parsed = parse_cpp(source);
    let enums = parsed
        .declarations
        .iter()
        .filter(|item| item.kind == SymbolKind::Enum)
        .map(|item| item.name.text(source).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(enums, ["color", "flags"]);
    assert_invariants(source, &parsed);
}

#[test]
fn user_defined_literal_operator_names_keep_the_suffix() {
    let source = r#"template <typename S> auto operator""_cf() -> int; auto operator""_a(const char*, unsigned long) -> int; auto operator""_a(const wchar_t*, unsigned long) -> long;"#;
    let parsed = parse_cpp(source);
    let functions = parsed
        .declarations
        .iter()
        .filter(|item| item.kind == SymbolKind::Function)
        .map(|item| item.name.text(source).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        functions,
        ["operator\"\"_cf", "operator\"\"_a", "operator\"\"_a"]
    );
    assert_invariants(source, &parsed);
}

#[test]
fn templated_detection_helpers_are_functions() {
    let source = "template <typename T> class is_map { template <typename U> static auto check(U*) -> typename U::mapped_type; template <typename> static void check(...); };";
    let parsed = parse_cpp(source);
    let functions = parsed
        .declarations
        .iter()
        .filter(|item| item.kind == SymbolKind::Function)
        .map(|item| item.name.text(source).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(functions, ["check", "check"]);
    assert_invariants(source, &parsed);
}

#[test]
fn linkage_blocks_retain_typedefs_and_functions() {
    let source = r#"extern "C" {
  typedef enum { fmt_int = 1, fmt_double } fmt_type;
  typedef struct { fmt_type type; union { int int_value; double real_value; } value; } fmt_arg;
  int fmt_vformat(const char*);
  int fmt_vprint();
}"#;
    let parsed = parse_cpp(source);
    let declarations = parsed
        .declarations
        .iter()
        .map(|item| (item.kind, item.name.text(source).unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(
        declarations,
        [
            (SymbolKind::Alias, "fmt_type"),
            (SymbolKind::Alias, "fmt_arg"),
            (SymbolKind::Function, "fmt_vformat"),
            (SymbolKind::Function, "fmt_vprint"),
        ]
    );
    assert!(parsed.diagnostics.is_empty());
    assert_invariants(source, &parsed);
}

#[test]
fn aggregate_typedef_scans_through_member_semicolons() {
    let source = "typedef struct { int value; union { long wide; int narrow; } data; } Record; struct Later {};";
    let parsed = parse_cpp(source);
    let declarations = parsed
        .declarations
        .iter()
        .map(|item| (item.kind, item.name.text(source).unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(
        declarations,
        [(SymbolKind::Alias, "Record"), (SymbolKind::Class, "Later"),]
    );
    assert_eq!(
        parsed.declarations[0].range.text(source),
        Some("typedef struct { int value; union { long wide; int narrow; } data; } Record;")
    );
    assert_invariants(source, &parsed);
}

#[test]
fn aligned_and_type_expression_fields_are_not_functions() {
    let source = "struct alignas(16) entry {}; struct C { alignas(16) int data; static alignas(32) int aligned; decltype(0) value; static void (*format)(int); C(); ~C(); void run(); decltype(auto) get(); };";
    let parsed = parse_cpp(source);
    let declarations = parsed
        .declarations
        .iter()
        .map(|item| (item.kind, item.name.text(source).unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(
        declarations,
        [
            (SymbolKind::Class, "entry"),
            (SymbolKind::Class, "C"),
            (SymbolKind::Function, "C"),
            (SymbolKind::Function, "~C"),
            (SymbolKind::Function, "run"),
            (SymbolKind::Function, "get"),
        ]
    );
    assert_invariants(source, &parsed);
}

#[test]
fn declaration_macros_are_not_symbols_or_field_functions() {
    let source = r#"
struct shortest_decimal {
  int last_digit FMT_ZMIJ_DEFAULT(0);
  bool has_last_digit FMT_ZMIJ_DEFAULT(false);
};
class FMT_SO_VISIBILITY("default") format_error {};
extern "C" __declspec(dllimport) int __stdcall WriteConsoleW(void*);
"#;
    let parsed = parse_cpp(source);
    let declarations = parsed
        .declarations
        .iter()
        .map(|item| (item.kind, item.name.text(source).unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(
        declarations,
        [
            (SymbolKind::Class, "shortest_decimal"),
            (SymbolKind::Class, "format_error"),
            (SymbolKind::Function, "WriteConsoleW"),
        ]
    );
    assert!(parsed.diagnostics.is_empty());
    assert_invariants(source, &parsed);
}

#[test]
fn function_types_and_direct_initialized_objects_are_not_functions() {
    let source = r#"
        struct Holder {
            std::function<std::string()> type_name_;
            std::function<std::string(std::string &)> func_;
        };
        const TypeValidator<double> Number("NUMBER");
        const FileSizeValidator NonEmptyFile(1, 0);
        const Range PositiveNumber((std::numeric_limits<double>::max)(), "NONNEGATIVE");
        static const std::string label(reinterpret_cast<const char *>(data()));
        std::string make(std::string value);
    "#;
    let parsed = parse_cpp(source);
    let declarations = parsed
        .declarations
        .iter()
        .map(|item| (item.kind, item.name.text(source).unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(
        declarations,
        [
            (SymbolKind::Class, "Holder"),
            (SymbolKind::Function, "make")
        ]
    );
    assert!(parsed.diagnostics.is_empty());
    assert_invariants(source, &parsed);
}

#[test]
fn template_relational_operators_do_not_consume_following_declarations() {
    let sources = [
        r#"template <typename T, enable_if_t<classify<T>::value <= limit, detail::enabler> = detail::dummy>
           bool lexical_conversion(T value); struct After {};"#,
        r#"template <typename T, enable_if_t<classify<T>::value >= 0, detail::enabler> = detail::dummy>
           bool lexical_conversion(T value); struct After {};"#,
    ];
    for source in sources {
        let parsed = parse_cpp(source);
        let declarations = parsed
            .declarations
            .iter()
            .map(|item| (item.kind, item.name.text(source).unwrap()))
            .collect::<Vec<_>>();
        assert_eq!(
            declarations,
            [
                (SymbolKind::Function, "lexical_conversion"),
                (SymbolKind::Class, "After")
            ]
        );
        assert!(parsed.diagnostics.is_empty());
    }
}

#[test]
fn non_type_template_comparisons_in_return_types_keep_functions() {
    let source = r#"
        template <typename T, std::size_t I>
        typename std::enable_if<I == type_count_base<T>::value, int>::type tuple_end();
        template <typename T, std::size_t I>
        typename std::enable_if<I < type_count_base<T>::value, int>::type tuple_continue();
        struct After {};
    "#;
    let parsed = parse_cpp(source);
    let declarations = parsed
        .declarations
        .iter()
        .map(|item| (item.kind, item.name.text(source).unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(
        declarations,
        [
            (SymbolKind::Function, "tuple_end"),
            (SymbolKind::Function, "tuple_continue"),
            (SymbolKind::Class, "After")
        ]
    );
    assert!(parsed.diagnostics.is_empty());
}

#[test]
fn non_type_template_parameters_flow_into_class_members() {
    let source = r#"
        template <std::size_t I>
        struct Length {
            template <typename T>
            typename std::enable_if<I < type_count_base<T>::value, int>::type at();
        };
    "#;
    let parsed = parse_cpp(source);
    let declarations = parsed
        .declarations
        .iter()
        .map(|item| (item.kind, item.name.text(source).unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(
        declarations,
        [(SymbolKind::Class, "Length"), (SymbolKind::Function, "at")]
    );
    assert!(parsed.declarations[1].parent_scope.is_some());
    assert!(parsed.diagnostics.is_empty());
}

#[test]
fn inequality_in_template_return_type_keeps_conversion_function() {
    let source = r#"
        template <class AssignTo, class ConvertTo>
        inline typename std::enable_if<is_mutable_container<ConvertTo>::value ||
            type_count<ConvertTo>::value != type_count_min<ConvertTo>::value, bool>::type
        tuple_type_conversion(std::vector<std::string> &strings, AssignTo &output);
        struct After {};
    "#;
    let parsed = parse_cpp(source);
    let declarations = parsed
        .declarations
        .iter()
        .map(|item| (item.kind, item.name.text(source).unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(
        declarations,
        [
            (SymbolKind::Function, "tuple_type_conversion"),
            (SymbolKind::Class, "After")
        ]
    );
    assert!(parsed.diagnostics.is_empty());
}

#[test]
fn non_type_template_parameter_does_not_hide_recursive_function_template() {
    let source = r#"
        namespace detail {
        template <int N, typename T, typename... Args>
        constexpr auto get([[maybe_unused]] const T& first,
                           [[maybe_unused]] const Args&... rest) -> const auto& {
            if constexpr (N == 0) return first;
            else return detail::get<N - 1>(rest...);
        }
        }
    "#;
    let parsed = parse_cpp(source);
    let module = parsed
        .declarations
        .iter()
        .find(|item| item.name.text(source) == Some("detail"))
        .unwrap();
    let function = parsed
        .declarations
        .iter()
        .find(|item| item.name.text(source) == Some("get"))
        .unwrap();
    assert_eq!(function.kind, SymbolKind::Function);
    assert_eq!(function.parent_scope, module.own_scope);
    assert_eq!(
        function.signature.text(source).unwrap().trim(),
        "template <int N, typename T, typename... Args>\n        constexpr auto get([[maybe_unused]] const T& first,\n                           [[maybe_unused]] const Args&... rest) -> const auto&"
    );
    assert!(parsed.diagnostics.is_empty());
}

#[test]
fn preceding_comments_attach_to_declaration_documentation() {
    let source = "/** Box docs. */\nclass Box {\n    /// Method docs.\n    void value();\n};";
    let parsed = parse_cpp(source);
    let class = parsed
        .declarations
        .iter()
        .find(|item| item.name.text(source) == Some("Box"))
        .unwrap();
    assert_eq!(
        class.documentation.unwrap().text(source),
        Some("/** Box docs. */")
    );
    let method = parsed
        .declarations
        .iter()
        .find(|item| item.name.text(source) == Some("value"))
        .unwrap();
    assert_eq!(
        method.documentation.unwrap().text(source),
        Some("/// Method docs.")
    );
}

#[test]
fn function_template_specializations_are_indexed_with_base_name() {
    let source = "template <class Item> inline Item assign_from_buf(const char* data) { return Item(); }\ntemplate <> inline bool assign_from_buf<bool>(const char* data) { return *data != 0; }\n";
    let parsed = parse_cpp(source);
    let functions = parsed
        .declarations
        .iter()
        .filter(|item| item.kind == SymbolKind::Function)
        .map(|item| {
            (
                item.name.text(source).unwrap_or(""),
                item.signature.text(source).unwrap_or(""),
                item.range.text(source).unwrap_or(""),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(functions.len(), 2);
    assert!(
        functions
            .iter()
            .all(|(name, _, _)| *name == "assign_from_buf")
    );
    assert!(functions.iter().any(|(_, signature, _)| {
        signature.contains("template <> inline bool assign_from_buf<bool>")
    }));
    assert_invariants(source, &parsed);
}

#[test]
fn preprocessor_policy_parses_each_branch_without_condition_evaluation() {
    let source = "#if CONFIG\nint first();\n#else\nint opposite();\n#endif\n#if 0\nint disabled();\n#else\nint fallback();\n#endif\n";
    let parsed = parse_cpp(source);
    let names = parsed
        .declarations
        .iter()
        .filter_map(|item| item.name.text(source))
        .collect::<Vec<_>>();
    assert_eq!(names, ["first", "opposite", "disabled", "fallback"]);
    assert_invariants(source, &parsed);
}
