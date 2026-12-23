//! M13-B bounded architecture pressure probe.
//!
//! Compares the existing canonical-LR(1)/LALR(1) grammar builders, reports
//! adjacent lexical checkpoint-state reuse potential on the frozen M5
//! workloads, and records honest outcomes for representative difficult syntax.
use code_outline::engine::budget::ParseLimits;
use code_outline::engine::frontend::{ParsePlan, parse};
use code_outline::engine::grammar::lr::{
    ConflictKind, ConflictResolution, TableAlgorithm, build_table,
};
use code_outline::engine::grammar::research::e1_models::parse_annotated_grammar;
use code_outline::engine::registry::find;
use code_outline::engine::tree::lossless_yield;
use std::fs;
use std::path::Path;

const GRAMMARS: &[(&str, &str)] = &[
    (
        "javascript-generated",
        include_str!("../grammars/js_subset.gr"),
    ),
    (
        "python-generated",
        include_str!("../grammars/python_subset.gr"),
    ),
    ("go-generated", include_str!("../grammars/go_subset.gr")),
    ("rust-generated", include_str!("../grammars/rust_subset.gr")),
    (
        "csharp-generated",
        include_str!("../grammars/csharp_subset.gr"),
    ),
    ("c-generated", include_str!("../grammars/c_subset.gr")),
    ("cpp-generated", include_str!("../grammars/cpp_subset.gr")),
    ("java-generated", include_str!("../grammars/java_subset.gr")),
];

fn grammar_tables() {
    println!(
        "grammar\talgorithm\tstates\taction_bytes\tgoto_bytes\tconflicts\tprecedence\tglr\tunresolved\tbuild_error"
    );
    for (name, source) in GRAMMARS {
        let (grammar, _) = parse_annotated_grammar(source);
        for algorithm in [TableAlgorithm::Lalr1, TableAlgorithm::CanonicalLr1] {
            match build_table(&grammar, algorithm) {
                Ok(table) => {
                    let precedence = table
                        .conflicts
                        .iter()
                        .filter(|c| c.resolution == ConflictResolution::Precedence)
                        .count();
                    let glr = table
                        .conflicts
                        .iter()
                        .filter(|c| c.resolution == ConflictResolution::Glr)
                        .count();
                    let unresolved = table
                        .conflicts
                        .iter()
                        .filter(|c| c.resolution == ConflictResolution::Unresolved)
                        .count();
                    let shift_reduce = table
                        .conflicts
                        .iter()
                        .filter(|c| c.kind == ConflictKind::ShiftReduce)
                        .count();
                    let reduce_reduce = table
                        .conflicts
                        .iter()
                        .filter(|c| c.kind == ConflictKind::ReduceReduce)
                        .count();
                    let action_bytes = table.action_codes.len() * std::mem::size_of::<i32>();
                    let goto_bytes = table.gotos.len() * std::mem::size_of::<u32>();
                    println!(
                        "{name}\t{}\t{}\t{action_bytes}\t{goto_bytes}\t{}(SR={shift_reduce},RR={reduce_reduce})\t{precedence}\t{glr}\t{unresolved}\t",
                        algorithm.name(),
                        table.state_count,
                        table.conflicts.len()
                    );
                    for conflict in &table.conflicts {
                        println!(
                            "  conflict state={} terminal={} kind={} resolution={} productions={:?}",
                            conflict.state,
                            grammar.terminals[conflict.terminal as usize],
                            conflict.kind.name(),
                            conflict.resolution.name(),
                            conflict.productions
                        );
                    }
                }
                Err(errors) => {
                    println!(
                        "{name}\t{}\t0\t0\t0\t0\t0\t0\t0\t{}",
                        algorithm.name(),
                        errors
                            .iter()
                            .map(|e| e.message.as_str())
                            .collect::<Vec<_>>()
                            .join(" | ")
                    );
                }
            }
        }
    }
}

