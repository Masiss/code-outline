//! Parse/tokenize throughput and repeated-parse reclamation measurements.

use crate::alloc;
use crate::corpus;
use crate::system::{self, Args};

use code_outline::engine::budget::{ParseBudget, ParseLimits};
use code_outline::engine::frontend::{ParsePlan, parse};
use code_outline::engine::lex::validate_lossless_tokens;
use code_outline::engine::registry::find;
use code_outline::engine::schema::NodeFlags;
use code_outline::engine::tree::{GreenChild, GreenNode, normalize_trivia};
use std::sync::Arc;
use std::time::Instant;

fn plan_from(value: &str) -> Result<ParsePlan, String> {
    match value {
        "full" | "fullsyntax" => Ok(ParsePlan::FullSyntax),
        "outline" => Ok(ParsePlan::Outline),
        "surface" => Ok(ParsePlan::Surface),
        other => Err(format!("unsupported plan '{other}'")),
    }
}

pub fn run_parse_workload(raw: &[String]) -> Result<(), String> {
    let args = Args::parse(raw)?;
    let language = args.required("lang")?;
    let plan = plan_from(args.get("plan").unwrap_or("full"))?;
    let units = args.usize_or("units", 512)?;
    let repeats = args.usize_or("repeats", 3)?;
    let validate = args.bool_or("validate", true)?;
    let language_id = corpus::language_id(language)?;
    let frontend = find(language_id).ok_or_else(|| format!("missing frontend {language_id}"))?;
    let source = corpus::generate(language, units)?;
    let limits = ParseLimits::default();
    println!("probe=parse-workload");
    println!("language={language_id}");
    println!("plan={}", plan.name());
    println!("units={units}");
    println!("repeats={repeats}");
    println!("source_bytes={}", source.len());
    println!("source_fnv1a64={}", system::fnv1a64(source.as_bytes()));
    system::print_process_state("process_before");

    // Tokenization phase.
    let warm = frontend.tokenize(&source);
    validate_lossless_tokens(&source, &warm.tokens)
        .map_err(|error| format!("tokenize warmup validation failed: {error}"))?;
    println!("tokens.count={}", warm.tokens.len());
    println!("tokens.diagnostics={}", warm.diagnostics.len());
    drop(warm);
    alloc::reset_peak();
    let before = alloc::snapshot();
    let mut token_samples = Vec::with_capacity(repeats);
    for _ in 0..repeats {
        let start = Instant::now();
        let lexed = frontend.tokenize(&source);
        let elapsed = start.elapsed().as_nanos() as u64;
        validate_lossless_tokens(&source, &lexed.tokens)
            .map_err(|error| format!("tokenize timed validation failed: {error}"))?;
        token_samples.push(elapsed);
        drop(lexed);
    }
    let token_after = alloc::snapshot();
    println!(
        "tokenize.total_allocated_delta_bytes={}",
        token_after
            .total_allocated_bytes
            .saturating_sub(before.total_allocated_bytes)
    );
    println!(
        "tokenize.peak_above_baseline_bytes={}",
        token_after.peak_bytes.saturating_sub(before.live_bytes)
    );
    println!("tokenize.live_after_bytes={}", token_after.live_bytes);
    println!(
        "tokenize.alloc_calls_delta={}",
        token_after.alloc_calls.saturating_sub(before.alloc_calls)
    );
    println!(
        "tokenize.realloc_calls_delta={}",
        token_after
            .realloc_calls
            .saturating_sub(before.realloc_calls)
    );
    println!(
        "tokenize.free_calls_delta={}",
        token_after.free_calls.saturating_sub(before.free_calls)
    );
    system::print_u64_samples("tokenize", &token_samples);

    // Parse phase.
    let warm = parse(frontend, &source, plan, limits)
        .map_err(|error| format!("parse warmup failed: {error:?}"))?;
    println!("parse.warmup_status={}", warm.status);
    println!("parse.warmup_diagnostics={}", warm.diagnostics.len());
    drop(warm);
    alloc::reset_peak();
    let before = alloc::snapshot();
    let mut parse_samples = Vec::with_capacity(repeats);
    let mut drop_samples = Vec::with_capacity(repeats);
    let mut last_summary = None;
    for _ in 0..repeats {
        let start = Instant::now();
        let result = parse(frontend, &source, plan, limits)
            .map_err(|error| format!("parse timed run failed: {error:?}"))?;
        let elapsed = start.elapsed().as_nanos() as u64;
        let drop_start = Instant::now();
        let summary = (
            result.status,
            result.diagnostics.len(),
            result.tree.stats(),
            result.work.clone(),
        );
        drop(result);
        drop_samples.push(drop_start.elapsed().as_nanos() as u64);
        parse_samples.push(elapsed);
        last_summary = Some(summary);
    }
    let parse_after = alloc::snapshot();
    let (status, diagnostics, stats, work) = last_summary.ok_or("no parse samples")?;
    println!("parse.status={status}");
    println!("parse.diagnostics={diagnostics}");
    println!("parse.tree_nodes={}", stats.nodes);
    println!("parse.tree_tokens={}", stats.tokens);
    println!("parse.tree_source_bytes={}", stats.source_bytes);
    println!("parse.tree_retained_bytes={}", stats.retained_bytes);
    println!("parse.tree_max_depth={}", stats.max_depth);
    println!("parse.work_tokens={}", work.tokens);
    println!("parse.work_steps={}", work.steps);
    println!("parse.work_nodes={}", work.nodes);
    println!("parse.work_inspected_bytes={}", work.inspected_bytes);
    println!(
        "parse.total_allocated_delta_bytes={}",
        parse_after
            .total_allocated_bytes
            .saturating_sub(before.total_allocated_bytes)
    );
    println!(
        "parse.peak_above_baseline_bytes={}",
        parse_after.peak_bytes.saturating_sub(before.live_bytes)
    );
    println!("parse.live_after_bytes={}", parse_after.live_bytes);
    println!(
        "parse.alloc_calls_delta={}",
        parse_after.alloc_calls.saturating_sub(before.alloc_calls)
    );
    println!(
        "parse.realloc_calls_delta={}",
        parse_after
            .realloc_calls
            .saturating_sub(before.realloc_calls)
    );
    println!(
        "parse.free_calls_delta={}",
        parse_after.free_calls.saturating_sub(before.free_calls)
    );
    system::print_u64_samples("parse", &parse_samples);
    system::print_u64_samples("parse_drop", &drop_samples);

    if validate {
        let check = parse(frontend, &source, plan, limits)
            .map_err(|error| format!("parse validation run failed: {error:?}"))?;
        check
            .tree
            .validate_lossless(&source)
            .map_err(|error| format!("lossless validation failed: {error}"))?;
        check
            .tree
            .validate_schema(frontend.spec())
            .map_err(|error| format!("schema validation failed: {error}"))?;
        println!("parse.validation=pass");
        drop(check);
    }
    system::print_process_state("process_after");
    Ok(())
}

