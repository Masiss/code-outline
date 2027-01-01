use code_outline::engine::budget::{ParseBudget, ParseLimits};
use code_outline::engine::frontend::{Frontend, ItemParse, ParsePlan, parse};
use code_outline::engine::frontends::{javascript, python};
use code_outline::engine::lex::{LexedSource, LosslessToken};
use code_outline::engine::lex_incremental::{
    CHECKPOINT_STRIDE, CheckpointEntry, LexCheckpoint, LexDocument,
};
use code_outline::engine::schema::LanguageSpec;
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;

fn js_frontend() -> &'static dyn Frontend {
    javascript::frontend()
}

fn py_frontend() -> &'static dyn Frontend {
    python::frontend()
}

fn js_source(units: usize) -> String {
    let mut source = String::new();
    for index in 0..units {
        source.push_str(&format!(
            "function f{index}(a, b) {{\n  // comment {index}\n  const x = a + b * {index};\n  if (x > 0) {{ return x; }}\n  return `value ${{x}}`;\n}}\nclass K{index} extends Base {{ m(y) {{ return y; }} }}\nlet v{index} = new Foo({index}, \"s\");\n"
        ));
    }
    source
}

fn py_source(units: usize) -> String {
    let mut source = String::new();
    for index in 0..units {
        source.push_str(&format!(
            "# comment {index}\ndef f{index}(a, b):\n    x = a + b * {index}\n    if x > 0:\n        return x\n    for item in [a, b]:\n        item = item + 1\n    return f\"value {index}\"\nclass K{index}(Base):\n    def m(self, y):\n        return y\nv{index} = f{index}(1, 2)\n"
        ));
    }
    source
}

fn token_mismatch(
    left: &[code_outline::engine::lex::LosslessToken],
    right: &[code_outline::engine::lex::LosslessToken],
) -> String {
    if left.len() != right.len() {
        let min_len = left.len().min(right.len());
        let first = (0..min_len).find(|index| left[*index] != right[*index]);
        return format!(
            "length {} != {} first_diff={:?} left={:?} right={:?}",
            left.len(),
            right.len(),
            first.map(|index| (index, left[index], right[index])),
            first.and_then(|index| left.get(index)),
            first.and_then(|index| right.get(index))
        );
    }
    for (index, (a, b)) in left.iter().zip(right.iter()).enumerate() {
        if a != b {
            return format!("index {index}: {a:?} != {b:?}");
        }
    }
    String::new()
}

fn assert_checkpoint_state_parity(incremental: &LexDocument, fresh: &LexDocument, label: &str) {
    let mut previous = None;
    for (index, entry) in incremental.checkpoints.iter().enumerate() {
        assert!(
            previous.is_none_or(|value| value < entry.token_index),
            "{label}: sparse checkpoint order at {index}"
        );
        previous = Some(entry.token_index);
        assert!(
            entry.token_index as usize <= incremental.lexed.tokens.len(),
            "{label}: checkpoint token index bounds at {index}"
        );
        assert!(
            incremental.state_bytes(index).is_some(),
            "{label}: normalized state at checkpoint {index}"
        );
        if let Some((fresh_index, fresh_cp)) = fresh.checkpoint_at_token(entry.token_index as usize)
        {
            assert_eq!(
                incremental.state_bytes(index),
                fresh.state_bytes(fresh_index),
                "{label}: shared checkpoint state at token {}",
                entry.token_index
            );
            assert_eq!(
                entry.checkpoint.horizon, fresh_cp.horizon,
                "{label}: shared checkpoint horizon at token {}",
                entry.token_index
            );
            assert_eq!(
                entry.checkpoint.diagnostic_marker, fresh_cp.diagnostic_marker,
                "{label}: shared checkpoint marker at token {}",
                entry.token_index
            );
        }
    }
    assert_eq!(
        incremental
            .checkpoints
            .first()
            .map(|entry| entry.token_index),
        Some(0),
        "{label}: token-0 checkpoint"
    );
    assert_eq!(
        incremental
            .checkpoints
            .last()
            .map(|entry| entry.token_index as usize),
        Some(incremental.lexed.tokens.len()),
        "{label}: EOF checkpoint"
    );
    if fresh.checkpoints.len() > 1 {
        assert!(
            fresh.checkpoints.len() <= fresh.lexed.tokens.len() / CHECKPOINT_STRIDE + 3,
            "{label}: sparse checkpoint density"
        );
    }
}

