# M4 Working Tree — Stateful Checkpoint Continuation and Artifact Initialization (2026-12-20)

Status: dated incremental qualification report for the post-M3 M4 working tree.
It continues [M4-LANGUAGE-PACKAGE-AND-GO-20261220.md](M4-LANGUAGE-PACKAGE-AND-GO-20261220.md);
M3 (`cd13f40d7be22c52e44bc34a3bd9be775abaef5`, tag
`m3-stabilized-framework`) remains the last release baseline. No M4 tag, commit,
push, publish, default change, or production promotion was made. Formal F2/F3
stable-host gates remain OPEN.

## 1. Scope and implemented changes

This increment tested three concrete M4 hypotheses against the three generated
languages (`javascript-generated`, `python-generated`, `go-generated`):

1. **Stateful execution continuation.** A resumed generated-entry parse can
   now record new checkpoints after its prefix. Session checkpoints are extended
   from a trusted suffix resume and from verified full-input resumes instead of
   being discarded to the original single checkpoint. Prefix evidence is shared
   across new checkpoints; recovery/fallback remains canonical and fail-closed.
   The public combined resume/record call is supported and its test now checks
   fresh-parse parity. New `tests/m4_stateful_convergence.rs` verifies
   sequential edits and malformed-edit fallback against fresh parses in all
   three languages.
2. **Allocation-free generated artifact initialization.** Generated table
   modules now emit static `GRAMMAR_META` / `GRAMMAR_TERMINALS` metadata instead
   of constructing a heap-allocated `Grammar` at first frontend use. Runtime
   artifact assembly consumes this metadata, `TerminalMap` validates static
   terminal names without the grammar IR, and `terminal_ids` keys borrow static
   strings. Constant-GOTO discovery replaced per-state/per-production
   `BTreeSet` adjacency and memoized vector clones with sorted vectors, a flat
   cached-range arena, and reusable scratch buffers. `generated_tables.rs`
   shrank from 16,071 to 14,789 lines (-1,282 lines).
3. **Projection span-token capacity.** `collect_span_tokens` preallocates its
   opaque-region token vector from the token start range instead of growing
   from zero. Projection output and ownership are unchanged.

No production defaults, canonical LR/GLR semantics, schema versions, or
feature gates were changed. Generated frontends remain opt-in `grammar-dev`.

## 2. Measurements

The host was shared and noisy (load average varied during runs). These are
exploratory matched workload probes, not formal F2/F3 stable-host gates.
Deterministic work/allocation counters are the primary evidence; timing samples
are recorded with uncertainty and no speedup claim is made where noise or
sampling is not matched.

### 2.1 Checkpoint continuation — 6 sequential edits on an 80-statement item

Same probe workload (`tests/m4_stateful_probe.rs`, ignored/manual), FullSyntax
session, baseline log in
`.cache/code-parser-20261215/m4-deep-20261220/baseline/stateful_probe.log` and
continued logs in the same receipt directory.

| Language | Resumed actions (6 edits) | Checkpoints after edit | Alloc bytes (6 edits) | Alloc calls (6 edits) | Retained open → edit7 |
|---|---:|---:|---:|---:|---:|
| JS | 25,200 → 17,880 (-29.0%) | 1 → 8 | 1,586,448 → 2,147,568 (+35.4%) | 8,874 → 6,802 (-23.3%) | 312,530 → 363,160 B |
| Python | 29,574 → 20,988 (-29.0%) | 1 → 8 | 1,848,438 → 2,392,802 (+29.4%) | 8,058 → 6,226 (-22.7%) | 287,048 → 336,928 B |
| Go | 29,538 → 20,917 (-29.2%) | 1 → 8 | 1,415,808 → 1,968,610 (+39.0%) | 7,170 → 5,584 (-22.1%) | 277,757 → 325,622 B |

The deterministic parser-work and allocation-call reductions are real, but the
extra checkpoint snapshots clone flattened sequence children and increase total
allocated bytes and retained state still under the 512 KiB retention cap.
Single-run late-edit timings were mixed/noisy (for example edit7 JS
0.325 → 0.216-0.225 ms, Python 0.220 → 0.186-0.225 ms, Go
0.203 → 0.176-0.201 ms across logs); no latency improvement is claimed. The
change is retained for stateful convergence and parser work reduction, with the
memory trade-off recorded for follow-up representation work.

### 2.2 Generated artifact initialization

Single cold-process baseline observed before the changes is saved at
`.cache/code-parser-20261215/m4-deep-20261220/baseline/artifact_init_before.log`.
Current values are invariant across 7 cold samples per language
(`artifact_init_after.log`); the millisecond column reports median (range) and
is not treated as a matched speedup claim.