pub fn run_memory_churn(raw: &[String]) -> Result<(), String> {
    let args = Args::parse(raw)?;
    let language = args.required("lang")?;
    let units = args.usize_or("units", 256)?;
    let cycles = args.usize_or("cycles", 12)?;
    let language_id = corpus::language_id(language)?;
    let frontend = find(language_id).ok_or_else(|| format!("missing frontend {language_id}"))?;
    let source = corpus::generate(language, units)?;
    let limits = ParseLimits::default();
    println!("probe=memory-churn");
    println!("language={language_id}");
    println!("units={units}");
    println!("cycles={cycles}");
    println!("source_bytes={}", source.len());
    println!("source_fnv1a64={}", system::fnv1a64(source.as_bytes()));
    system::print_process_state("process_before");
    let baseline = alloc::snapshot();
    let mut samples = Vec::with_capacity(cycles);
    for cycle in 0..cycles {
        let start = Instant::now();
        let result = parse(frontend, &source, ParsePlan::FullSyntax, limits)
            .map_err(|error| format!("churn parse failed: {error:?}"))?;
        result
            .tree
            .validate_lossless(&source)
            .map_err(|error| format!("churn lossless failed: {error}"))?;
        let live_retained = result.tree.retained_bytes();
        drop(result);
        let elapsed = start.elapsed().as_nanos() as u64;
        let current = alloc::snapshot();
        println!(
            "cycle={cycle} elapsed_ns={elapsed} live_bytes={} peak_bytes={} tree_retained_bytes={live_retained}",
            current.live_bytes, current.peak_bytes
        );
        samples.push(current.live_bytes);
    }
    let after = alloc::snapshot();
    println!("baseline_live_bytes={}", baseline.live_bytes);
    println!("final_live_bytes={}", after.live_bytes);
    println!("peak_live_bytes={}", after.peak_bytes);
    println!(
        "live_growth_bytes={}",
        after.live_bytes.saturating_sub(baseline.live_bytes)
    );
    system::print_u64_samples("churn_live_bytes", &samples);
    system::print_process_state("process_after");
    Ok(())
}