fn checkpoint_states(workload_dir: &Path) {
    println!(
        "frontend\tworkload_bytes\ttokens\tcheckpoints\tcheckpoint_record_bytes\tstate_arena_bytes\tcheckpoint_bytes\tadjacent_equal_runs\tbytes_saved_if_adjacent_deduped"
    );
    for (frontend_id, filename) in [
        ("javascript-generated", "inc_js.js"),
        ("python-generated", "inc_py.py"),
        ("go-generated", "inc_go.go"),
    ] {
        let path = workload_dir.join(filename);
        let source =
            fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let frontend = find(frontend_id).unwrap();
        let lex = frontend.tokenize_document(&source);
        let mut equal_runs = 0usize;
        let mut potential_saved = 0usize;
        let mut previous: Option<&[u8]> = None;
        for checkpoint in &lex.checkpoints {
            let start = checkpoint.state_start as usize;
            let end = start + checkpoint.state_len as usize;
            let state = &lex.states[start..end];
            if let Some(old) = previous
                && old == state
            {
                equal_runs += 1;
                potential_saved += state.len();
            }
            previous = Some(state);
        }
        let checkpoint_record_bytes = lex.checkpoints.len()
            * std::mem::size_of::<code_outline::engine::lex_incremental::LexCheckpoint>();
        println!(
            "{frontend_id}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            source.len(),
            lex.lexed.tokens.len(),
            lex.checkpoints.len(),
            checkpoint_record_bytes,
            lex.states.len(),
            lex.checkpoint_storage_bytes(),
            equal_runs,
            potential_saved
        );
    }
}

fn checkpoint_offset_invariant() {
    let portfolios: &[(&str, &[&str])] = &[
        (
            "javascript-generated",
            &[
                "tests/fixtures/m6/corpus/javascript",
                "tests/fixtures/m6/conformance",
            ],
        ),
        (
            "python-generated",
            &[
                "tests/fixtures/m6/corpus/python",
                "tests/fixtures/m6/conformance",
            ],
        ),
        (
            "go-generated",
            &[
                "tests/fixtures/m6/corpus/go",
                "tests/fixtures/m6/conformance",
            ],
        ),
        (
            "rust-generated",
            &[
                "tests/fixtures/m7/corpus/rust",
                "tests/fixtures/m7/conformance/rust",
            ],
        ),
        (
            "csharp-generated",
            &[
                "tests/fixtures/m7/corpus/csharp",
                "tests/fixtures/m7/conformance/csharp",
            ],
        ),
        (
            "typescript",
            &[
                "tests/fixtures/m7/corpus/typescript",
                "tests/fixtures/m7/conformance/typescript",
            ],
        ),
        (
            "c-generated",
            &[
                "tests/fixtures/m9/corpus/c",
                "tests/fixtures/m9/conformance/c",
            ],
        ),
        (
            "cpp-generated",
            &[
                "tests/fixtures/m9/corpus/cpp",
                "tests/fixtures/m9/conformance/cpp",
            ],
        ),
        (
            "java-generated",
            &[
                "tests/fixtures/m9/corpus/java",
                "tests/fixtures/m9/conformance/java",
            ],
        ),
        (
            "vue",
            &[
                "tests/fixtures/m11/corpus/vue",
                "tests/fixtures/m11/conformance/vue",
            ],
        ),
        (
            "svelte",
            &[
                "tests/fixtures/m11/corpus/svelte",
                "tests/fixtures/m11/conformance/svelte",
            ],
        ),
    ];
    println!(
        "frontend\tfiles\tcheckpointed_docs\tcheckpoints\toffset_mismatches\tshape_mismatches\tfirst_mismatch"
    );
    for (frontend_id, roots) in portfolios {
        let frontend =
            find(frontend_id).unwrap_or_else(|| panic!("missing frontend {frontend_id}"));
        let mut files = 0usize;
        let mut docs = 0usize;
        let mut checkpoints = 0usize;
        let mut offset_mismatches = 0usize;
        let mut shape_mismatches = 0usize;
        let mut first = String::new();
        for root in *roots {
            let root = Path::new(root);
            if !root.exists() {
                continue;
            }
            for entry in walkdir(root) {
                let Ok(source) = fs::read_to_string(&entry) else {
                    continue;
                };
                files += 1;
                let lex = frontend.tokenize_document(&source);
                if lex.checkpoints.is_empty() {
                    continue;
                }
                docs += 1;
                if lex.checkpoints.len() != lex.lexed.tokens.len() + 1 {
                    shape_mismatches += 1;
                    if first.is_empty() {
                        first = format!("{} checkpoint/token count", entry.display());
                    }
                    continue;
                }
                checkpoints += lex.checkpoints.len();
                for (index, token) in lex.lexed.tokens.iter().enumerate() {
                    if lex.checkpoint_byte_offset(index) != Some(token.span.start) {
                        offset_mismatches += 1;
                        if first.is_empty() {
                            first = format!(
                                "{} token {index}: derived={:?} token={}",
                                entry.display(),
                                lex.checkpoint_byte_offset(index),
                                token.span.start
                            );
                        }
                    }
                }
                if !lex.checkpoints.is_empty() {
                    let eof = lex.lexed.tokens.last().map_or(0, |token| token.span.end);
                    if lex.checkpoint_byte_offset(lex.lexed.tokens.len())
                        != Some(source.len() as u32)
                        || eof != source.len() as u32
                    {
                        offset_mismatches += 1;
                        if first.is_empty() {
                            first = format!(
                                "{} EOF: derived={:?} token_end={} src={}",
                                entry.display(),
                                lex.checkpoint_byte_offset(lex.lexed.tokens.len()),
                                eof,
                                source.len()
                            );
                        }
                    }
                }
            }
        }
        println!(
            "{frontend_id}\t{files}\t{docs}\t{checkpoints}\t{offset_mismatches}\t{shape_mismatches}\t{first}"
        );
    }
}