| Language | Init latency baseline → current median (range) | Alloc bytes | Alloc calls | Live after | Peak |
|---|---:|---:|---:|---:|---:|
| JS | 1.817 → 2.547 (2.178-3.232) ms | 718,773 → 686,183 (-4.5%) | 3,607 → 1,002 (-72.2%) | 435,657 → 434,143 B | 461,718 → 436,009 B |
| Python | 1.341 → 2.349 (1.672-3.380) ms | 774,701 → 696,786 (-10.1%) | 3,470 → 979 (-71.8%) | 488,293 → 486,667 B | 520,583 → 498,031 B |
| Go | 1.166 → 1.131 (0.768-1.504) ms | 611,144 → 541,524 (-11.4%) | 3,089 → 1,000 (-67.6%) | 369,316 → 367,897 B | 391,675 → 371,117 B |

Allocation call counts, allocated bytes, live bytes, and peak bytes are
deterministic and reduced. Initialization latency is inconclusive on the shared
host because the baseline was one cold sample and the current samples varied
widely; no runtime speedup claim is made. The generated static table file is
smaller and no longer allocates a full `Grammar` IR at first use.

### 2.3 Projected Outline edit allocations

On the same ~3.3-3.9 KB big-item workload, per-edit allocated bytes after
preallocating opaque span token vectors changed:

| Language | Allocated bytes before → after | Alloc calls |
|---|---:|---:|
| JS | 235,252 → 169,780 (-27.8%) | 42 → 42 |
| Python | 287,817 → 222,345 (-22.7%) | 45 → 45 |
| Go | 217,080 → 180,024 (-17.1%) | 45 → 45 |

Allocation-call counts and output/status contracts are unchanged; per-edit
timings (~0.03-0.04 ms) were noisy and no latency claim is made. The remaining
~170-222 KB per edit for a ~4 KB source is unresolved.

## 3. Verification

Run on the final source tree before documentation updates:

| Command/check | Result |
|---|---|
| `tools/check.sh` | PASS, exit 0 — 389 passed, 0 failed, 4 ignored; qualification 7/7; package hygiene OK |
| `cargo test --features grammar-dev -- --test-threads=1` | PASS, exit 0 — 297 passed, 0 failed, 24 ignored across 45 suites |
| `cargo check --no-default-features` | PASS, exit 0 |
| `deslop-please --allow .deslop-allow --lang rust --json` | PASS (`ok: true`, 0 diagnostics) |
| `deslop-please --allow .deslop-allow --lang rust --features grammar-dev --json` | PASS (`ok: true`, 0 diagnostics) |
| `cargo test --features grammar-dev --test core_grammar_qualification checked_in_generated_tables_are_fresh_and_roundtrip -- --test-threads=1` | PASS — regenerated tables match checked-in output |
| `cargo test --features grammar-dev --test architecture_rules -- --test-threads=1` | PASS — 5/5 |

Correctness additions/checks:

- `tests/m4_stateful_convergence.rs` (2 tests): JS/Python/Go sequential
  item edits extend checkpoints, retain at least two checkpoints, and match
  fresh structural trees; Go malformed edit after resumed parses recovers
  losslessly and matches fresh parsing.
- `tests/core_grammar_stage6_checkpoint.rs`: combined resume/record now checks
  two new checkpoints, fresh tree parity, and losslessness instead of expecting
  unsupported rejection.
- Existing checkpoint prefix/tamper, Go frontend/oracle, projection, document
  fast-path, and generated-table freshness suites all passed.

## 4. Limits and remaining M4 directions

- F2/F3 formal stable-host qualification remains OPEN; no single/shared-host
  timing here is a formal gate.
- Checkpoint state snapshots still deep-clone flattened `SequenceChildren`
  vectors in semantic-stack values, causing retained-memory and allocated-byte
  growth. A persistent/chunked sequence representation or bounded snapshot
  strategy requires separate structural ownership and invalidation evidence.
- Structural descriptor reuse between session/projection paths remains an open
  hypothesis; no shared descriptor ownership was introduced in this increment.
- Projection edits still allocate ~170-222 KB per edit for the small probe
  source; stage attribution is needed before further optimization.
- Nested JS-template/Python-f-string adapter duplication remains; Go did not
  add a third nested-context consumer. No plugin ABI, external package loading,
  fourth language, or production-frontend promotion was added.
- Generated artifact initialization still performs ~1,000 allocations (dense
  table copy, fused cells, schema binding field vectors, etc.); the static
  dense-table footprint trade-off remains.

## 5. Reproduction and receipts

Receipt directory: `.cache/code-parser-20261215/m4-deep-20261220/` (ignored local
evidence), including baseline and final probe logs, `artifact_init_before.log`,
`artifact_init_after.log`, `check_after.log`, `full_grammar_dev_final.log`,
`no_default.log`, `deslop_default.log`, and `deslop_grammar.log`.

```sh
cargo run --features grammar-dev --example grammar_codegen
tools/check.sh
cargo check --no-default-features
cargo test --features grammar-dev -- --test-threads=1
cargo test --release --features grammar-dev --test m4_stateful_probe -- --ignored --nocapture --test-threads=1
deslop-please --allow .deslop-allow --lang rust --json
deslop-please --allow .deslop-allow --lang rust --features grammar-dev --json
```