pub fn run_profile_phases(raw: &[String]) -> Result<(), String> {
    let args = Args::parse(raw)?;
    let language = args.required("lang")?;
    let units = args.usize_or("units", 512)?;
    let repeats = args.usize_or("repeats", 3)?;
    let language_id = corpus::language_id(language)?;
    let frontend = find(language_id).ok_or_else(|| format!("missing frontend {language_id}"))?;
    let source = corpus::generate(language, units)?;
    let limits = ParseLimits::default();
    println!("probe=profile-phases");
    println!("language={language_id}");
    println!("units={units}");
    println!("source_bytes={}", source.len());
    let mut tokenize_ns = Vec::new();
    let mut parse_ns = Vec::new();
    let mut lossless_ns = Vec::new();
    let mut schema_ns = Vec::new();
    let mut walk_ns = Vec::new();
    let mut stats_ns = Vec::new();
    for _ in 0..repeats {
        let start = Instant::now();
        let lexed = frontend.tokenize(&source);
        tokenize_ns.push(start.elapsed().as_nanos() as u64);
        drop(lexed);
        let start = Instant::now();
        let result = parse(frontend, &source, ParsePlan::FullSyntax, limits)
            .map_err(|error| format!("profile parse failed: {error:?}"))?;
        parse_ns.push(start.elapsed().as_nanos() as u64);
        let start = Instant::now();
        result
            .tree
            .validate_lossless(&source)
            .map_err(|error| format!("profile lossless failed: {error}"))?;
        lossless_ns.push(start.elapsed().as_nanos() as u64);
        let start = Instant::now();
        result
            .tree
            .validate_schema(frontend.spec())
            .map_err(|error| format!("profile schema failed: {error}"))?;
        schema_ns.push(start.elapsed().as_nanos() as u64);
        let start = Instant::now();
        let mut items = 0usize;
        for _ in result.tree.walk() {
            items += 1;
        }
        std::hint::black_box(items);
        walk_ns.push(start.elapsed().as_nanos() as u64);
        let start = Instant::now();
        let stats = result.tree.stats();
        std::hint::black_box(stats);
        stats_ns.push(start.elapsed().as_nanos() as u64);
        drop(result);
    }
    system::print_u64_samples("phase.tokenize", &tokenize_ns);
    system::print_u64_samples("phase.parse_total", &parse_ns);
    system::print_u64_samples("phase.validate_lossless", &lossless_ns);
    system::print_u64_samples("phase.validate_schema", &schema_ns);
    system::print_u64_samples("phase.walk", &walk_ns);
    system::print_u64_samples("phase.stats", &stats_ns);
    Ok(())
}

