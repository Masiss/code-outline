use code_outline::engine::budget::ParseLimits;
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::frontends::{javascript, python};
use code_outline::engine::lex_incremental::LexDocument;
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;

fn js_frontend() -> &'static dyn Frontend {
    javascript::frontend()
}

fn py_frontend() -> &'static dyn Frontend {
    python::frontend()
}

fn assert_documents_equal(left: &LexDocument, right: &LexDocument, label: &str) {
    assert_eq!(left.lexed.tokens, right.lexed.tokens, "{label}: tokens");
    assert_eq!(
        left.lexed.diagnostics, right.lexed.diagnostics,
        "{label}: diagnostics"
    );
    assert_eq!(
        left.checkpoints.len(),
        right.checkpoints.len(),
        "{label}: checkpoint count"
    );
    for index in 0..left.checkpoints.len() {
        let left_entry = left.checkpoints[index];
        let right_entry = right.checkpoints[index];
        assert_eq!(
            left_entry.token_index, right_entry.token_index,
            "{label}: checkpoint {index} token index"
        );
        assert_eq!(
            left_entry.checkpoint.horizon, right_entry.checkpoint.horizon,
            "{label}: checkpoint {index} horizon"
        );
        assert_eq!(
            left_entry.checkpoint.diagnostic_marker, right_entry.checkpoint.diagnostic_marker,
            "{label}: checkpoint {index} marker"
        );
        assert_eq!(
            left.state_bytes(index),
            right.state_bytes(index),
            "{label}: checkpoint {index} state"
        );
    }
}

#[test]
fn in_place_lex_splice_matches_out_of_place_across_edit_matrix() {
    let js = (0..12)
        .map(|i| {
            format!(
                "export function f{i}(a, b) {{\n  // note {i}\n  const x = a + b * {i};\n  return `v ${{x}}`;\n}}\nclass K{i} {{ m(y) {{ return y; }} }}\nlet v{i} = f{i}(1, 2);\n"
            )
        })
        .collect::<String>();
    let py = (0..12)
        .map(|i| {
            format!(
                "# note {i}\ndef f{i}(a, b):\n    x = a + b * {i}\n    if x > 0:\n        return x\n    return f\"v {i}\"\nclass K{i}(Base):\n    def m(self, y):\n        return y\nv{i} = f{i}(1, 2)\n"
            )
        })
        .collect::<String>();
    for (label, frontend, source) in [("js", js_frontend(), js), ("py", py_frontend(), py)] {
        let len = source.len() as u32;
        let edits = [
            Edit::new(0, 0, "// lead\n"),
            Edit::new(len / 3, len / 3 + 2, "zz"),
            Edit::new(len / 2, len / 2, "  "),
            Edit::new(len / 2, len / 2 + 3, ""),
            Edit::new(len.saturating_sub(20), len.saturating_sub(10), "return 1;"),
            Edit::new(len, len, "\n// tail\n"),
            Edit::new(0, 4, ""),
            Edit::new(len / 4, len / 4, "é中"),
            Edit::new(len / 2, len / 2, "\r\n"),
            Edit::new(len / 2, len / 2 + 1, "\n"),
        ];
        for (index, edit) in edits.iter().enumerate() {
            if edit.validate(&source).is_err() {
                continue;
            }
            let old = frontend.tokenize_document(&source);
            let new_source = edit.apply(&source).unwrap();
            let reference = match frontend.lex_incremental(&source, &old, edit, &new_source) {
                Ok(reference) => reference,
                Err(_) => continue,
            };
            let mut in_place = old.clone();
            let result = frontend
                .lex_incremental_in_place(&source, &mut in_place, edit, &new_source)
                .unwrap_or_else(|error| panic!("{label}#{index} in-place failed: {error}"))
                .expect("in-place hook implemented");
            assert_eq!(
                result.bytes_scanned, reference.bytes_scanned,
                "{label}#{index}"
            );
            assert_eq!(result.converged, reference.converged, "{label}#{index}");
            assert_eq!(
                result.reused_segments, reference.reused_segments,
                "{label}#{index}"
            );
            assert_eq!(
                result.reused_prefix_tokens, reference.reused_prefix_tokens,
                "{label}#{index}"
            );
            assert_eq!(
                result.reused_tail_tokens, reference.reused_tail_tokens,
                "{label}#{index}"
            );
            assert_documents_equal(&in_place, &reference.document, &format!("{label}#{index}"));
            let fresh = frontend.tokenize_document(&new_source);
            assert_eq!(
                in_place.lexed.tokens, fresh.lexed.tokens,
                "{label}#{index} fresh"
            );
            assert_eq!(
                in_place.lexed.diagnostics, fresh.lexed.diagnostics,
                "{label}#{index} fresh diag"
            );
        }
    }
}

