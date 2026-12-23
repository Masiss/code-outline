//! M13 diagnostic probe: cold/warm parsing, incremental edits, queries,
//! mixed-language documents and lifecycle allocation/timing evidence.
use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::mixed::parse_mixed;
use code_outline::engine::query::{Pattern, SyntaxQuery, query};
use code_outline::engine::registry::find;
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
use code_outline::engine::tree::lossless_yield;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static CALLS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);

fn bump_peak(new_live: u64) {
    let mut peak = PEAK.load(Ordering::Relaxed);
    while new_live > peak {
        match PEAK.compare_exchange_weak(peak, new_live, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => break,
            Err(current) => peak = current,
        }
    }
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            CALLS.fetch_add(1, Ordering::Relaxed);
            BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
            let live =
                LIVE.fetch_add(layout.size() as u64, Ordering::Relaxed) + layout.size() as u64;
            bump_peak(live);
        }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) };
        LIVE.fetch_sub(layout.size() as u64, Ordering::Relaxed);
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            CALLS.fetch_add(1, Ordering::Relaxed);
            BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
            let live =
                LIVE.fetch_add(layout.size() as u64, Ordering::Relaxed) + layout.size() as u64;
            bump_peak(live);
        }
        ptr
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let out = unsafe { System.realloc(ptr, layout, new_size) };
        if !out.is_null() {
            CALLS.fetch_add(1, Ordering::Relaxed);
            BYTES.fetch_add(new_size as u64, Ordering::Relaxed);
            let old = layout.size() as u64;
            let new = new_size as u64;
            let live = if new >= old {
                LIVE.fetch_add(new - old, Ordering::Relaxed) + (new - old)
            } else {
                LIVE.fetch_sub(old - new, Ordering::Relaxed) - (old - new)
            };
            bump_peak(live);
        }
        out
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