fn assert_checkpoint_offsets(document: &LexDocument, source: &str, label: &str) {
    let eof = document
        .lexed
        .tokens
        .last()
        .map_or(0, |token| token.span.end);
    assert_eq!(
        document.checkpoint_byte_offset(document.lexed.tokens.len()),
        Some(eof)
    );
    assert_eq!(eof as usize, source.len(), "{label}: EOF coverage");
    let mut previous = None;
    for entry in &document.checkpoints {
        let token_index = entry.token_index as usize;
        assert!(token_index <= document.lexed.tokens.len());
        assert!(previous.is_none_or(|value| value < entry.token_index));
        previous = Some(entry.token_index);
        let expected_offset = if token_index < document.lexed.tokens.len() {
            document.lexed.tokens[token_index].span.start
        } else {
            eof
        };
        assert_eq!(
            document.checkpoint_byte_offset(token_index),
            Some(expected_offset),
            "{label}: token boundary {token_index}"
        );
    }
    assert_eq!(
        document.checkpoints.first().map(|entry| entry.token_index),
        Some(0)
    );
    assert_eq!(
        document
            .checkpoints
            .last()
            .map(|entry| entry.token_index as usize),
        Some(document.lexed.tokens.len())
    );
    assert!(
        document
            .checkpoint_byte_offset(document.lexed.tokens.len() + 1)
            .is_none()
    );
}

#[test]
fn checkpoint_offsets_are_derived_from_lossless_tokens_without_record_storage() {
    assert_eq!(
        std::mem::size_of::<LexCheckpoint>(),
        std::mem::size_of::<u32>() + 2 * std::mem::size_of::<u16>()
    );
    for frontend in [js_frontend(), py_frontend()] {
        for source in ["", "é中  ", "x = 1\n\n", "/* tail */\n"] {
            let document = frontend.tokenize_document(source);
            assert_checkpoint_offsets(&document, source, "fresh");
            for (index, token) in document.lexed.tokens.iter().enumerate() {
                assert_eq!(
                    document.checkpoint_byte_offset(index),
                    Some(token.span.start)
                );
            }
            for (entry_index, entry) in document.checkpoints.iter().enumerate() {
                let offset = document
                    .checkpoint_byte_offset(entry.token_index as usize)
                    .unwrap();
                assert_eq!(
                    document.checkpoint_is_restartable(entry_index),
                    Some(entry.checkpoint.is_restartable_at(offset))
                );
            }
            let eof_offset = document
                .lexed
                .tokens
                .last()
                .map_or(0, |token| token.span.end);
            assert_eq!(
                document.checkpoint_byte_offset(document.lexed.tokens.len()),
                Some(eof_offset)
            );
            assert_eq!(eof_offset as usize, source.len());
            assert_eq!(
                document.checkpoint_storage_bytes(),
                document.checkpoints.capacity() * std::mem::size_of::<CheckpointEntry>()
                    + document.state_table_bytes()
            );
        }
    }
    let invalid = js_frontend().tokenize_document("");
    assert_eq!(invalid.checkpoint_byte_offset(0), Some(0));
    assert_eq!(invalid.checkpoints.len(), 1);
    assert_eq!(invalid.checkpoints[0].token_index, 0);
    assert_eq!(invalid.checkpoint_byte_offset(1), None);
}

#[test]
fn checkpoint_states_are_interned_across_token_boundaries() {
    let document = js_frontend().tokenize_document(&js_source(20));
    let unique: std::collections::HashSet<u32> = document
        .checkpoints
        .iter()
        .map(|checkpoint| u32::from(checkpoint.checkpoint.state_id))
        .collect();
    assert!(unique.len() <= document.checkpoints.len());
    assert!(document.checkpoints.len() <= document.lexed.tokens.len() / CHECKPOINT_STRIDE + 3);
    assert_eq!(
        std::mem::size_of::<LexCheckpoint>(),
        std::mem::size_of::<u32>() + 2 * std::mem::size_of::<u16>()
    );
    assert!(
        document.checkpoint_storage_bytes()
            < document.checkpoints.len() * 4 * std::mem::size_of::<u32>()
                + document.state_table_bytes()
    );
    for index in 0..document.checkpoints.len() {
        assert!(document.state_bytes(index).is_some());
    }
}

