//! Incremental edit-trace qualification: correctness, selectivity, latency,
//! allocation traffic, and long-history snapshot reclamation.

use crate::alloc;
use crate::corpus;
use crate::system::{self, Args};

use code_outline::engine::budget::{ParseLimits, WorkCounters};
use code_outline::engine::frontend::{ParsePlan, parse};
use code_outline::engine::registry::find;
use code_outline::engine::session::{DocumentSnapshot, IncrementalSession};
use code_outline::engine::source::Edit;
use std::collections::BTreeMap;
use std::time::Instant;

#[derive(Clone, Debug, Default)]
struct WorkAgg {
    bytes_lexed: u64,
    bytes_reparsed: u64,
    reused_nodes: u64,
    reused_bytes: u64,
    reused_tokens: u64,
    incremental_fallbacks: u64,
    reparsed_tokens: u64,
    tokens: u64,
    steps: u64,
    nodes: u64,
}

impl WorkAgg {
    fn add(&mut self, work: &WorkCounters) {
        self.bytes_lexed = self.bytes_lexed.saturating_add(work.bytes_lexed);
        self.bytes_reparsed = self.bytes_reparsed.saturating_add(work.bytes_reparsed);
        self.reused_nodes = self.reused_nodes.saturating_add(work.reused_nodes);
        self.reused_bytes = self.reused_bytes.saturating_add(work.reused_bytes);
        self.reused_tokens = self.reused_tokens.saturating_add(work.reused_tokens);
        self.incremental_fallbacks = self
            .incremental_fallbacks
            .saturating_add(work.incremental_fallbacks);
        self.reparsed_tokens = self.reparsed_tokens.saturating_add(work.reparsed_tokens);
        self.tokens = self.tokens.saturating_add(work.tokens);
        self.steps = self.steps.saturating_add(work.steps);
        self.nodes = self.nodes.saturating_add(work.nodes);
    }
}

struct TraceState<'a> {
    frontend: &'static dyn code_outline::engine::frontend::Frontend,
    session: IncrementalSession<'static>,
    latencies: Vec<u64>,
    agg: WorkAgg,
    fallbacks: BTreeMap<&'static str, u64>,
    snapshots: Vec<DocumentSnapshot>,
    _marker: std::marker::PhantomData<&'a ()>,
}

impl TraceState<'_> {
    fn apply_drop(&mut self, edit: Edit, retain_snapshot: bool) -> Result<(), String> {
        let start = Instant::now();
        let result = self
            .session
            .apply_edit(edit)
            .map_err(|error| format!("apply_edit failed: {error:?}"))?;
        if retain_snapshot {
            self.snapshots.push(self.session.snapshot());
        }
        let elapsed = start.elapsed().as_nanos() as u64;
        self.latencies.push(elapsed);
        self.agg.add(&result.work);
        if let Some(reason) = self.session.last_fallback_reason() {
            *self.fallbacks.entry(reason).or_default() += 1;
        }
        drop(result);
        Ok(())
    }
}

fn marker_for(language: &str) -> Result<&'static str, String> {
    if matches!(language, "js-subset-procedural" | "js-subset-generated") {
        return Ok("return x + ");
    }
    match corpus::language_id(language)? {
        "javascript" | "javascript-generated" => Ok("total = total - "),
        "python" => Ok("total = total - "),
        other => Err(format!("unsupported language {other}")),
    }
}

fn unit_marker(language: &str) -> Result<&'static str, String> {
    if matches!(language, "js-subset-procedural" | "js-subset-generated") {
        return Ok("function inc");
    }
    match corpus::language_id(language)? {
        "javascript" | "javascript-generated" => Ok("// unit 1\n"),
        "python" => Ok("# unit 1\n"),
        other => Err(format!("unsupported language {other}")),
    }
}

fn digit_edit(source: &str, marker: &str, from_end: bool) -> Result<Edit, String> {
    let position = if from_end {
        source.rfind(marker)
    } else {
        source.find(marker)
    }
    .ok_or_else(|| format!("marker '{marker}' not found"))?;
    let pos = position + marker.len();
    let current = source
        .get(pos..)
        .and_then(|rest| rest.as_bytes().first().copied())
        .unwrap_or(b'1');
    let next = if current == b'1' { "2" } else { "1" };
    Ok(Edit::new(pos as u32, (pos + 1) as u32, next))
}

fn median_fresh_parse_ns(
    frontend: &'static dyn code_outline::engine::frontend::Frontend,
    source: &str,
) -> Result<u64, String> {
    let limits = ParseLimits::default();
    let mut samples = Vec::new();
    for _ in 0..3 {
        let start = Instant::now();
        let result = parse(frontend, source, ParsePlan::FullSyntax, limits)
            .map_err(|error| format!("fresh parse baseline failed: {error:?}"))?;
        samples.push(start.elapsed().as_nanos() as u64);
        drop(result);
    }
    Ok(system::median(&samples))
}

