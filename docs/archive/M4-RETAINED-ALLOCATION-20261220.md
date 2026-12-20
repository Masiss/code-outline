# M4 — Retained Checkpoint Accounting, Projection and Incremental-Lex Allocation Attribution (2026-12-20)

Status: dated working-tree research report. No commit, tag, push, feature-default
change, or production-frontend promotion accompanied this increment. F2/F3
formal stable-host qualification remains OPEN; allocation counters below are
deterministic single-run measurements, not latency gates.

## 1. Scope and method

This increment followed the M4 hypotheses for stateful execution convergence,
structural ownership/retention, and allocation attribution across JavaScript,
Python, and Go generated frontends. It used the existing matched manual probes:

- `tests/m4_projection_probe.rs` for fresh parse, tokenization, incremental
  lexing, item projection, and session edit attribution on an ~2 KB 80-line
  item (`FullSyntax` and `Outline`).
- `tests/m4_stateful_probe.rs` for 160-line single-item session open and
  sequential edits (`edit2`, `edit7`) with checkpoint retention counters.

Raw logs and host snapshots are in
`.cache/code-parser-20261215/m4-final-20261220/` (ignored local evidence).
`host_before_stateful.log` recorded load average `3.92 6.04 5.69` with an
unrelated `zg_engine` process near 44% CPU and multiple browser/agent processes;
latency comparisons are therefore inconclusive. Allocator totals/calls and
work-action counters are deterministic workload outputs. The final probes were
run serially in release mode (`--test-threads=1`); no single sample timing is
used for a speedup claim.

Baselines are the pre-increment copies already recorded under
`.cache/code-parser-20261215/m4-closeout/baseline/projection_attribution.log`
and `.cache/code-parser-20261215/m4-deep-20261220/stateful_probe_after_retained.log`
(continuation with the previous duplicate-node accounting), plus
`stateful_probe.log` for pre-continuation context.

## 2. Findings and changes

### 2.1 Retained checkpoint accounting counted shared tree nodes repeatedly

`GeneratedEntrySessionState::store_checkpoints` called
`EntryCheckpoint::branch_retained_node_bytes()` for every new checkpoint. Each
call allocated a fresh `HashSet<*const GreenNode>` and stack, walked the
reachable immutable tree nodes, and stored an independent `node_bytes` value.
Checkpoints share the same statement subtrees, so (a) the session double-counted
shared nodes in `retained_bytes`, and (b) recording seven checkpoints paid seven
temporary traversal allocations. A temporary skip-node-accounting experiment on
the 160-line JS `edit2` workload showed:

- full continuation allocations: `431,386` bytes / `1,582` calls;
- with node-byte accounting skipped: `319,821` bytes / `1,523` calls;
- with post-prefix checkpoint recording also skipped: `266,089` bytes / `1,480` calls.

Thus the accounting method alone accounted for **111,565 bytes and 59 calls**
(25.9% of continuation-edit allocated bytes); the remaining ~53.7 KB was the
actual snapshot/evidence recording cost.

The fix keeps node ownership persistent and immutable: `Branch` now exposes a
shared-scratch traversal (`accumulate_retained_node_bytes`) that takes a
`HashSet<usize>` of seen node addresses and a stack. `GeneratedEntrySessionState`
owns one reusable `NodeMemoryScratch`, clears it per accounting pass, and counts
each reachable node once across all retained checkpoints. Per-checkpoint
`node_bytes` storage was removed; public `branch_retained_node_bytes()` remains
available for standalone checkpoints. Scratch capacity is discarded by
`reset_incremental_state`.

### 2.2 Projection opaque-span collapse over-reserved token output

`collapse_token_ranges` allocated `Vec::with_capacity(tokens.len())`, then
replaced each cut range with at most one synthetic opaque token, leaving a
large excess capacity on every projected item parse. The function now computes
the exact output length in a first pass (clamping overlapping/empty cuts and
counting synthetic spans), then allocates once. Correctness is unchanged;
allocation calls are unchanged while bytes fall 24.7–37.6% for item projection.

### 2.3 Incremental lexer capacities forced full-vector growth