#[test]
fn incremental_lex_matches_fresh_tokens_and_diagnostics_across_edit_matrix() {
    let cases: Vec<(&str, &'static dyn Frontend, String, Vec<Edit>)> = vec![
        (
            "js_matrix",
            js_frontend(),
            js_source(4),
            vec![
                Edit::new(0, 0, "// lead\n"),
                Edit::new(4, 4, "x"),
                Edit::new(10, 20, "let replaced = 1;"),
                Edit::new(0, 0, "\n"),
                Edit::new(30, 30, "`template ${x}`"),
                Edit::new(45, 45, "/*"),
                Edit::new(60, 70, "\"unterminated"),
                Edit::new(90, 91, "\n"),
                Edit::new(100, 100, "\r\n"),
                Edit::new(130, 130, "é中"),
            ],
        ),
        (
            "py_matrix",
            py_frontend(),
            py_source(4),
            vec![
                Edit::new(0, 0, "# lead\n"),
                Edit::new(5, 5, "    "),
                Edit::new(12, 18, "    pass "),
                Edit::new(20, 20, "def g():\n    return 1\n"),
                Edit::new(30, 30, "\n    \n"),
                Edit::new(50, 55, "\"unclosed"),
                Edit::new(65, 65, "\r\n"),
                Edit::new(80, 81, "\t"),
                Edit::new(100, 100, "é中"),
            ],
        ),
    ];
    for (label, frontend, source, edits) in cases {
        let old = frontend.tokenize_document(&source);
        assert_eq!(
            old.lexed.tokens,
            frontend.tokenize(&source).tokens,
            "{label}: full document differs"
        );
        for (index, edit) in edits.iter().enumerate() {
            let new_source = edit.apply(&source).expect("apply");
            let result = frontend
                .lex_incremental(&source, &old, edit, &new_source)
                .unwrap_or_else(|error| {
                    panic!("{label} edit#{index}: incremental lex failed: {error}")
                });
            let fresh = frontend.tokenize_document(&new_source);
            let mismatch = token_mismatch(&result.document.lexed.tokens, &fresh.lexed.tokens);
            assert!(
                mismatch.is_empty(),
                "{label} edit#{index}: token mismatch {:?}: {mismatch}",
                edit
            );
            assert_eq!(
                result.document.lexed.diagnostics, fresh.lexed.diagnostics,
                "{label} edit#{index}: diagnostic mismatch {:?}",
                edit
            );
            assert_checkpoint_offsets(
                &result.document,
                &new_source,
                &format!("{label} edit#{index}"),
            );
            assert_checkpoint_state_parity(
                &result.document,
                &fresh,
                &format!("{label} edit#{index}"),
            );
            assert!(
                result.bytes_scanned <= new_source.len() as u64,
                "{label} edit#{index}: scanned {} > len {}",
                result.bytes_scanned,
                new_source.len()
            );
        }
    }
}

#[test]
fn incremental_python_lex_rechecks_line_start_indentation_at_file_start() {
    let frontend = py_frontend();
    let old_source = "c\n = 3;\n ";
    let old = frontend.tokenize_document(old_source);
    let edit = Edit::new(0, 3, " + 1");
    let new_source = edit.apply(old_source).unwrap();
    let result = frontend
        .lex_incremental(old_source, &old, &edit, &new_source)
        .unwrap_or_else(|error| panic!("leading indentation edit failed: {error}"));
    let fresh = frontend.tokenize(&new_source);
    let mismatch = token_mismatch(&result.document.lexed.tokens, &fresh.tokens);
    assert!(mismatch.is_empty(), "{mismatch}");
    assert_eq!(result.document.lexed.diagnostics, fresh.diagnostics);
    assert!(
        result
            .document
            .lexed
            .tokens
            .iter()
            .any(|token| token.kind == 23 && token.width() == 0)
    );
}

