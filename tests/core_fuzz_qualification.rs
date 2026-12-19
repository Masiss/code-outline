use code_outline::engine::budget::ParseLimits;
use code_outline::engine::frontend::{ParsePlan, parse};
use code_outline::engine::registry::find;
use code_outline::engine::tree::lossless_yield;

fn check_source(language: &str, source: &str) {
    let frontend = find(language).expect("frontend");
    let first = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("default limits parse");
    first.tree.validate_lossless(source).unwrap();
    assert_eq!(lossless_yield(&first.tree, source).as_deref(), Some(source));
    let second = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("second parse");
    assert_eq!(
        first.tree.structural_dump(),
        second.tree.structural_dump(),
        "non-deterministic parse for {language}: {source:?}"
    );
    assert_eq!(first.diagnostics, second.diagnostics);
    assert_eq!(first.opaque_regions, second.opaque_regions);
    let mut last_end = 0u32;
    for region in &first.opaque_regions {
        assert!(region.span.start >= last_end, "opaque regions overlap");
        assert!(region.span.start <= region.span.end);
        assert!(source.is_char_boundary(region.span.start as usize));
        assert!(source.is_char_boundary(region.span.end as usize));
        assert!((region.span.end as usize) <= source.len());
        last_end = region.span.end;
    }
    for limits in [
        ParseLimits {
            max_steps: 3,
            ..ParseLimits::default()
        },
        ParseLimits {
            max_tokens: 3,
            ..ParseLimits::default()
        },
        ParseLimits {
            max_nodes: 3,
            ..ParseLimits::default()
        },
        ParseLimits {
            max_depth: 2,
            ..ParseLimits::default()
        },
        ParseLimits {
            max_recovery_attempts: 1,
            ..ParseLimits::default()
        },
        ParseLimits {
            max_diagnostics: 0,
            ..ParseLimits::default()
        },
    ] {
        let limited = parse(frontend, source, ParsePlan::FullSyntax, limits).unwrap();
        limited.tree.validate_lossless(source).unwrap();
        assert_eq!(
            lossless_yield(&limited.tree, source).as_deref(),
            Some(source)
        );
        assert!(limited.diagnostics.len() <= limits.max_diagnostics as usize);
        if matches!(
            limited.status,
            code_outline::engine::diagnostics::ParseStatus::Complete
        ) {
            assert!(limited.work.steps <= limits.max_steps);
        }
    }
}

#[test]
fn deterministic_malformed_and_unicode_fuzz_preserves_losslessness() {
    const ATOMS: &[&str] = &[
        "function",
        "class",
        "const",
        "let",
        "var",
        "def",
        "return",
        "if",
        "else",
        "for",
        "while",
        "try",
        "catch",
        "finally",
        "import",
        "export",
        "from",
        "as",
        "async",
        "await",
        "match",
        "case",
        "lambda",
        "yield",
        "pass",
        "with",
        "class C:",
        "function f(",
        "{",
        "}",
        "(",
        ")",
        "[",
        "]",
        ":",
        ";",
        ",",
        ".",
        "=",
        "+",
        "-",
        "*",
        "/",
        "=>",
        "\n",
        "\r\n",
        "  ",
        "\t",
        "//comment\n",
        "/* doc */",
        "# comment\n",
        "\"str\"",
        "'str'",
        "`tpl ${x}`",
        "/re/g",
        "<div/>",
        "名称",
        "🌍",
        "\u{2028}",
        "\u{2029}",
        "\0",
        "\u{feff}",
        "0x1f",
        "1.2e3",
        "\\",
        "_",
        "$",
        "@",
        "abstract",
        "interface",
        "type",
        "enum",
        "namespace",
        "?.",
        "?.[",
        "async for",
        "f\"{x}\"",
        "f'{a if b else c}'",
        ":=",
        "yield*",
        "with (",
        "except*",
        "match ",
        "case ",
    ];
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = || {
        state ^= state << 7;
        state ^= state >> 9;
        state = state.wrapping_mul(0x2545_f491_4f6c_dd1d);
        state
    };
    for case in 0..1200 {
        let count = (next() as usize % 14) + 1;
        let mut source = String::new();
        for _ in 0..count {
            source.push_str(ATOMS[next() as usize % ATOMS.len()]);
        }
        let language = if case % 2 == 0 {
            "javascript"
        } else {
            "python"
        };
        if std::env::var_os("TRACE_FUZZ").is_some() {
            eprintln!("case={case} language={language} source={source:?}");
        }
        check_source(language, &source);
        if case % 7 == 0 {
            // Arbitrary valid UTF-8 byte chunks also exercise lexical recovery.
            let mut arbitrary = String::new();
            for _ in 0..(next() % 40) {
                let scalar = match next() % 6 {
                    0 => char::from_u32((next() % 0x80) as u32).unwrap(),
                    1 => ['\n', '\r', '\t', '\0', ' ', '{', '}', '(', ')', ':', ';']
                        [next() as usize % 10],
                    _ => char::from_u32((next() % 0x2fff) as u32)
                        .filter(|c| !c.is_control())
                        .unwrap_or('世'),
                };
                arbitrary.push(scalar);
            }
            check_source(language, &arbitrary);
        }
    }
}

