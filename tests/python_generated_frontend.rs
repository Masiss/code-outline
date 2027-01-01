#![cfg(feature = "grammar-dev")]

//! Second real generated frontend: Python subset over the checked-in
//! `python_subset_lalr` table. Verifies FullSyntax document/fallback parity
//! against its canonical item driver, procedural Python baseline agreement,
//! Surface/Outline projection cuts, layout normalization, and genuinely
//! incremental checkpoint/session behavior.

#[allow(dead_code)]
#[path = "../examples/core_perf_probe/alloc.rs"]
mod alloc;

use code_outline::engine::budget::{ParseBudget, ParseLimits};
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::frontend::{Frontend, ItemParse, ParsePlan, parse};
use code_outline::engine::frontends::python::generated;
use code_outline::engine::lex::{LexedSource, LosslessToken};
use code_outline::engine::registry::find;
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
use code_outline::engine::tree::{CoreTree, GreenChild, GreenNode, lossless_yield};

fn generated_front() -> &'static dyn Frontend {
    generated::frontend()
}

fn procedural_front() -> &'static dyn Frontend {
    find("python").expect("procedural python")
}

fn green_trees_equal(left: &GreenNode, right: &GreenNode) -> bool {
    let mut pending = vec![(left, right)];
    while let Some((left, right)) = pending.pop() {
        if left.kind != right.kind
            || left.width != right.width
            || left.token_count != right.token_count
            || left.flags != right.flags
            || left.children.len() != right.children.len()
        {
            return false;
        }
        for (left_child, right_child) in left.children.iter().zip(right.children.iter()) {
            match (left_child, right_child) {
                (GreenChild::Token(left), GreenChild::Token(right)) if left == right => {}
                (
                    GreenChild::Node {
                        field: left_field,
                        node: left_node,
                    },
                    GreenChild::Node {
                        field: right_field,
                        node: right_node,
                    },
                ) if left_field == right_field => pending.push((left_node, right_node)),
                _ => return false,
            }
        }
    }
    true
}

fn count_nodes(tree: &CoreTree) -> usize {
    let mut nodes = 0usize;
    let mut pending = vec![tree.root.as_ref()];
    while let Some(node) = pending.pop() {
        nodes += 1;
        for child in node.children.iter() {
            if let GreenChild::Node { node, .. } = child {
                pending.push(node);
            }
        }
    }
    nodes
}

const CLEAN_SOURCES: &[&str] = &[
    "import math\nfrom pkg import thing\nx = 1\ny = x + 2\n",
    "def add(a, b):\n    return a + b\nz = add(2, 3)\n",
    "if x:\n    y = 1\nelse:\n    y = 2\n",
    "while x:\n    x = x - 1\n",
    "for item in items:\n    pass\n",
    "class C:\n    def m(self, x):\n        return x * 2\n",
    "x = [1, [2, 3], (4 + 5)]\n",
    "if a:\n    x = 1\nelif b:\n    x = 2\nelse:\n    x = 3\n",
    "def outer(a):\n    def inner(b):\n        return b + a\n    return inner(a)\n",
    "import os, sys as system\nimport pkg.sub.mod\nfrom pkg.sub import a, b as c\nfrom pkg import (x, y as z)\nfrom pkg import *\n",
    "x = 1\ny = 2\nx += y * 2 - 1\nz = ~x & 3 | y ^ 1 << 2\nw = -x ** 2 // 3\n",
    "def defaults(a, b = 2):\n    return a + b\nr = defaults(1, b = 3)\n",
    "d = {\"a\": 1, \"b\": x}\nempty = {}\n",
    "for item in items:\n    if item is None:\n        continue\n    if item in items:\n        break\n",
    "def checked(x):\n    assert x > 0, \"positive\"\n    if x == 0:\n        raise ValueError\n    raise\n",
    "with open() as handle, lock:\n    x = handle\n",
    "try:\n    risky()\nexcept ValueError as err:\n    x = err\nexcept:\n    pass\nelse:\n    x = 1\nfinally:\n    cleanup()\n",
    "vals = [x * 2 for x in items if x]\npairs = [x + y for y in items for x in vals]\n",
];