#[test]
fn incremental_lex_reuses_tail_for_edits_near_end_and_prefix_near_start() {
    for (label, frontend, mut source) in [
        ("js", js_frontend(), js_source(40)),
        ("py", py_frontend(), py_source(40)),
    ] {
        let old = frontend.tokenize_document(&source);
        let classify_len = source.len();
        // Edit near the end: tail reuse should converge after the edit.
        let pos = (source.len() * 92 / 100) as u32;
        let edit = Edit::new(pos, pos, " ");
        let new_source = edit.apply(&source).expect("apply");
        let result = frontend
            .lex_incremental(&source, &old, &edit, &new_source)
            .unwrap_or_else(|error| panic!("{label} tail edit failed: {error}"));
        let mismatch = token_mismatch(
            &result.document.lexed.tokens,
            &frontend.tokenize(&new_source).tokens,
        );
        assert!(mismatch.is_empty(), "{label} tail edit: {mismatch}");
        assert_eq!(
            result.document.lexed.diagnostics,
            frontend.tokenize(&new_source).diagnostics
        );
        assert!(
            result.bytes_scanned < (classify_len as u64) / 2,
            "{label}: expected localized scan (<50%), scanned {} of {}",
            result.bytes_scanned,
            new_source.len()
        );
        assert!(result.converged, "{label}: tail reuse should converge");
        assert!(result.reused_prefix_tokens > 0 && result.reused_tail_tokens > 0);

        // Chained edits: use incremental document as next input.
        source = new_source;
        let mut current = result.document;
        let mut current_source = source;
        for step in 0..12 {
            let pos = ((current_source.len() * (88 - step * 5)) / 100) as u32;
            let pos = current_source
                .char_indices()
                .map(|(index, _)| index)
                .next_back()
                .filter(|_| pos > 0)
                .map(|_| {
                    let mut boundary = pos as usize;
                    while boundary > 0 && !current_source.is_char_boundary(boundary) {
                        boundary -= 1;
                    }
                    boundary as u32
                })
                .unwrap_or(0);
            let edit = Edit::new(pos, pos, if step % 2 == 0 { " " } else { "x" });
            let next_source = edit.apply(&current_source).expect("apply");
            let next = frontend
                .lex_incremental(&current_source, &current, &edit, &next_source)
                .unwrap_or_else(|error| panic!("{label} chain#{step}: {error}"));
            let mismatch = token_mismatch(
                &next.document.lexed.tokens,
                &frontend.tokenize(&next_source).tokens,
            );
            assert!(mismatch.is_empty(), "{label} chain#{step}: {mismatch}");
            assert_eq!(
                next.document.lexed.diagnostics,
                frontend.tokenize(&next_source).diagnostics,
                "{label} chain#{step}: diagnostics"
            );
            current = next.document;
            current_source = next_source;
        }
    }
}

#[test]
fn incremental_lex_deterministic_fuzz_matches_fresh() {
    for (label, frontend, initial) in [
        ("js", js_frontend(), js_source(3)),
        ("py", py_frontend(), py_source(3)),
    ] {
        let mut source = initial;
        let mut doc = frontend.tokenize_document(&source);
        assert_checkpoint_offsets(&doc, &source, &format!("{label} initial"));
        let mut seed = 0x1234_5678_9abc_def0u64;
        for step in 0..80 {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let len = source.len();
            let start = if len == 0 {
                0
            } else {
                seed as usize % (len + 1)
            };
            let mut start_boundary = start as u32;
            while start_boundary > 0 && !source.is_char_boundary(start_boundary as usize) {
                start_boundary -= 1;
            }
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let max_delete = len.saturating_sub(start_boundary as usize).min(8);
            let delete = if max_delete == 0 {
                0
            } else {
                seed as usize % (max_delete + 1)
            };
            let mut end_boundary = (start_boundary as usize + delete) as u32;
            while end_boundary < len as u32 && !source.is_char_boundary(end_boundary as usize) {
                end_boundary += 1;
            }
            let replacements = [
                " ", "\n", "  ", "x", "1", "/*", "*/", "\"", "'", ":", "if", "def", "é",
            ];
            let replacement = replacements[(step + seed as usize) % replacements.len()];
            let edit = Edit::new(start_boundary, end_boundary, replacement);
            let new_source = edit.apply(&source).expect("apply");
            let result = frontend
                .lex_incremental(&source, &doc, &edit, &new_source)
                .unwrap_or_else(|error| panic!("{label} fuzz#{step}: {error} edit={edit:?}"));
            let fresh_document = frontend.tokenize_document(&new_source);
            let fresh = &fresh_document.lexed;
            let mismatch = token_mismatch(&result.document.lexed.tokens, &fresh.tokens);
            assert!(
                mismatch.is_empty(),
                "{label} fuzz#{step}: token mismatch edit={edit:?}: {mismatch}"
            );
            assert_eq!(
                result.document.lexed.diagnostics, fresh.diagnostics,
                "{label} fuzz#{step}: diagnostic mismatch edit={edit:?}"
            );
            assert_checkpoint_offsets(
                &result.document,
                &new_source,
                &format!("{label} fuzz#{step}"),
            );
            assert_checkpoint_state_parity(
                &result.document,
                &fresh_document,
                &format!("{label} fuzz#{step}"),
            );
            doc = result.document;
            source = new_source;
        }
    }
}