#[test]
fn lexical_state_can_converge_at_eof_without_a_reusable_tail() {
    for (frontend, old_source) in [
        (js_frontend(), "const value = 1;\n// tail 0"),
        (py_frontend(), "value = 1\n# tail 0"),
    ] {
        let old = frontend.tokenize_document(old_source);
        let edit_at = old_source.rfind('0').unwrap() as u32;
        let edit = Edit::new(edit_at, edit_at + 1, "1");
        let new_source = edit.apply(old_source).unwrap();

        let out_of_place = frontend
            .lex_incremental(old_source, &old, &edit, &new_source)
            .expect("out-of-place incremental lex");
        assert!(out_of_place.converged);
        assert_eq!(out_of_place.reused_tail_tokens, 0);

        let mut in_place = old.clone();
        let in_place_result = frontend
            .lex_incremental_in_place(old_source, &mut in_place, &edit, &new_source)
            .unwrap()
            .expect("in-place incremental lex");
        assert!(in_place_result.converged);
        assert_eq!(in_place_result.reused_tail_tokens, 0);
        assert_documents_equal(&in_place, &out_of_place.document, "EOF convergence");

        let fresh = frontend.tokenize_document(&new_source);
        assert_documents_equal(&in_place, &fresh, "EOF convergence fresh");
    }
}

#[test]
fn session_in_place_lex_repeated_edits_match_fresh_parse() {
    for (label, frontend, base) in [
        (
            "js",
            js_frontend(),
            "function alpha(a) { return a + 1; }\nconst beta = (x) => x * 2;\nclass Gamma { method(y) { return y; } }\n",
        ),
        (
            "py",
            py_frontend(),
            "def alpha(a):\n    return a + 1\nclass Beta:\n    def method(self, x):\n        return x * 2\nvalue = alpha(1)\n",
        ),
    ] {
        let mut session = IncrementalSession::open(
            frontend,
            ParsePlan::FullSyntax,
            base,
            ParseLimits::default(),
        )
        .unwrap();
        let edits: Vec<(&str, &str)> = vec![
            ("alpha", "alphabet"),
            ("x * 2", "x * 21"),
            ("return a", "return\n  a"),
            ("  return y", "return y"),
            ("const beta", "let beta"),
            ("value =", "value +="),
            ("Gamma", "Gamma2"),
            ("a + 1", "a + 100"),
        ];
        for (old_text, new_text) in edits {
            let source = session.source().as_ref().to_string();
            let Some(start) = source.find(old_text) else {
                continue;
            };
            let edit = Edit::new(start as u32, (start + old_text.len()) as u32, new_text);
            let expected = edit.apply(&source).unwrap();
            let result = session.apply_edit(edit).unwrap();
            assert_eq!(
                session.source().as_ref(),
                expected,
                "{label}: {old_text}->{new_text}"
            );
            result.tree.validate_lossless(&expected).unwrap();
            let fresh = parse(
                frontend,
                &expected,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            )
            .unwrap();
            assert_eq!(
                result.tree.structural_dump(),
                fresh.tree.structural_dump(),
                "{label}: {old_text}->{new_text}"
            );
            assert_eq!(
                result.status, fresh.status,
                "{label}: {old_text}->{new_text}"
            );
        }
    }
}