fn walkdir(root: &Path) -> Vec<std::path::PathBuf> {
    let mut result = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(path) = pending.pop() {
        let Ok(entries) = fs::read_dir(path) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.is_file() {
                result.push(path);
            }
        }
    }
    result.sort();
    result
}

fn pressure_cases() {
    let cases: &[(&str, &str, &str)] = &[
        (
            "rust-generated",
            "rust-closure",
            "fn main() { let f = |x: i32| x + 1; }\n",
        ),
        (
            "rust-generated",
            "rust-generic-turbofish",
            "fn id<T>(x: T) -> T { x }\nfn main() { let x = id::<i32>(1); }\n",
        ),
        (
            "go-generated",
            "go-function-literal",
            "package p\nfunc f() { g := func(x int) int { return x }; _ = g(1) }\n",
        ),
        (
            "go-generated",
            "go-type-control-header",
            "package p\ntype Item struct { value int }\nfunc f() { if x := 1; x > 0 { _ = x }; for i := 0; i < 2; i++ { _ = i } }\n",
        ),
        (
            "go-generated",
            "go-generic-instantiation",
            "package p\nfunc id[T any](x T) T { return x }\nfunc f() { _ = id[int](1) }\n",
        ),
        (
            "rust-generated",
            "rust-closure-generic-interaction",
            "fn id<T>(x: T) -> T { x }\nfn f() { let item = id::<i32>(1); let closure = |x: i32| x + item; let _ = closure(2); }\n",
        ),
        (
            "cpp-generated",
            "cpp-decl-expression-template",
            "template<class T> T f(T x) { T(y); return x < y ? x : y; }\n",
        ),
        (
            "c-generated",
            "c-declaration-expression",
            "int f(void) { int x = (int)sizeof(int); return x; }\n",
        ),
        (
            "typescript",
            "ts-generic-arrow",
            "const f = <T,>(x: T): T => x;\n",
        ),
        (
            "typescript",
            "ts-contextual-function-type",
            "const apply: (x: number) => number = x => x + 1;\n",
        ),
        (
            "typescript",
            "ts-type-argument-context",
            "const x = foo<string>(value);\n",
        ),
    ];
    println!(
        "frontend\tcase\tstatus\tdiagnostic_count\tdiagnostic_kinds_spans\tlossless\troot_children"
    );
    for (frontend_id, label, source) in cases {
        let frontend =
            find(frontend_id).unwrap_or_else(|| panic!("missing frontend {frontend_id}"));
        match parse(
            frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        ) {
            Ok(result) => {
                let lossless = lossless_yield(&result.tree, source).as_deref() == Some(*source);
                let diagnostics = result
                    .diagnostics
                    .iter()
                    .map(|diagnostic| {
                        format!(
                            "{:?}@{}-{}",
                            diagnostic.kind, diagnostic.span.start, diagnostic.span.end
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                println!(
                    "{frontend_id}\t{label}\t{:?}\t{}\t{}\t{}\t{}",
                    result.status,
                    result.diagnostics.len(),
                    diagnostics,
                    lossless,
                    result.tree.root.children.len()
                );
            }
            Err(error) => println!("{frontend_id}\t{label}\tERROR:{}\t-\t-\tfalse\t-", error),
        }
    }
}

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let mode = args.first().map(String::as_str).unwrap_or("all");
    match mode {
        "tables" => grammar_tables(),
        "states" => checkpoint_states(Path::new(
            args.get(1)
                .map(String::as_str)
                .unwrap_or(".cache/m5-gate-c/workloads"),
        )),
        "pressure" => pressure_cases(),
        "offsets" => checkpoint_offset_invariant(),
        "all" => {
            grammar_tables();
            checkpoint_states(Path::new(".cache/m5-gate-c/workloads"));
            checkpoint_offset_invariant();
            pressure_cases();
        }
        _ => {
            panic!("usage: m13b_research_probe [tables|states [workload-dir]|offsets|pressure|all]")
        }
    }
}