const MIXED_SOURCES: &[&str] = &[
    "x = 1\ny = 2\n",
    "# comment only\n\n",
    "def f(x):\n    return x + 1\n\ny = f(2)\n",
    "if a:\n    x = 1\nelif b:\n    x = 2\nelse:\n    x = 3\n",
    "x = [1, 2, 3]\ny = x[0] + x[1]\n",
    "class C:\n    def m(self, x):\n        return x * 2\n",
    "x = 1\ny = + 2\nz = 3\n",
    "def f(x):\n    return x +\n\ny = 2\n",
    "if x:\n    pass\n",
    "def broken(:\n    pass\n",
    "x = 1\ny = ",
];

#[derive(Clone, Copy)]
struct CanonicalPy(&'static dyn Frontend);

impl Frontend for CanonicalPy {
    fn spec(&self) -> &'static code_outline::engine::schema::LanguageSpec {
        self.0.spec()
    }

    fn tokenize(&self, source: &str) -> LexedSource {
        self.0.tokenize(source)
    }

    fn supports_plan(&self, plan: ParsePlan) -> bool {
        self.0.supports_plan(plan)
    }

    fn item_trees_are_trivia_normalized(&self) -> bool {
        self.0.item_trees_are_trivia_normalized()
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
fn python_generated_clean_matches_procedural_completeness_and_losslessness() {
    let generated = generated_front();
    let procedural = procedural_front();
    for source in CLEAN_SOURCES {
        let result = parse(
            generated,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap_or_else(|error| panic!("generated {source:?}: {error:?}"));
        assert_eq!(result.status, ParseStatus::Complete, "{source:?}");
        assert!(result.diagnostics.is_empty(), "{source:?}");
        result.tree.validate_lossless(source).unwrap();
        result.tree.validate_schema(generated.spec()).unwrap();
        assert_eq!(
            lossless_yield(&result.tree, source).as_deref(),
            Some(*source),
            "{source:?}"
        );
        let baseline = parse(
            procedural,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap_or_else(|error| panic!("procedural {source:?}: {error:?}"));
        assert_eq!(baseline.status, ParseStatus::Complete, "{source:?}");
        assert!(baseline.diagnostics.is_empty(), "{source:?}");
        assert_eq!(
            lossless_yield(&baseline.tree, source).as_deref(),
            Some(*source),
            "{source:?}"
        );
        assert!(count_nodes(&result.tree) > 1, "{source:?}");
    }
}

#[test]
fn python_generated_document_fast_path_matches_canonical_on_subset_and_malformed_inputs() {
    let canonical = CanonicalPy(generated_front());
    let fast = generated_front();
    for source in MIXED_SOURCES {
        let tokens = fast.tokenize(source).tokens;
        let mut direct_budget = ParseBudget::new(ParseLimits::default(), source.len());
        let direct = fast
            .parse_document(source, &tokens, ParsePlan::FullSyntax, &mut direct_budget)
            .map(Result::unwrap);
        let fast_result =
            parse(fast, source, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
        let baseline_result = parse(
            &canonical,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(fast_result.status, baseline_result.status, "{source:?}");
        assert_eq!(
            fast_result.diagnostics, baseline_result.diagnostics,
            "{source:?}"
        );
        assert!(
            green_trees_equal(&fast_result.tree.root, &baseline_result.tree.root),
            "{source:?}"
        );
        fast_result.tree.validate_lossless(source).unwrap();
        fast_result.tree.validate_schema(fast.spec()).unwrap();
        assert_eq!(
            fast_result.work.tokens, baseline_result.work.tokens,
            "{source:?}"
        );
        assert_eq!(
            fast_result.work.reparsed_tokens, baseline_result.work.reparsed_tokens,
            "{source:?}"
        );
        assert_eq!(
            fast_result.work.bytes_reparsed, baseline_result.work.bytes_reparsed,
            "{source:?}"
        );
        eprintln!(
            "python_fast_case source={source:?} direct_status={:?} final_status={:?}",
            direct.as_ref().map(|document| document.status),
            fast_result.status
        );
    }
}

#[test]
fn python_generated_projection_plans_match_surface_outline_contract() {
    let front = generated_front();
    let source = "def compute(x):\n    total = 0\n    for item in x:\n        total = total + item\n    return total\n\nclass Solver:\n    field = 1\n    def solve(self, data):\n        return data + self.field\n\nVALUE = 4\n";
    let full = parse(front, source, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
    assert_eq!(full.status, ParseStatus::Complete);
    for plan in [ParsePlan::Surface, ParsePlan::Outline] {
        assert!(front.supports_plan(plan));
        let selective = parse(front, source, plan, ParseLimits::default()).unwrap();
        assert_eq!(selective.status, ParseStatus::Complete, "{plan:?}");
        assert!(selective.diagnostics.is_empty(), "{plan:?}");
        selective.tree.validate_lossless(source).unwrap();
        selective.tree.validate_schema(front.spec()).unwrap();
        assert_eq!(
            lossless_yield(&selective.tree, source).as_deref(),
            Some(source),
            "{plan:?}"
        );
        assert!(
            selective.work.steps <= full.work.steps,
            "{plan:?} selective steps {} > full {}",
            selective.work.steps,
            full.work.steps
        );
        let opaque = code_outline::engine::query::query(
            &selective.tree,
            &code_outline::engine::query::SyntaxQuery::single(
                code_outline::engine::query::Pattern::node(
                    code_outline::engine::frontends::python::OPAQUE_REGION,
                )
                .with_capture("opaque"),
            ),
        );
        assert!(opaque.len() >= 2, "{plan:?} opaque={}", opaque.len());
        let functions = code_outline::engine::query::query(
            &selective.tree,
            &code_outline::engine::query::SyntaxQuery::single(
                code_outline::engine::query::Pattern::node(
                    code_outline::engine::frontends::python::FUNCTION_DEFINITION,
                )
                .with_capture("fn"),
            ),
        );
        assert!(
            functions.len() >= 2,
            "{plan:?} functions={}",
            functions.len()
        );
        let opaque_texts: Vec<_> = opaque
            .iter()
            .map(|capture| &source[capture.span.start as usize..capture.span.end as usize])
            .collect();
        assert!(
            opaque_texts.iter().any(|text| text.contains("total = 0")),
            "{plan:?} opaque={opaque_texts:?}"
        );
        assert!(
            opaque_texts
                .iter()
                .any(|text| text.contains("data + self.field")),
            "{plan:?} opaque={opaque_texts:?}"
        );
    }
}

#[test]
fn python_generated_session_edit_matches_fresh_parse_and_reuses_prefix() {
    let front = generated_front();
    let source = "def compute(x):\n    a = x + 1\n    b = a + 2\n    c = b + 3\n    d = c + 4\n    return d\n\ny = compute(2)\n";
    let tokens = front.tokenize(source).tokens;
    let mut session =
        IncrementalSession::open(front, ParsePlan::FullSyntax, source, ParseLimits::default())
            .unwrap();
    let fresh = parse(front, source, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
    assert_eq!(fresh.status, ParseStatus::Complete);
    assert_eq!(fresh.tree.root.token_count as usize, tokens.len());
    assert_eq!(session.status(), fresh.status);
    assert_eq!(session.diagnostics(), fresh.diagnostics.as_slice());
    assert!(green_trees_equal(&session.tree().root, &fresh.tree.root));

    let append_at = source.len() as u32;
    let updated = session
        .apply_edit(Edit::new(append_at, append_at, "z = 9\n"))
        .unwrap();
    let new_source = session.source();
    let fresh_new = parse(
        front,
        &new_source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(new_source.as_ref(), format!("{source}z = 9\n"));
    assert_eq!(updated.status, ParseStatus::Complete);
    assert_eq!(updated.status, fresh_new.status);
    assert_eq!(updated.diagnostics, fresh_new.diagnostics);
    assert!(
        updated.work.tokens < fresh_new.work.tokens,
        "reused prefix tokens should reduce work"
    );
    assert!(green_trees_equal(&updated.tree.root, &fresh_new.tree.root));
    assert_eq!(session.last_fallback_reason(), None);
    assert!(
        updated.work.reused_nodes > 0,
        "unchanged top-level prefix should reuse nodes"
    );
    let stats = session.incremental_state_stats();
    assert!(stats.items_parsed > 0, "session parser state was active");
    assert!(
        stats.checkpoints_recorded > 0,
        "long item session state should record checkpoints: {stats:?}"
    );

    let replace_start = new_source.find("compute(2)").unwrap() as u32 + 8;
    let updated2 = session
        .apply_edit(Edit::new(replace_start, replace_start + 1, "7"))
        .unwrap();
    let new_source2 = session.source();
    let fresh_new2 = parse(
        front,
        &new_source2,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(updated2.status, ParseStatus::Complete);
    assert_eq!(updated2.diagnostics, fresh_new2.diagnostics);
    assert!(green_trees_equal(
        &updated2.tree.root,
        &fresh_new2.tree.root
    ));
    assert_eq!(session.last_fallback_reason(), None);
    assert!(session.last_lex_converged());
    assert!(
        updated2.work.bytes_lexed < new_source2.len() as u64,
        "lexing resumed from a prefix checkpoint: {} of {}",
        updated2.work.bytes_lexed,
        new_source2.len()
    );
    session.reset_incremental_state();
}

#[test]
fn python_generated_recovered_edit_localizes_and_matches_fresh() {
    let frontend = generated_front();
    let source =
        "def broken():\n    return )\n\ndef healthy():\n    return 2\n\nvalue = healthy()\n";
    let before = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(before.status, ParseStatus::Recovered);
    assert!(!before.diagnostics.is_empty());
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap();
    let at = source.find("2").unwrap() as u32;
    let edit = Edit::new(at, at + 1, "3");
    let after = edit.apply(source).unwrap();
    let result = session.apply_edit(edit).unwrap();
    let fresh = parse(
        frontend,
        &after,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.status, fresh.status);
    assert_eq!(result.diagnostics, fresh.diagnostics);
    assert_eq!(result.tree.structural_dump(), fresh.tree.structural_dump());
    result.tree.validate_lossless(&after).unwrap();
    result.tree.validate_schema(frontend.spec()).unwrap();
    assert_eq!(session.last_fallback_reason(), None);
    assert_eq!(result.work.incremental_fallbacks, 0);
    assert!(result.work.bytes_reparsed <= after.len() as u64);
}

#[test]
#[ignore = "manual shared-host generated Python vs procedural timing baseline"]
fn measure_python_generated_vs_procedural() {
    use std::hint::black_box;
    use std::time::Instant;
    const RUNS: usize = 64;
    let unit = CLEAN_SOURCES.join("");
    let generated = generated_front();
    let procedural = procedural_front();
    for repeat in [1usize, 16] {
        let source = unit.repeat(repeat);
        for _ in 0..4 {
            black_box(parse(
                generated,
                &source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            ))
            .unwrap();
            black_box(parse(
                procedural,
                &source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            ))
            .unwrap();
        }
        let before_generated = alloc::snapshot();
        let started = Instant::now();
        for _ in 0..RUNS {
            black_box(parse(
                generated,
                &source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            ))
            .unwrap();
        }
        let generated_ns = started.elapsed().as_nanos() / RUNS as u128;
        let after_generated = alloc::snapshot();
        let before_procedural = alloc::snapshot();
        let started = Instant::now();
        for _ in 0..RUNS {
            black_box(parse(
                procedural,
                &source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            ))
            .unwrap();
        }
        let procedural_ns = started.elapsed().as_nanos() / RUNS as u128;
        let after_procedural = alloc::snapshot();
        eprintln!(
            "python_generated_perf source_bytes={} runs={RUNS} generated_ns={generated_ns} procedural_ns={procedural_ns} ratio={:.4} generated_allocated_bytes={} procedural_allocated_bytes={} generated_peak_extra_bytes={} procedural_peak_extra_bytes={}",
            source.len(),
            generated_ns as f64 / procedural_ns.max(1) as f64,
            after_generated
                .total_allocated_bytes
                .saturating_sub(before_generated.total_allocated_bytes)
                / RUNS as u64,
            after_procedural
                .total_allocated_bytes
                .saturating_sub(before_procedural.total_allocated_bytes)
                / RUNS as u64,
            after_generated
                .peak_bytes
                .saturating_sub(before_generated.live_bytes),
            after_procedural
                .peak_bytes
                .saturating_sub(before_procedural.live_bytes)
        );
    }
}

#[test]
fn python_generated_layout_handles_crlf_continuations_and_multiline_delimiters() {
    let sources = [
        "x = (1 +\r\n     2)\r\ny = x\r\n",
        "x = 1 + \\\n    2\ny = 3\n",
        "x = [\n    1,\n    2\n]\ny = x\n",
        "def f(x):\r\n    if x:\r\n        y = (x\r\n             + 1)\r\n        return y\r\n    return 0\r\ny = f(1)\r\n",
    ];
    let front = generated_front();
    for source in sources {
        let result = parse(front, source, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
        assert_eq!(result.status, ParseStatus::Complete, "{source:?}");
        assert!(result.diagnostics.is_empty(), "{source:?}");
        result.tree.validate_lossless(source).unwrap();
        assert_eq!(
            lossless_yield(&result.tree, source).as_deref(),
            Some(source),
            "{source:?}"
        );
    }
}

#[test]
fn python_generated_incremental_layout_resume_matches_fresh_across_edits() {
    let base = "def compute(x):\n    a = (x + 1)\n    b = [a,\n         a + 2]\n    return b[0]\n\ny = compute(1)\n";
    let front = generated_front();
    let mut session =
        IncrementalSession::open(front, ParsePlan::FullSyntax, base, ParseLimits::default())
            .unwrap();
    let replacements = ["", "z", " ", "\n", "(", ")", " + 1", "    ", "\r\n"];
    let mut state = 0xfeed_face_cafe_beefu64;
    let mut next = || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (state >> 33) as usize
    };
    let mut reused_less_than_full = 0usize;
    let mut localized_from_recovered = 0usize;
    for step in 0..32 {
        let len = session.source().len();
        let start = next() % (len + 1);
        let max_delete = (len - start).min(2);
        let delete = if max_delete == 0 {
            0
        } else {
            next() % (max_delete + 1)
        };
        let replacement = replacements[next() % replacements.len()];
        let edit = Edit::new(start as u32, (start + delete) as u32, replacement);
        let expected = edit.apply(session.source().as_ref()).unwrap();
        let previous_conservative =
            session.status() != ParseStatus::Complete || !session.diagnostics().is_empty();
        let updated = session
            .apply_edit(edit)
            .unwrap_or_else(|error| panic!("step {step} edit failed: {error:?}"));
        let new_source = session.source();
        assert_eq!(new_source.as_ref(), expected, "step {step}");
        let fresh = parse(
            front,
            &new_source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(
            updated.status, fresh.status,
            "step {step} source={new_source:?}"
        );
        assert_eq!(
            updated.diagnostics, fresh.diagnostics,
            "step {step} source={new_source:?}"
        );
        assert!(
            green_trees_equal(&updated.tree.root, &fresh.tree.root),
            "step {step} source={new_source:?}"
        );
        updated.tree.validate_lossless(new_source.as_ref()).unwrap();
        if previous_conservative {
            match session.last_fallback_reason() {
                Some("recovered_state_conservative") => {}
                None => localized_from_recovered += 1,
                other => panic!("unexpected fallback {other:?} step {step}"),
            }
        } else {
            assert_eq!(
                session.last_fallback_reason(),
                None,
                "step {step} source={new_source:?}"
            );
        }
        assert!(
            updated.work.bytes_lexed <= new_source.len() as u64,
            "step {step}"
        );
        if updated.work.bytes_lexed < new_source.len() as u64 {
            reused_less_than_full += 1;
        }
    }
    assert!(
        reused_less_than_full > 0,
        "incremental resumption should scan a suffix rather than the whole source"
    );
    assert!(
        localized_from_recovered > 0,
        "recovered generated Python edits should localize when region-owned"
    );
    session.reset_incremental_state();
}

#[test]
#[ignore = "manual shared-host generated Python incremental edit vs fresh parse timing"]
fn measure_python_generated_incremental_edit() {
    use std::hint::black_box;
    use std::time::Instant;
    const RUNS: usize = 32;
    let source = "def compute(a, b):\n    first = (a + 1)\n    second = [first,\n              b + 2]\n    if second[0] > 0:\n        return second[1] + first\n    return first\n\nresult = compute(2, 3)\n";
    let front = generated_front();
    let mut session =
        IncrementalSession::open(front, ParsePlan::FullSyntax, source, ParseLimits::default())
            .unwrap();
    let old_at = source.find("2, 3").unwrap() as u32;
    let mut incremental_ns = 0u128;
    let mut fresh_ns = 0u128;
    let mut bytes_lexed = 0u64;
    let mut reused_nodes = 0u64;
    let mut iterations = 0u128;
    for run in 0..RUNS {
        let replacement = if run % 2 == 0 { "7, 3" } else { "2, 3" };
        let edit = Edit::new(old_at, old_at + 4, replacement);
        let expected = edit.apply(session.source().as_ref()).unwrap();
        let started = Instant::now();
        let updated = session.apply_edit(edit).unwrap();
        incremental_ns += started.elapsed().as_nanos();
        let new_source = session.source();
        assert_eq!(new_source.as_ref(), expected);
        let started = Instant::now();
        let fresh = black_box(parse(
            front,
            &new_source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        ))
        .unwrap();
        fresh_ns += started.elapsed().as_nanos();
        assert_eq!(updated.status, fresh.status);
        assert!(green_trees_equal(&updated.tree.root, &fresh.tree.root));
        bytes_lexed += updated.work.bytes_lexed;
        reused_nodes += updated.work.reused_nodes;
        iterations += 1;
    }
    eprintln!(
        "python_generated_incremental source_bytes={} runs={} incremental_ns={} fresh_ns={} ratio={:.4} bytes_lexed_avg={} source_ratio={:.4} reused_nodes_avg={}",
        source.len(),
        iterations,
        incremental_ns / iterations,
        fresh_ns / iterations,
        incremental_ns as f64 / fresh_ns.max(1) as f64,
        bytes_lexed / iterations as u64,
        bytes_lexed as f64 / (iterations as f64 * source.len() as f64),
        reused_nodes / iterations as u64,
    );
    session.reset_incremental_state();
}

#[test]
fn python_generated_outline_session_edit_matches_fresh_projection() {
    let front = generated_front();
    let source = "def alpha(x):\n    hidden = x + 1\n    return hidden\n\nclass Beta:\n    def method(self, y):\n        return y * 2\n\nouter = 1\n";
    let mut session =
        IncrementalSession::open(front, ParsePlan::Outline, source, ParseLimits::default())
            .unwrap();
    let fresh = parse(front, source, ParsePlan::Outline, ParseLimits::default()).unwrap();
    assert_eq!(session.status(), fresh.status);
    assert!(green_trees_equal(&session.tree().root, &fresh.tree.root));
    let at = source.len() as u32;
    let updated = session
        .apply_edit(Edit::new(at, at, "tail = outer + 1\n"))
        .unwrap();
    let new_source = session.source();
    let fresh_new = parse(
        front,
        &new_source,
        ParsePlan::Outline,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(updated.status, ParseStatus::Complete);
    assert_eq!(updated.diagnostics, fresh_new.diagnostics);
    assert!(green_trees_equal(&updated.tree.root, &fresh_new.tree.root));
    updated.tree.validate_lossless(new_source.as_ref()).unwrap();
    assert_eq!(session.last_fallback_reason(), None);
    session.reset_incremental_state();
}