#[test]
fn adversarial_nesting_and_recovery_limits_fail_bounded() {
    use code_outline::engine::diagnostics::ParseStatus;
    use code_outline::engine::tree::lossless_yield;

    let js_unary = format!("const x = {}a;", "!".repeat(20_000));
    let js = find("javascript").unwrap();
    let limited = parse(
        js,
        &js_unary,
        ParsePlan::FullSyntax,
        ParseLimits {
            max_depth: u32::MAX,
            ..ParseLimits::default()
        },
    )
    .unwrap();
    assert!(
        matches!(
            limited.status,
            ParseStatus::ResourceExceeded("max_depth" | "max_nodes" | "max_steps")
        ),
        "{:?}",
        limited.status
    );
    limited.tree.validate_lossless(&js_unary).unwrap();
    assert_eq!(
        lossless_yield(&limited.tree, &js_unary).as_deref(),
        Some(js_unary.as_str())
    );

    let py_unary = format!("value = {}x\n", "not ".repeat(20_000));
    let py = find("python").unwrap();
    let limited = parse(
        py,
        &py_unary,
        ParsePlan::FullSyntax,
        ParseLimits {
            max_depth: u32::MAX,
            ..ParseLimits::default()
        },
    )
    .unwrap();
    assert!(
        matches!(
            limited.status,
            ParseStatus::ResourceExceeded("max_depth" | "max_nodes" | "max_steps")
        ),
        "{:?}",
        limited.status
    );
    limited.tree.validate_lossless(&py_unary).unwrap();

    let malformed = "if ({ function ( else while ( ;";
    let recovery_limited = parse(
        js,
        malformed,
        ParsePlan::FullSyntax,
        ParseLimits {
            max_recovery_attempts: 1,
            ..ParseLimits::default()
        },
    )
    .unwrap();
    assert!(
        matches!(
            recovery_limited.status,
            ParseStatus::ResourceExceeded("max_recovery_attempts") | ParseStatus::Partial(_)
        ),
        "{:?}",
        recovery_limited.status
    );
    recovery_limited.tree.validate_lossless(malformed).unwrap();
}

#[test]
fn object_method_shorthand_and_schema_are_lossless() {
    use code_outline::engine::tree::lossless_yield;
    let source = "const obj = { method(a) { return a + 1; }, value: 2 };\n";
    let result = parse(
        find("javascript").unwrap(),
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert!(
        result.status.is_success(),
        "{:?} {:?}",
        result.status,
        result.diagnostics
    );
    result.tree.validate_lossless(source).unwrap();
    result
        .tree
        .validate_schema(find("javascript").unwrap().spec())
        .unwrap();
    assert_eq!(
        lossless_yield(&result.tree, source).as_deref(),
        Some(source)
    );
}