fn default_edits(trace: &str) -> usize {
    match trace {
        "T1" => 1000,
        "T2" => 500,
        "T3" => 500,
        "T4" => 1,
        "T5" => 2000,
        "T6" => 1000,
        "T7" => 1000,
        _ => 100,
    }
}

pub fn run_trace(raw: &[String]) -> Result<(), String> {
    let args = Args::parse(raw)?;
    let trace = args.required("trace")?.to_ascii_uppercase();
    let language_arg = args.required("lang")?;
    let language_id = corpus::language_id(language_arg)?;
    let units = args.usize_or("units", 64)?;
    let edits = match args.get("edits") {
        Some(value) => value
            .parse::<usize>()
            .map_err(|_| format!("invalid --edits '{value}'"))?,
        None => default_edits(&trace),
    };
    let verify = args.bool_or("verify", true)?;
    let frontend = find(language_id).ok_or_else(|| format!("missing frontend {language_id}"))?;
    let limits = ParseLimits::default();
    let base_source = corpus::generate(language_arg, units)?;
    let base_fresh_ns = median_fresh_parse_ns(frontend, &base_source)?;
    let marker = marker_for(language_arg)?;
    println!("probe=incremental-trace");
    println!("trace={trace}");
    println!("language={language_id}");
    println!("units={units}");
    println!("edits_requested={edits}");
    println!("source_bytes={}", base_source.len());
    println!("source_fnv1a64={}", system::fnv1a64(base_source.as_bytes()));
    println!("fresh_parse_median_ns={base_fresh_ns}");
    system::print_process_state("process_before");

    let initial_live_before_open = alloc::snapshot().live_bytes;
    let session =
        IncrementalSession::open(frontend, ParsePlan::FullSyntax, base_source.clone(), limits)
            .map_err(|error| format!("session open failed: {error:?}"))?;
    let initial_open_live = alloc::snapshot().live_bytes;
    let mut state = TraceState {
        frontend,
        session,
        latencies: Vec::new(),
        agg: WorkAgg::default(),
        fallbacks: BTreeMap::new(),
        snapshots: Vec::new(),
        _marker: std::marker::PhantomData,
    };
    let old_snapshot = if trace == "T4" || trace == "T7" {
        let start = Instant::now();
        let snapshot = state.session.snapshot();
        println!("snapshot_creation_ns={}", start.elapsed().as_nanos() as u64);
        Some(snapshot)
    } else {
        None
    };

    alloc::reset_peak();
    let before_edits = alloc::snapshot();
    match trace.as_str() {
        "T1" => {
            for step in 0..edits {
                let edit = digit_edit(state.session.source().as_ref(), marker, false)?;
                state.apply_drop(edit, false)?;
                if step % 1000 == 0 && step + 1 < edits {
                    // Keep the loop bounded and deterministic; no extra state.
                }
            }
        }
        "T2" => {
            for step in 0..edits {
                let from_end = step % 2 == 1;
                let edit = digit_edit(state.session.source().as_ref(), marker, from_end)?;
                state.apply_drop(edit, false)?;
            }
        }
        "T3" => {
            let boundary = unit_marker(language_arg)?;
            let pos = state
                .session
                .source()
                .find(boundary)
                .ok_or_else(|| "unit boundary marker not found".to_owned())?;
            let inserted = if language_id == "javascript" {
                "// inserted\n"
            } else {
                "# inserted\n"
            };
            for step in 0..edits {
                let edit = if step % 2 == 0 {
                    Edit::new(pos as u32, pos as u32, inserted)
                } else {
                    Edit::new(pos as u32, (pos + inserted.len()) as u32, "")
                };
                state.apply_drop(edit, false)?;
            }
        }
        "T4" | "T7" => {
            if trace == "T4" {
                let boundary = unit_marker(language_arg)?;
                let cut = state
                    .session
                    .source()
                    .find(boundary)
                    .ok_or_else(|| "unit boundary marker not found".to_owned())?;
                let len = state.session.source().as_ref().len();
                state.apply_drop(Edit::new(cut as u32, len as u32, ""), false)?;
            } else {
                for _ in 0..edits {
                    let edit = digit_edit(state.session.source().as_ref(), marker, false)?;
                    state.apply_drop(edit, false)?;
                }
            }
        }
        "T5" => {
            let position = state
                .session
                .source()
                .find(marker)
                .ok_or_else(|| format!("marker '{marker}' not found"))?
                + marker.len();
            for step in 0..edits {
                let edit = if step % 2 == 0 {
                    Edit::new(position as u32, position as u32, " ")
                } else {
                    Edit::new(position as u32, (position + 1) as u32, "")
                };
                state.apply_drop(edit, false)?;
            }
        }
        "T6" => {
            let retain_every = (edits / 20).max(1);
            for step in 0..edits {
                let edit = digit_edit(state.session.source().as_ref(), marker, false)?;
                state.apply_drop(edit, (step + 1) % retain_every == 0)?;
            }
        }
        other => return Err(format!("unsupported trace '{other}'")),
    }
    let after_edits = alloc::snapshot();
    let current_tree_retained = state.session.tree().retained_bytes();
    let snapshot_retained_sum: usize = state
        .snapshots
        .iter()
        .chain(old_snapshot.iter())
        .map(|snapshot| snapshot.tree().retained_bytes())
        .sum();
    println!("edits_applied={}", state.latencies.len());
    println!("revision={}", state.session.revision());
    println!("current_tree_retained_bytes={current_tree_retained}");
    println!(
        "held_snapshots={}",
        state.snapshots.len() + usize::from(old_snapshot.is_some())
    );
    println!("held_snapshot_retained_bytes_sum={snapshot_retained_sum}");
    println!(
        "checkpoint_storage_bytes={}",
        state.session.lex_checkpoint_storage_bytes()
    );
    println!("work.bytes_lexed_total={}", state.agg.bytes_lexed);
    println!("work.bytes_reparsed_total={}", state.agg.bytes_reparsed);
    println!("work.reused_nodes_total={}", state.agg.reused_nodes);
    println!("work.reused_bytes_total={}", state.agg.reused_bytes);
    println!("work.reused_tokens_total={}", state.agg.reused_tokens);
    println!("work.reparsed_tokens_total={}", state.agg.reparsed_tokens);
    println!("work.tokens_total={}", state.agg.tokens);
    println!("work.steps_total={}", state.agg.steps);
    println!("work.nodes_total={}", state.agg.nodes);
    println!(
        "work.incremental_fallbacks_total={}",
        state.agg.incremental_fallbacks
    );
    for (reason, count) in &state.fallbacks {
        println!("fallback.{reason}={count}");
    }
    println!(
        "edits.total_allocated_delta_bytes={}",
        after_edits
            .total_allocated_bytes
            .saturating_sub(before_edits.total_allocated_bytes)
    );
    println!("edits.live_after_bytes={}", after_edits.live_bytes);
    println!("edits.peak_live_bytes={}", after_edits.peak_bytes);
    system::print_u64_samples("edit", &state.latencies);

    // Snapshot validity checks are done before release.
    for (index, snapshot) in state.snapshots.iter().enumerate() {
        snapshot
            .tree()
            .validate_lossless(snapshot.source())
            .map_err(|error| format!("held snapshot {index} invalid: {error}"))?;
    }
    if let Some(snapshot) = &old_snapshot {
        snapshot
            .tree()
            .validate_lossless(snapshot.source())
            .map_err(|error| format!("old snapshot invalid: {error}"))?;
    }

    // Release held snapshots and measure convergence toward current session.
    let snapshot_count = state.snapshots.len() + usize::from(old_snapshot.is_some());
    state.snapshots.clear();
    state.snapshots.shrink_to_fit();
    drop(old_snapshot);
    let after_release = alloc::snapshot();
    println!("released_snapshots={snapshot_count}");
    println!("initial_live_before_open_bytes={initial_live_before_open}");
    println!("initial_open_live_bytes={initial_open_live}");
    println!("after_release_live_bytes={}", after_release.live_bytes);
    println!(
        "live_growth_vs_initial_open_bytes={}",
        after_release.live_bytes.saturating_sub(initial_open_live)
    );
    println!("peak_live_bytes={}", after_release.peak_bytes);

    if verify {
        let result = parse(
            state.frontend,
            state.session.source().as_ref(),
            ParsePlan::FullSyntax,
            limits,
        )
        .map_err(|error| format!("fresh verification parse failed: {error:?}"))?;
        state
            .session
            .tree()
            .validate_lossless(state.session.source().as_ref())
            .map_err(|error| format!("final session lossless failed: {error}"))?;
        state
            .session
            .tree()
            .validate_schema(state.frontend.spec())
            .map_err(|error| format!("final session schema failed: {error}"))?;
        let incremental_dump = state.session.tree().structural_dump();
        let fresh_dump = result.tree.structural_dump();
        let equal = incremental_dump == fresh_dump;
        println!("verify.structural_equal={equal}");
        println!("verify.status={}", result.status);
        println!(
            "verify.fresh_fnv1a64={}",
            system::fnv1a64(fresh_dump.as_bytes())
        );
        if !equal {
            return Err("incremental structural dump differs from fresh parse".to_owned());
        }
    }
    system::print_process_state("process_after");
    Ok(())
}