`incremental_lex_document` initialized token, diagnostic, checkpoint, and state
vectors at exact old lengths. A replacement that added one token/checkpoint or
changed a normalized state's byte length caused whole-vector doubling for the
new document. The incremental lexer now reserves bounded headroom derived from
the edit replacement length (`16 + replacement_len/2` token/checkpoint slots,
`256 + 4*replacement_len` state bytes, plus diagnostic slots), and sizes the
state scratch vector from the old document's maximum state length. This avoids
full-prefix reallocations for small edits. Go and Python where the old exact
capacities did not grow pay a small fixed reserve overhead; JS shows the
intended large reallocation removal. Fresh-document construction was left
unchanged because source-length heuristics would over-allocate comment-heavy
inputs.

### 2.4 Rejected: chunked flattened sequence snapshots

A persistent/chunked `SequenceChildren` experiment was implemented and measured
before the accounting fix, then reverted. On the 160-line `edit2` workload it
reduced allocated bytes from `431,386 → 416,018` (JS), `466,149 → 452,445`
(Python), `395,685 → 380,733` (Go), but increased allocation calls
(`1,582 → 1,597`, `1,445 → 1,460`, `1,297 → 1,312`) and added retained chunk
accounting overhead. The duplicate-node accounting fix removed a much larger
allocation source with less structural complexity. The remaining snapshot clone
cost (~30 KB of cloned sequence child storage on the 160-line JS `edit2`) is
recorded as deferred rather than hidden; sequence representation sharing still
needs an independent ownership/lifetime design if pursued.

## 3. Measurements (pre-increment → final)

### 3.1 Projection/session attribution probe (`tests/m4_projection_probe.rs`)

| Language | `FullSyntax.open` bytes | open calls | open retained bytes | `FullSyntax.edit` bytes | edit calls | edit retained bytes |
|---|---:|---:|---:|---:|---:|---:|
| JS | 275,801 → 226,997 (-17.7%) | 951 → 895 | 159,345 → 52,897 (-66.8%) | 259,120 → 136,714 (-47.2%) | 561 → 526 | 164,425 → 58,249 (-64.6%) |
| Python | 322,443 → 278,167 (-13.7%) | 873 → 818 | 146,452 → 50,460 (-65.5%) | 199,776 → 162,234 (-18.8%) | 518 → 484 | 151,543 → 55,551 (-63.3%) |
| Go | 252,632 → 203,844 (-19.3%) | 809 → 753 | 142,530 → 49,162 (-65.5%) | 168,109 → 126,029 (-25.0%) | 468 → 433 | 147,435 → 54,067 (-63.3%) |

Per-stage attribution:

| Stage | JS bytes | Python bytes | Go bytes |
|---|---:|---:|---:|
| `item_outline` | 28,556 → 17,828 (-37.6%) | 28,652 → 17,972 (-37.3%) | 43,416 → 32,712 (-24.7%) |
| `Outline.edit` | 168,448 → 78,614 (-53.3%) | 114,717 → 105,183 (-8.3%) | 93,996 → 84,524 (-10.1%) |
| `lex_incremental` | 120,703 → 41,609 (-65.5%) | 67,128 → 68,274 (+1.7%) | 31,198 → 32,430 (+3.9%) |

`item_outline` call counts stayed 25/25/27 (JS/Py/Go). `lex_incremental` JS
realloc calls fell `4 → 0`; Python `5 → 2`; Go stayed 0. The Python/Go byte
increase is the fixed headroom reserve where no full-vector growth occurred.

### 3.2 Stateful continuation probe (`tests/m4_stateful_probe.rs`, 160-line item)

Compared with the previous continuation report (same continuation behavior,
old duplicate-node accounting):

| Language | open retained bytes | edit2 bytes | edit2 retained bytes | edit7 bytes | edit7 retained bytes |
|---|---:|---:|---:|---:|---:|
| JS | 312,530 → 98,522 (-68.5%) | 431,386 → 321,006 (-25.6%) | 322,656 → 108,648 (-66.3%) | 295,882 → 233,394 (-21.1%) | 363,160 → 149,152 (-58.9%) |
| Python | 287,048 → 93,208 (-67.5%) | 466,149 → 364,927 (-21.7%) | 297,024 → 103,184 (-65.3%) | 344,789 → 282,195 (-18.2%) | 336,928 → 143,088 (-57.5%) |
| Go | 277,757 → 90,805 (-67.3%) | 395,685 → 292,501 (-26.1%) | 287,330 → 100,378 (-65.1%) | 274,197 → 209,641 (-23.5%) | 325,622 → 138,670 (-57.4%) |