struct NonIncrementalFrontend(&'static dyn Frontend);

impl Frontend for NonIncrementalFrontend {
    fn spec(&self) -> &'static LanguageSpec {
        self.0.spec()
    }

    fn tokenize(&self, source: &str) -> LexedSource {
        self.0.tokenize(source)
    }

    fn parse_top_item(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        plan: ParsePlan,
        budget: &mut ParseBudget,
    ) -> Result<ItemParse, &'static str> {
        self.0.parse_top_item(source, tokens, start, plan, budget)
    }
}

#[test]
fn forced_non_incremental_frontend_falls_back_without_reuse() {
    let frontend: &'static dyn Frontend =
        Box::leak(Box::new(NonIncrementalFrontend(js_frontend())));
    let source = "function a() { return 1; }\nfunction b() { return 2; }\n";
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap();
    let edit = Edit::new(
        source.find("return 2").unwrap() as u32,
        source.find("return 2").unwrap() as u32 + 8,
        "return 20",
    );
    let result = session.apply_edit(edit).unwrap();
    let new_source = session.source();
    result.tree.validate_lossless(new_source.as_ref()).unwrap();
    assert_eq!(
        session.last_fallback_reason(),
        Some("frontend_lexer_not_incremental")
    );
    assert_eq!(result.work.incremental_fallbacks, 1);
    assert_eq!(result.work.reused_nodes, 0);
    assert_eq!(result.work.bytes_lexed, new_source.len() as u64);
    let fresh = parse(
        frontend,
        new_source.as_ref(),
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.tree.structural_dump(), fresh.tree.structural_dump());
    assert_eq!(result.diagnostics.len(), fresh.diagnostics.len());
    assert_eq!(result.status, fresh.status);
}

#[test]
fn js_append_preserves_old_token_prefix_in_place_without_recopying() {
    let frontend = js_frontend();
    let old_source = js_source(80);
    let mut document = frontend.tokenize_document(&old_source);
    let old_tokens = document.lexed.tokens.clone();
    let old_checkpoints = document.checkpoints.len();
    let edit = Edit::new(
        old_source.len() as u32,
        old_source.len() as u32,
        "// tail note\n",
    );
    let new_source = edit.apply(&old_source).unwrap();
    let appended = frontend
        .lex_prefix_in_place(&old_source, &mut document, &edit, &new_source)
        .unwrap_or_else(|error| panic!("append-in-place failed: {error}"))
        .expect("append after newline must preserve the old token prefix");
    assert!(appended.converged);
    assert_eq!(appended.old_token_count, old_tokens.len());
    assert_eq!(
        &document.lexed.tokens[..old_tokens.len()],
        old_tokens.as_slice()
    );
    assert!(document.lexed.tokens.len() > old_tokens.len());
    assert!(old_checkpoints > 0 && document.checkpoints.len() >= old_checkpoints);
    assert_eq!(
        appended.reused_segments,
        vec![code_outline::engine::lex_incremental::ReusedTokenSegment {
            old_start: 0,
            old_end: old_tokens.len(),
            new_start: 0,
            new_end: old_tokens.len(),
            span_delta: 0,
        }]
    );
    let fresh = frontend.tokenize_document(&new_source);
    let mismatch = token_mismatch(&document.lexed.tokens, &fresh.lexed.tokens);
    assert!(mismatch.is_empty(), "{mismatch}");
    assert_eq!(document.lexed.diagnostics, fresh.lexed.diagnostics);
    assert_checkpoint_offsets(&document, &new_source, "in-place append");
    assert_checkpoint_state_parity(&document, &fresh, "in-place append");
    assert!(
        appended.bytes_scanned < new_source.len() as u64 / 8,
        "append must scan only the suffix, scanned={} len={}",
        appended.bytes_scanned,
        new_source.len()
    );
}

#[test]
fn js_append_that_changes_last_token_uses_generic_path() {
    let frontend = js_frontend();
    let old_source = "function f() {}\nconst value";
    let mut document = frontend.tokenize_document(old_source);
    let edit = Edit::new(old_source.len() as u32, old_source.len() as u32, "s");
    let new_source = edit.apply(old_source).unwrap();
    assert!(
        frontend
            .lex_prefix_in_place(old_source, &mut document, &edit, &new_source)
            .unwrap()
            .is_none()
    );
}