#[derive(Clone, Copy)]
struct AllocSnap {
    calls: u64,
    bytes: u64,
    live: u64,
    peak: u64,
}
fn snap() -> AllocSnap {
    AllocSnap {
        calls: CALLS.load(Ordering::Relaxed),
        bytes: BYTES.load(Ordering::Relaxed),
        live: LIVE.load(Ordering::Relaxed),
        peak: PEAK.load(Ordering::Relaxed),
    }
}
fn stat_us(samples: &mut [u64]) -> (u64, u64, u64) {
    samples.sort_unstable();
    let n = samples.len();
    if n == 0 {
        return (0, 0, 0);
    }
    let med = samples[(n - 1) / 2];
    let p95 = samples[((n - 1) * 95) / 100];
    (med, p95, *samples.last().unwrap())
}
fn vmaxrss() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines().find_map(|l| {
                l.strip_prefix("VmHWM:")
                    .and_then(|v| v.split_whitespace().next())
                    .and_then(|v| v.parse().ok())
            })
        })
        .unwrap_or(0)
}
fn arg(args: &[String], name: &str) -> Option<String> {
    let key = name.trim_start_matches("--");
    args.iter()
        .position(|a| a.strip_prefix("--") == Some(key))
        .and_then(|i| args.get(i + 1))
        .cloned()
}
fn plan_of(name: &str) -> ParsePlan {
    match name {
        "surface" => ParsePlan::Surface,
        "outline" => ParsePlan::Outline,
        _ => ParsePlan::FullSyntax,
    }
}
fn validate(
    frontend: &dyn Frontend,
    source: &str,
    result: &code_outline::engine::frontend::CoreParseResult,
) {
    result.tree.validate_lossless(source).expect("lossless");
    result
        .tree
        .validate_schema(frontend.spec())
        .expect("schema");
    assert_eq!(
        lossless_yield(&result.tree, source).as_deref(),
        Some(source)
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = arg(&args, "mode").unwrap_or_else(|| "parse".into());
    let frontend_id = arg(&args, "--frontend");
    let source_path = arg(&args, "--source");
    let source = source_path
        .clone()
        .map(|p| std::fs::read_to_string(p).expect("read source"));
    if mode == "parse" {
        let frontend_id = frontend_id.unwrap();
        let source = source.unwrap();
        let fe = find(&frontend_id).unwrap_or_else(|| panic!("missing frontend {frontend_id}"));
        let plan = plan_of(&arg(&args, "plan").unwrap_or_else(|| "full".into()));
        let samples: usize = arg(&args, "samples")
            .map(|v| v.parse().unwrap())
            .unwrap_or(30);
        let warmup: usize = arg(&args, "warmup")
            .map(|v| v.parse().unwrap())
            .unwrap_or(3);
        let before = snap();
        let t0 = Instant::now();
        let first = parse(fe, &source, plan, ParseLimits::default()).expect("first parse");
        let cold_ns = t0.elapsed().as_nanos() as u64;
        let after_first = snap();
        validate(fe, &source, &first);
        let cold_retained = first.tree.stats().retained_bytes;
        let cold_work = first.work.clone();
        let cold_status = first.status;
        drop(first);
        let after_drop = snap();
        for _ in 0..warmup {
            let r = parse(fe, &source, plan, ParseLimits::default()).expect("warmup");
            std::hint::black_box(r.tree.stats().retained_bytes);
        }
        let mut samples_ns = Vec::with_capacity(samples);
        let _before_warm = snap();
        let mut total_calls = 0u64;
        let mut total_bytes = 0u64;
        let mut peak_extra = 0u64;
        let mut last_stats = None;
        for _ in 0..samples {
            let s0 = snap();
            let t = Instant::now();
            let r = parse(fe, &source, plan, ParseLimits::default()).expect("parse");
            let elapsed = t.elapsed().as_nanos() as u64;
            let s1 = snap();
            validate(fe, &source, &r);
            total_calls += s1.calls - s0.calls;
            total_bytes += s1.bytes - s0.bytes;
            peak_extra = peak_extra.max(s1.peak.saturating_sub(s0.live));
            last_stats = Some(r.tree.stats());
            samples_ns.push(elapsed);
            std::hint::black_box(r.tree.root.width);
        }
        let after_warm = snap();
        let (med, p95, max) = stat_us(&mut samples_ns);
        let st = last_stats.unwrap();
        println!(
            "frontend\t{frontend_id}\nplan\t{}\nbytes\t{}\nsamples\t{samples}\ncold_ns\t{cold_ns}\ncold_alloc_calls\t{}\ncold_alloc_bytes\t{}\ncold_live_growth\t{}\ncold_retained_bytes\t{cold_retained}\ncold_peak_extra\t{}\ncold_work_steps\t{}\ncold_work_tokens\t{}\ncold_work_nodes\t{}\ncold_status\t{:?}\nmed_ns\t{med}\np95_ns\t{p95}\nmax_ns\t{max}\nalloc_calls_per_parse\t{}\nalloc_bytes_per_parse\t{}\npeak_extra_after_parse\t{}\nwarm_live_end\t{}\ntree_nodes\t{}\ntree_tokens\t{}\ntree_retained_bytes\t{}\nvmhwm_kb\t{}",
            plan.name(),
            source.len(),
            after_first.calls - before.calls,
            after_first.bytes - before.bytes,
            after_first.live.saturating_sub(before.live),
            after_first.peak.saturating_sub(before.live),
            cold_work.steps,
            cold_work.tokens,
            cold_work.nodes,
            cold_status,
            total_calls / samples.max(1) as u64,
            total_bytes / samples.max(1) as u64,
            peak_extra,
            after_warm.live.saturating_sub(after_drop.live),
            st.nodes,
            st.tokens,
            st.retained_bytes,
            vmaxrss()
        );
        return;
    }
    if mode == "edit" {
        let frontend_id = frontend_id.unwrap();
        let source = source.unwrap();
        let fe = find(&frontend_id).unwrap();
        let marker = arg(&args, "marker").expect("marker");
        let from = arg(&args, "from").expect("from");
        let to = arg(&args, "to").expect("to");
        let warmup: usize = arg(&args, "warmup")
            .map(|v| v.parse().unwrap())
            .unwrap_or(8);
        let samples: usize = arg(&args, "samples")
            .map(|v| v.parse().unwrap())
            .unwrap_or(100);
        let pos = source.find(&marker).expect("marker") as u32 + marker.find(&from).unwrap() as u32;
        assert_eq!(from.len(), to.len());
        let plan = ParsePlan::FullSyntax;
        let s0 = snap();
        let t0 = Instant::now();
        let mut session =
            IncrementalSession::open(fe, plan, source.clone(), ParseLimits::default())
                .expect("open");
        let open_ns = t0.elapsed().as_nanos() as u64;
        let s1 = snap();
        let mut edit_times = Vec::with_capacity(warmup + samples);
        let mut total_calls = 0u64;
        let mut total_bytes = 0u64;
        let mut fallbacks = 0u64;
        let mut last_work = session.work().clone();
        let mut peak_extra = 0u64;
        for i in 0..warmup + samples {
            let current = session.source();
            let replacement = if current[pos as usize..pos as usize + from.len()] == from {
                to.as_str()
            } else {
                from.as_str()
            };
            let b = snap();
            let t = Instant::now();
            let r = session
                .apply_edit(Edit::new(pos, pos + from.len() as u32, replacement))
                .expect("edit");
            let elapsed = t.elapsed().as_nanos() as u64;
            let a = snap();
            assert_eq!(
                r.status,
                ParseStatus::Complete,
                "edit incomplete: {:?}",
                r.diagnostics.first()
            );
            r.tree
                .validate_lossless(session.source().as_ref())
                .expect("lossless");
            r.tree.validate_schema(fe.spec()).expect("schema");
            total_calls += a.calls - b.calls;
            total_bytes += a.bytes - b.bytes;
            peak_extra = peak_extra.max(a.peak.saturating_sub(b.live));
            fallbacks += r.work.incremental_fallbacks;
            last_work = r.work.clone();
            if i >= warmup {
                edit_times.push(elapsed);
            }
        }
        let (med, p95, max) = stat_us(&mut edit_times);
        let stats = session.incremental_state_stats();
        let s2 = snap();
        println!(
            "frontend\t{frontend_id}\nbytes\t{}\nmarker_pos\t{pos}\nopen_ns\t{open_ns}\nopen_alloc_calls\t{}\nopen_alloc_bytes\t{}\nopen_live_growth\t{}\nopen_retained_bytes\t{}\nmed_ns\t{med}\np95_ns\t{p95}\nmax_ns\t{max}\nalloc_calls_per_edit\t{}\nalloc_bytes_per_edit\t{}\npeak_extra_after_edit\t{}\nfallbacks\t{fallbacks}\nlast_reparsed_tokens\t{}\nlast_reused_tokens\t{}\nlast_steps\t{}\ncheckpoint_resumes\t{}\nfresh_actions\t{}\nresumed_actions\t{}\ncheckpoints_recorded\t{}\ncheckpoint_invalidations\t{}\ncheckpoint_count\t{}\nsession_checkpoint_retained_bytes\t{}\nsession_lex_checkpoint_bytes\t{}\nsession_retained_bytes\t{}\nlifecycle_live_growth\t{}\nvmhwm_kb\t{}",
            source.len(),
            s1.calls - s0.calls,
            s1.bytes - s0.bytes,
            s1.live.saturating_sub(s0.live),
            session.tree_stats().retained_bytes,
            total_calls / samples.max(1) as u64,
            total_bytes / samples.max(1) as u64,
            peak_extra,
            last_work.reparsed_tokens,
            last_work.reused_tokens,
            last_work.steps,
            stats.checkpoint_resumes,
            stats.fresh_actions,
            stats.resumed_actions,
            stats.checkpoints_recorded,
            stats.checkpoint_invalidations,
            stats.checkpoint_count,
            stats.retained_bytes,
            session.lex_checkpoint_storage_bytes(),
            session.tree_stats().retained_bytes,
            s2.live.saturating_sub(s1.live),
            vmaxrss()
        );
        return;
    }
    if mode == "query" {
        let frontend_id = frontend_id.unwrap();
        let source = source.unwrap();
        let fe = find(&frontend_id).unwrap();
        let samples: usize = arg(&args, "samples")
            .map(|v| v.parse().unwrap())
            .unwrap_or(1000);
        let result =
            parse(fe, &source, ParsePlan::FullSyntax, ParseLimits::default()).expect("parse");
        let root_kind = fe.spec().root_kind;
        let q = SyntaxQuery::single(Pattern::any_node().with_capture("node"));
        let q_root = SyntaxQuery::single(Pattern::node(root_kind).with_capture("root"));
        for _ in 0..10 {
            std::hint::black_box(query(&result.tree, &q).len());
        }
        let mut any_times = Vec::with_capacity(samples);
        let mut root_times = Vec::with_capacity(samples);
        let mut captures = 0;
        for _ in 0..samples {
            let t = Instant::now();
            let c = query(&result.tree, &q);
            any_times.push(t.elapsed().as_nanos() as u64);
            captures = c.len();
            let t = Instant::now();
            let c = query(&result.tree, &q_root);
            root_times.push(t.elapsed().as_nanos() as u64);
            std::hint::black_box(c.len());
        }
        let (med_any, p95_any, max_any) = stat_us(&mut any_times);
        let (med_root, p95_root, max_root) = stat_us(&mut root_times);
        println!(
            "frontend\t{frontend_id}\nbytes\t{}\nquery_captures\t{captures}\nany_med_ns\t{med_any}\nany_p95_ns\t{p95_any}\nany_max_ns\t{max_any}\nroot_med_ns\t{med_root}\nroot_p95_ns\t{p95_root}\nroot_max_ns\t{max_root}",
            source.len()
        );
        return;
    }
    if mode == "mixed" {
        let frontend_id = frontend_id.unwrap();
        let source = source.unwrap();
        let fe = find(&frontend_id).unwrap();
        let samples: usize = arg(&args, "samples")
            .map(|v| v.parse().unwrap())
            .unwrap_or(30);
        let first_s = snap();
        let t0 = Instant::now();
        let first =
            parse_mixed(fe, &source, ParsePlan::FullSyntax, ParseLimits::default()).expect("mixed");
        let cold_ns = t0.elapsed().as_nanos() as u64;
        let first_e = snap();
        let mut times = Vec::with_capacity(samples);
        let mut calls = 0u64;
        let mut bytes = 0u64;
        for _ in 0..samples {
            let b = snap();
            let t = Instant::now();
            let m = parse_mixed(fe, &source, ParsePlan::FullSyntax, ParseLimits::default())
                .expect("mixed");
            times.push(t.elapsed().as_nanos() as u64);
            let a = snap();
            calls += a.calls - b.calls;
            bytes += a.bytes - b.bytes;
            std::hint::black_box(m.regions.len());
        }
        let (med, p95, max) = stat_us(&mut times);
        let q = SyntaxQuery::single(Pattern::any_node().with_capture("n"));
        let mut q_times = Vec::with_capacity(100);
        for _ in 0..100 {
            let t = Instant::now();
            let c = first.query_embedded(&q, "typescript");
            q_times.push(t.elapsed().as_nanos() as u64);
            std::hint::black_box(c.len());
        }
        let (qmed, qp95, _) = stat_us(&mut q_times);
        let statuses: Vec<_> = first
            .regions
            .iter()
            .map(|r| {
                (
                    r.region.kind.name(),
                    r.region.language_id,
                    r.result.as_ref().map(|x| x.status),
                )
            })
            .collect();
        println!(
            "frontend\t{frontend_id}\nbytes\t{}\nregions\t{}\nregion_statuses\t{statuses:?}\ncold_ns\t{cold_ns}\ncold_alloc_bytes\t{}\ncold_retained_doc\t{}\ncold_region_retained\t{}\nmed_ns\t{med}\np95_ns\t{p95}\nmax_ns\t{max}\nalloc_calls_per_mixed\t{}\nalloc_bytes_per_mixed\t{}\nembedded_query_med_ns\t{qmed}\nembedded_query_p95_ns\t{qp95}",
            source.len(),
            first.regions.len(),
            first_e.bytes - first_s.bytes,
            first.document.tree.stats().retained_bytes,
            first
                .regions
                .iter()
                .filter_map(|r| r.result.as_ref())
                .map(|r| r.tree.stats().retained_bytes)
                .sum::<usize>(),
            calls / samples.max(1) as u64,
            bytes / samples.max(1) as u64
        );
        return;
    }
    if mode == "tokenize" {
        let frontend_id = frontend_id.unwrap();
        let source = source.unwrap();
        let fe = find(&frontend_id).unwrap();
        let samples: usize = arg(&args, "samples")
            .map(|v| v.parse().unwrap())
            .unwrap_or(100);
        let mut times = Vec::with_capacity(samples);
        let b = snap();
        let mut calls = 0u64;
        let mut bytes = 0u64;
        let mut last = None;
        for _ in 0..samples {
            let t = Instant::now();
            let lexed = fe.tokenize(&source);
            times.push(t.elapsed().as_nanos() as u64);
            let a = snap();
            calls += a.calls - b.calls;
            bytes += a.bytes - b.bytes;
            last = Some(lexed);
        }
        let lexed = last.unwrap();
        let (med, p95, max) = stat_us(&mut times);
        let vstart = Instant::now();
        for _ in 0..samples {
            code_outline::engine::lex::validate_lossless_tokens(&source, &lexed.tokens).unwrap();
        }
        let validate_ns = vstart.elapsed().as_nanos() as u64 / samples.max(1) as u64;
        println!(
            "frontend\t{frontend_id}\nbytes\t{}\ntokens\t{}\ndiagnostics\t{}\nmed_ns\t{med}\np95_ns\t{p95}\nmax_ns\t{max}\nvalidate_ns\t{validate_ns}\nalloc_calls_per_tokenize\t{}\nalloc_bytes_per_tokenize\t{}",
            source.len(),
            lexed.tokens.len(),
            lexed.diagnostics.len(),
            calls / samples.max(1) as u64,
            bytes / samples.max(1) as u64
        );
        return;
    }
    if mode == "lifecycle" {
        let manifest = source_path.expect("--source manifest");
        let text = std::fs::read_to_string(manifest).expect("manifest");
        let mut configs = Vec::new();
        for line in text.lines() {
            let mut p = line.split('\t');
            if let (Some(fe), Some(path)) = (p.next(), p.next()) {
                configs.push((fe.to_string(), path.to_string()));
            }
        }
        let before = snap();
        for (fe_id, path) in &configs {
            let src = std::fs::read_to_string(path).expect("read");
            let fe = find(fe_id).unwrap();
            let t = Instant::now();
            let r = parse(fe, &src, ParsePlan::FullSyntax, ParseLimits::default()).expect("parse");
            let ns = t.elapsed().as_nanos() as u64;
            validate(fe, &src, &r);
            let tree_ret = r.tree.stats().retained_bytes;
            drop(r);
            let s = snap();
            println!(
                "cold\t{fe_id}\tns\t{ns}\tbytes\t{}\tretained_tree\t{tree_ret}\tlive_after\t{}",
                src.len(),
                s.live
            );
        }
        let after_cold = snap();
        let mut sessions = Vec::new();
        for (fe_id, path) in &configs {
            let src = std::fs::read_to_string(path).expect("read");
            let fe = find(fe_id).unwrap();
            let session =
                IncrementalSession::open(fe, ParsePlan::FullSyntax, src, ParseLimits::default())
                    .expect("open");
            println!(
                "session\t{fe_id}\ttree_retained\t{}\tlex_checkpoints\t{}\tcheckpoint_stats\t{:?}",
                session.tree_stats().retained_bytes,
                session.lex_checkpoint_storage_bytes(),
                session.incremental_state_stats()
            );
            sessions.push(session);
        }
        let held = snap();
        println!(
            "summary\tartifacts_live_growth\t{}\tsessions_live_growth\t{}\tpeak_growth\t{}\tcold_total_live\t{}",
            after_cold.live.saturating_sub(before.live),
            held.live.saturating_sub(after_cold.live),
            held.peak.saturating_sub(before.live),
            after_cold.live.saturating_sub(before.live)
        );
        drop(sessions);
        let released = snap();
        println!(
            "summary\tafter_session_drop_live\t{}\tretained_after_drop\t{}\tleaked_vs_artifacts\t{}",
            released.live,
            released.live.saturating_sub(before.live),
            released.live.saturating_sub(after_cold.live)
        );
        return;
    }
    panic!("unknown mode {mode}");
}