Allocation calls also fell on edit2/edit7: JS `1,582 → 1,517` / `812 → 783`,
Python `1,445 → 1,381` / `746 → 717`, Go `1,297 → 1,233` / `669 → 640`.
Resumed-action/work counts, checkpoint counts, statuses, and structural outputs
are unchanged from the continuation increment (fresh-parity tests pass).
Against the pre-continuation `stateful_probe.log` (`cp_count=1`), continued
checkpoint recording still allocates more bytes on edit2 (recorded snapshot and
evidence cost) while retaining/extending checkpoints and avoiding later suffix
rework; this remains an explicit trade-off, not a hidden cost.

## 4. Regression protection

`tests/m4_stateful_convergence.rs` now also asserts that the initial retained
checkpoint accounting on the 80-line JS/Python/Go fixture stays `<= 128 KiB`
per language, guarding against reintroducing per-checkpoint duplicate node
counting or temporary accounting explosions while preserving fresh-parse parity,
checkpoint extension, and recovery fallback checks.

## 5. Verification

All results below are from the final code and documentation tree; raw logs are in
`.cache/code-parser-20261215/m4-final-20261220/`.

| Command/check | Result |
|---|---|
| `tools/check.sh` | PASS, exit 0 — **389 passed, 0 failed, 4 ignored** across 84 test binaries plus 2 doc-test runs; grammar-dev qualification **7/7**; package hygiene OK (`check_final.log`) |
| `cargo test --features grammar-dev -- --test-threads=1` | PASS, exit 0 — **297 passed, 0 failed, 25 ignored** across 45 suite groups (`full_grammar_dev_final.log`) |
| `cargo check --no-default-features` | PASS, exit 0 (`no_default.log`) |
| `deslop-please --allow .deslop-allow --lang rust --json` | PASS (`ok: true`, 0 diagnostics, `deslop_default.log`) |
| `deslop-please --allow .deslop-allow --lang rust --features grammar-dev --json` | PASS (`ok: true`, 0 diagnostics, `deslop_grammar.log`) |
| Targeted checkpoint/session/convergence tests (`m4_stateful_convergence`, `core_grammar_session_checkpoint`, `core_grammar_stage6_checkpoint`) | PASS — 2 + 3 + 3 tests, fresh-parse parity and retention bounds (`--test-threads=1`) |
| Generated table freshness/round-trip (`core_grammar_qualification`) | PASS, included in the 7/7 qualification run |

Correctness checks also cover the new 128 KiB retained-accounting bound,
checkpoint continuation/recovery fallback across JS/Python/Go, and existing
projection/document/Go oracle suites. The ignored manual probes were run
explicitly for the measurements above but are not part of default pass counts.
F2/F3 formal stable-host gates remain OPEN.

## 6. Limits and open directions

- F2/F3 formal stable-host qualification remains OPEN; no latency speedup or
  stable-host gate is claimed.
- Generated artifact initialization still performs roughly 1,000 heap
  allocations per language; static dense table copies, fused cells, and schema
  binding vectors remain the next representation target. No public table
  ownership/ABI change was attempted here.
- Actual snapshot cloning of flattened `SequenceChildren` remains (~30 KB
  sequence-child bytes in the 160-line JS edit2); chunked representation was
  measured and rejected for this round, not silently kept.
- Retained-byte accounting is an approximate unique-node + branch/evidence
  accounting, not allocator RSS; it remains bounded and conservative for
  shared immutable nodes. `retained_bytes()` walks reachable checkpoint stacks
  using reusable scratch (allocation-free after warmup), so very large retained
  checkpoint sets trade a small traversal cost for accurate accounting.
- Structural descriptor sharing between session/projection paths and generated
  artifact static ownership remain open hypotheses; no fourth language, plugin
  ABI, or production-default promotion was added.

## 7. Reproduction

```sh
cargo test --release --features grammar-dev --test m4_projection_probe -- --ignored --nocapture --test-threads=1
cargo test --release --features grammar-dev --test m4_stateful_probe probe_stateful_execution_convergence -- --ignored --nocapture --test-threads=1
cargo test --features grammar-dev --test m4_stateful_convergence --test core_grammar_session_checkpoint --test core_grammar_stage6_checkpoint -- --test-threads=1
```