/// Attribute parse allocations across tokenization, per-item event/tree
/// construction, trivia normalization, and the full public parse driver.
pub fn run_profile_alloc(raw: &[String]) -> Result<(), String> {
    let args = Args::parse(raw)?;
    let language = args.required("lang")?;
    let units = args.usize_or("units", 512)?;
    let language_id = corpus::language_id(language)?;
    let frontend = find(language_id).ok_or_else(|| format!("missing frontend {language_id}"))?;
    let source = corpus::generate(language, units)?;
    let limits = ParseLimits::default();
    let plan = ParsePlan::FullSyntax;

    println!("probe=profile-alloc");
    println!("language={language_id}");
    println!("units={units}");
    println!("source_bytes={}", source.len());
    println!("source_fnv1a64={}", system::fnv1a64(source.as_bytes()));
    println!(
        "lossless_token_size={}",
        std::mem::size_of::<code_outline::engine::lex::LosslessToken>()
    );
    println!(
        "syntax_event_size={}",
        std::mem::size_of::<code_outline::engine::events::SyntaxEvent>()
    );
    println!("green_child_size={}", std::mem::size_of::<GreenChild>());
    println!("green_node_size={}", std::mem::size_of::<GreenNode>());

    let before = alloc::snapshot();
    let start = Instant::now();
    let lexed = frontend.tokenize(&source);
    let tokenize_ns = start.elapsed().as_nanos() as u64;
    let after = alloc::snapshot();
    println!("tokens={}", lexed.tokens.len());
    println!("tokenize.ns={tokenize_ns}");
    println!(
        "tokenize.allocated_bytes={}",
        after
            .total_allocated_bytes
            .saturating_sub(before.total_allocated_bytes)
    );
    println!(
        "tokenize.alloc_calls={}",
        after.alloc_calls.saturating_sub(before.alloc_calls)
    );
    println!(
        "tokenize.realloc_calls={}",
        after.realloc_calls.saturating_sub(before.realloc_calls)
    );
    println!(
        "tokenize.free_calls={}",
        after.free_calls.saturating_sub(before.free_calls)
    );

    let mut budget = ParseBudget::new(limits, source.len());
    let tokens = &lexed.tokens;
    let mut nodes: Vec<Arc<GreenNode>> = Vec::new();
    let mut index = 0usize;
    let mut items = 0usize;
    let mut item_allocated = 0u64;
    let mut item_alloc_calls = 0u64;
    let mut item_realloc_calls = 0u64;
    let mut item_ns = 0u64;
    while index < tokens.len() {
        while index < tokens.len() && tokens[index].is_trivia() {
            index += 1;
        }
        if index >= tokens.len() {
            break;
        }
        let item_start = index;
        let b = alloc::snapshot();
        let t = Instant::now();
        let parsed = frontend
            .parse_top_item(&source, tokens, index, plan, &mut budget)
            .map_err(|reason| format!("item parse failed: {reason}"))?;
        item_ns = item_ns.saturating_add(t.elapsed().as_nanos() as u64);
        let a = alloc::snapshot();
        item_allocated = item_allocated.saturating_add(
            a.total_allocated_bytes
                .saturating_sub(b.total_allocated_bytes),
        );
        item_alloc_calls =
            item_alloc_calls.saturating_add(a.alloc_calls.saturating_sub(b.alloc_calls));
        item_realloc_calls =
            item_realloc_calls.saturating_add(a.realloc_calls.saturating_sub(b.realloc_calls));
        if parsed.next_token <= item_start || parsed.next_token > tokens.len() {
            return Err(format!("item parser made no progress at {item_start}"));
        }
        nodes.push(parsed.node);
        index = parsed.next_token;
        items += 1;
    }
    println!("items={items}");
    println!("items.ns={item_ns}");
    println!("items.allocated_bytes={item_allocated}");
    println!(
        "items.allocated_per_item={}",
        item_allocated / items.max(1) as u64
    );
    println!("items.alloc_calls={item_alloc_calls}");
    println!("items.realloc_calls={item_realloc_calls}");
    fn count_leading(node: &GreenNode, counts: &mut (usize, usize)) {
        counts.0 += 1;
        let leading = matches!(
            node.children.first(),
            Some(GreenChild::Token(token)) if token.flags.contains(code_outline::engine::schema::TokenFlags::TRIVIA)
        );
        if leading {
            counts.1 += 1;
        }
        for child in node.children.iter() {
            if let GreenChild::Node { node, .. } = child {
                count_leading(node, counts);
            }
        }
    }
    let mut leading_counts = (0usize, 0usize);
    for node in &nodes {
        count_leading(node, &mut leading_counts);
    }
    println!("items.nodes={}", leading_counts.0);
    println!("items.nodes_with_leading_trivia={}", leading_counts.1);

    let width = nodes
        .iter()
        .fold(0u32, |sum, node| sum.saturating_add(node.width));
    let children: Vec<GreenChild> = nodes
        .into_iter()
        .map(|node| GreenChild::Node { field: 0, node })
        .collect();
    let b = alloc::snapshot();
    let t = Instant::now();
    let raw_root = Arc::new(GreenNode::new(
        frontend.spec().root_kind,
        width,
        NodeFlags::NONE,
        children.into_boxed_slice(),
    ));
    let normalized = normalize_trivia(&raw_root);
    let normalize_ns = t.elapsed().as_nanos() as u64;
    let a = alloc::snapshot();
    println!("normalize.ns={normalize_ns}");
    println!(
        "normalize.allocated_bytes={}",
        a.total_allocated_bytes
            .saturating_sub(b.total_allocated_bytes)
    );
    println!(
        "normalize.alloc_calls={}",
        a.alloc_calls.saturating_sub(b.alloc_calls)
    );
    println!(
        "normalize.realloc_calls={}",
        a.realloc_calls.saturating_sub(b.realloc_calls)
    );
    let normalized_tree = code_outline::engine::tree::CoreTree::new(normalized);
    let stats = normalized_tree.stats();
    println!("tree.nodes={}", stats.nodes);
    println!("tree.tokens={}", stats.tokens);
    println!("tree.max_depth={}", stats.max_depth);
    println!("tree.retained_bytes={}", normalized_tree.retained_bytes());
    drop(normalized_tree);

    alloc::reset_peak();
    let b = alloc::snapshot();
    let t = Instant::now();
    let full = parse(frontend, &source, plan, limits)
        .map_err(|error| format!("full parse failed: {error:?}"))?;
    let full_ns = t.elapsed().as_nanos() as u64;
    let a = alloc::snapshot();
    println!("full.ns={full_ns}");
    println!(
        "full.allocated_bytes={}",
        a.total_allocated_bytes
            .saturating_sub(b.total_allocated_bytes)
    );
    println!(
        "full.alloc_calls={}",
        a.alloc_calls.saturating_sub(b.alloc_calls)
    );
    println!(
        "full.realloc_calls={}",
        a.realloc_calls.saturating_sub(b.realloc_calls)
    );
    println!(
        "full.free_calls={}",
        a.free_calls.saturating_sub(b.free_calls)
    );
    println!(
        "full.peak_above_baseline_bytes={}",
        a.peak_bytes.saturating_sub(b.live_bytes)
    );
    println!("full.tree_nodes={}", full.tree.stats().nodes);
    println!("full.tree_tokens={}", full.tree.stats().tokens);
    println!("full.status={:?}", full.status);
    system::print_process_state("process_after");
    Ok(())
}