#[test]
fn session_append_after_newline_matches_fresh_and_reuses_nodes() {
    let frontend = js_frontend();
    let old_source = (0..80)
        .map(|index| format!("function f{index}(a) {{ return a + {index}; }}\n"))
        .collect::<String>();
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        old_source.clone(),
        ParseLimits::default(),
    )
    .expect("open session");
    let insert_at = old_source.len() as u32;
    let result = session
        .apply_edit(Edit::new(insert_at, insert_at, "// tail note\n"))
        .expect("append edit");
    assert_eq!(
        result.status,
        code_outline::engine::diagnostics::ParseStatus::Complete
    );
    assert!(session.last_lex_converged());
    assert_eq!(session.last_fallback_reason(), None);
    assert!(result.work.reused_nodes > 0);
    let fresh = parse(
        frontend,
        session.source().as_ref(),
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh parse");
    assert_eq!(result.tree.structural_dump(), fresh.tree.structural_dump());
}

#[test]
fn js_same_length_comment_edit_preserves_whole_lex_document_in_place() {
    let frontend = js_frontend();
    let old_source = format!("{}// marker 0\n", js_source(20));
    let mut document = frontend.tokenize_document(&old_source);
    let old_tokens = document.lexed.tokens.clone();
    let old_checkpoints = document.checkpoints.clone();
    let old_states: Vec<Vec<u8>> = (0..document.checkpoints.len())
        .map(|index| document.state_bytes(index).unwrap().to_vec())
        .collect();
    let edit_at = old_source.rfind('0').unwrap() as u32;
    let edit = Edit::new(edit_at, edit_at + 1, "1");
    let new_source = edit.apply(&old_source).unwrap();
    let reused = frontend
        .lex_prefix_in_place(&old_source, &mut document, &edit, &new_source)
        .unwrap()
        .expect("same-length comment text edit must preserve the lex document");
    assert!(reused.converged);
    assert_eq!(reused.old_token_count, old_tokens.len());
    assert!(reused.bytes_scanned < new_source.len() as u64 / 8);
    assert_eq!(document.lexed.tokens, old_tokens);
    assert_eq!(document.checkpoints, old_checkpoints);
    for (index, state) in old_states.iter().enumerate() {
        assert_eq!(document.state_bytes(index), Some(state.as_slice()));
    }
    let fresh = frontend.tokenize_document(&new_source);
    let mismatch = token_mismatch(&document.lexed.tokens, &fresh.lexed.tokens);
    assert!(mismatch.is_empty(), "{mismatch}");
    assert_eq!(document.lexed.diagnostics, fresh.lexed.diagnostics);
    assert_checkpoint_state_parity(&document, &fresh, "same-length suffix");
}

#[test]
fn session_same_length_comment_edit_converges_and_reuses_nodes() {
    let frontend = js_frontend();
    let old_source = format!(
        "{}// marker 0\n",
        (0..80)
            .map(|index| format!("function f{index}(a) {{ return a + {index}; }}\n"))
            .collect::<String>()
    );
    let edit_at = old_source.rfind('0').unwrap() as u32;
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        old_source,
        ParseLimits::default(),
    )
    .expect("open session");
    let result = session
        .apply_edit(Edit::new(edit_at, edit_at + 1, "1"))
        .expect("suffix-preserving edit");
    assert_eq!(
        result.status,
        code_outline::engine::diagnostics::ParseStatus::Complete
    );
    assert!(
        session.last_lex_converged(),
        "fallback={:?} work={:?}",
        session.last_fallback_reason(),
        result.work
    );
    assert_eq!(session.last_fallback_reason(), None);
    assert!(result.work.reused_nodes > 0);
    let fresh = parse(
        frontend,
        session.source().as_ref(),
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh parse");
    assert_eq!(result.tree.structural_dump(), fresh.tree.structural_dump());
}

#[test]
fn session_middle_comment_edit_and_code_edits_match_fresh_without_direct_reuse() {
    let frontend = js_frontend();
    let source = (0..60)
        .map(|index| format!("function f{index}(a) {{ return a + {index}; }} // note {index}\n"))
        .collect::<String>();
    let comment_at = source.find("note 30").unwrap() as u32;
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source.clone(),
        ParseLimits::default(),
    )
    .expect("open session");
    let comment_new = source.replace("note 30", "note 31");
    let comment_edit = Edit::new(comment_at + 5, comment_at + 7, "31");
    let result = session
        .apply_edit(comment_edit)
        .expect("middle comment edit");
    assert_eq!(session.source().as_ref(), comment_new);
    assert!(result.work.reused_nodes > 0);
    assert!(result.work.reused_bytes > 0);
    let fresh = parse(
        frontend,
        &comment_new,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh parse");
    assert_eq!(result.tree.structural_dump(), fresh.tree.structural_dump());
    assert_eq!(result.diagnostics, fresh.diagnostics);
    assert_eq!(result.status, fresh.status);

    let literal_at = comment_new.find("return a + 30").unwrap() as u32 + 11;
    let literal_new = comment_new.replace("return a + 30", "return a + 39");
    let before_revision = session.revision();
    let result = session
        .apply_edit(Edit::new(literal_at, literal_at + 2, "39"))
        .expect("middle number literal edit");
    assert_eq!(session.revision(), before_revision + 1);
    assert_eq!(session.source().as_ref(), literal_new);
    let fresh = parse(
        frontend,
        &literal_new,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh literal parse");
    assert_eq!(result.tree.structural_dump(), fresh.tree.structural_dump());

    let code_at = literal_new.find("function f30(").unwrap() as u32 + "function ".len() as u32;
    let code_new = literal_new.replace("function f30(", "function g30(");
    let result = session
        .apply_edit(Edit::new(code_at, code_at + 1, "g"))
        .expect("middle identifier code edit");
    assert_eq!(session.source().as_ref(), code_new);
    assert!(result.work.reused_nodes > 0);
    let fresh = parse(
        frontend,
        &code_new,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh code parse");
    assert_eq!(result.tree.structural_dump(), fresh.tree.structural_dump());
    result.tree.validate_lossless(&code_new).unwrap();
}

#[test]
fn js_same_length_edit_that_merges_tokens_matches_fresh_without_stale_reuse() {
    let source: String = (0..200)
        .map(|i| format!("export function fn_{i}(a, b) {{ const x = a + b; return x * {i}; }}\n"))
        .collect();
    let frontend = js_frontend();
    let old = frontend.tokenize_document(&source);
    let pos = source.find("export function").unwrap() as u32 + "export".len() as u32;
    assert_eq!(&source[pos as usize..pos as usize + 1], " ");
    let edit = Edit::new(pos, pos + 1, "z");
    let after = edit.apply(&source).expect("apply");
    let result = frontend
        .lex_incremental(&source, &old, &edit, &after)
        .unwrap_or_else(|error| panic!("token merge incremental lex failed: {error}"));
    let fresh = frontend.tokenize_document(&after);
    assert!(token_mismatch(&result.document.lexed.tokens, &fresh.lexed.tokens).is_empty());
    assert_eq!(result.document.lexed.diagnostics, fresh.lexed.diagnostics);
    assert_checkpoint_offsets(&result.document, &after, "token merge");
    assert_checkpoint_state_parity(&result.document, &fresh, "token merge");
}

#[test]
fn python_append_after_indented_items_matches_fresh_with_layout_boundaries() {
    let frontend = py_frontend();
    let simple = "def fn_0(a, b):\n    x = a + b\n    return x * 0\n".to_owned();
    let compound = py_source(2);
    for source in [simple, compound] {
        let mut session = IncrementalSession::open(
            frontend,
            ParsePlan::FullSyntax,
            source.clone(),
            ParseLimits::default(),
        )
        .expect("open python session");
        let insertion = "\ndef appended(a):\n    return a + 1\n";
        let after = format!("{source}{insertion}");
        let edit = Edit::new(source.len() as u32, source.len() as u32, insertion);
        let result = session.apply_edit(edit).expect("append edit");
        let fresh = parse(
            frontend,
            &after,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .expect("fresh parse");
        assert_eq!(
            fresh.status,
            code_outline::engine::diagnostics::ParseStatus::Complete
        );
        assert_eq!(result.status, fresh.status);
        assert_eq!(result.diagnostics, fresh.diagnostics);
        assert!(result.diagnostics.is_empty());
        assert_eq!(result.tree.structural_dump(), fresh.tree.structural_dump());
        result
            .tree
            .validate_lossless(&after)
            .expect("lossless tree");
    }
}

#[cfg(feature = "grammar-dev")]
#[test]
fn same_token_content_substitution_matches_fresh_for_generated_frontends() {
    use code_outline::engine::registry::find;
    let cases = [
        (
            "java-generated",
            "class Demo {\n    static int marker = 1000;\n    static int run(int x) { return marker + x; }\n}\n",
            "marker",
            "markex",
        ),
        (
            "csharp-generated",
            "class Demo {\n    public static int marker = 1000;\n    public static int Run(int x) { return marker + x; }\n}\n",
            "marker",
            "markex",
        ),
        (
            "c-generated",
            "int marker = 1000;\nint run(int x) { return marker + x; }\n",
            "marker",
            "markex",
        ),
        (
            "go-generated",
            "package p\nvar marker = 1000\nfunc run(x int) int { return marker + x }\n",
            "marker",
            "markex",
        ),
        (
            "rust-generated",
            "const marker: i32 = 1000;\nfn run(x: i32) -> i32 { marker + x }\n",
            "marker",
            "markex",
        ),
    ];
    for (frontend_id, source, old, new) in cases {
        let frontend = find(frontend_id).expect("frontend");
        let mut session = IncrementalSession::open(
            frontend,
            ParsePlan::FullSyntax,
            source,
            ParseLimits::default(),
        )
        .expect("open");
        let at = source.find(old).expect("marker") as u32;
        let edited = source.replacen(old, new, 1);
        let result = session
            .apply_edit(Edit::new(at, at + old.len() as u32, new))
            .expect("edit");
        assert_eq!(session.source().as_ref(), edited, "{frontend_id}");
        let fresh = parse(
            frontend,
            &edited,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .expect("fresh");
        assert_eq!(result.status, fresh.status, "{frontend_id}");
        assert_eq!(result.diagnostics, fresh.diagnostics, "{frontend_id}");
        assert_eq!(
            result.tree.structural_dump(),
            fresh.tree.structural_dump(),
            "{frontend_id}"
        );
        result.tree.validate_lossless(&edited).unwrap();
    }
}

#[cfg(feature = "grammar-dev")]
#[test]
fn js_consecutive_at_diagnostic_depends_on_previous_byte_in_lexer_state() {
    use code_outline::engine::registry::find;
    let frontend = find("typescript").expect("typescript");
    let old = format!("{}x@@", "x ".repeat(15));
    let document = frontend.tokenize_document(&old);
    assert!(
        document.checkpoint_at_token(32).is_some(),
        "expected a stride checkpoint at the second @ token"
    );
    assert!(
        !document.lexed.diagnostics.is_empty(),
        "consecutive @ must produce a lexer diagnostic"
    );
    let at = old.rfind("@@").expect("consecutive at") as u32;
    let edit = Edit::new(at, at + 1, "(");
    let new_source = edit.apply(&old).unwrap();
    let incremental = frontend
        .lex_incremental(&old, &document, &edit, &new_source)
        .expect("incremental lex");
    let fresh = frontend.tokenize_document(&new_source);
    assert_eq!(
        incremental.document.lexed.tokens, fresh.lexed.tokens,
        "tokens must match fresh"
    );
    assert_eq!(
        incremental.document.lexed.diagnostics, fresh.lexed.diagnostics,
        "stale consecutive @ diagnostic must not survive tail reuse"
    );
    assert!(fresh.lexed.diagnostics.is_empty());
}

#[cfg(feature = "grammar-dev")]
#[test]
fn component_incremental_lex_tracks_marker_lookahead_horizon() {
    use code_outline::engine::registry::find;
    const BASE: &str = "<template>\n  <div>{{ value }}</div>\n</template>\n<script>\nconst value = 1;\nexport function f() { return value; }\n</script>\n<style>\n.a { color: red; }\n</style>\n";
    let first = Edit::new(50, 50, "{{");
    let second = Edit::new(125, 126, "");
    for id in ["vue", "svelte"] {
        let frontend = find(id).expect("component frontend");
        let mut document = frontend.tokenize_document(BASE);
        let first_source = first.apply(BASE).unwrap();
        let first_incremental = frontend
            .lex_incremental(BASE, &document, &first, &first_source)
            .expect("first incremental lex");
        document = first_incremental.document;
        let first_fresh = frontend.tokenize_document(&first_source);
        assert_eq!(
            document.lexed.tokens, first_fresh.lexed.tokens,
            "{id}: first tokens"
        );
        assert_eq!(
            document.lexed.diagnostics, first_fresh.lexed.diagnostics,
            "{id}: first diagnostics"
        );
        let second_source = second.apply(&first_source).unwrap();
        let second_incremental = frontend
            .lex_incremental(&first_source, &document, &second, &second_source)
            .expect("second incremental lex");
        let second_fresh = frontend.tokenize_document(&second_source);
        assert_eq!(
            second_incremental.document.lexed.tokens, second_fresh.lexed.tokens,
            "{id}: marker lookahead lookbehind must not reuse a stale content split"
        );
        assert_eq!(
            second_incremental.document.lexed.diagnostics, second_fresh.lexed.diagnostics,
            "{id}: second diagnostics"
        );
    }
}
