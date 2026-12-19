# Roadmap and Backlog — post-M3

Status: living backlog after stabilization of M3. The autonomous research
campaign is closed; items below are not active work authorization. Each item
requires explicit approval/scope before implementation, preserves M3 defaults
and contracts unless separately approved, and has an entry/reconsideration
condition recorded in [DECISIONS.md](DECISIONS.md) and
[EXPERIMENTS.md](EXPERIMENTS.md).

## Completed baseline (do not redo without new evidence)

- Immutable lossless `GreenNode`/`CoreTree`, schema IDs/validation, request/plan
  contracts, budget/accounting, source/recovery contracts, query/facts, and
  tested incremental-session reuse.
- Canonical scalar LR/GLR reference and CoreTree semantic execution with
  derived compact/fused acceleration, context-aware table guards, and fallback.
- Whole-document clean/projected fast paths, recovered/prefix reuse and
  canonical suffix fallback; projection cut ownership and nested lexical/parser
  contexts for generated JS templates and Python f-strings.
- Real-world bounded JS/Python generated frontend coverage on top of shared
  structural scanning, contextual terminal capability, projection, sessions,
  and explicit gap fixtures.
- M3 S0–S4 stabilization: unified document orchestration, immutable static
  dense artifact initialization/validation once, narrowed runtime surface with
  archived research facade, and canonical documentation/evidence.

The M3 scope, verification, and deliberate trade-offs are in
[archive/STABILIZATION-20261219.md](archive/STABILIZATION-20261219.md) and
[archive/ARCHITECTURE-REVIEW-AND-STABILIZATION-20261219.md](archive/ARCHITECTURE-REVIEW-AND-STABILIZATION-20261219.md).

## Remaining backlog

Ordering reflects expected leverage and dependencies, not an already-approved
campaign. Entry conditions are required before work starts.

| Area | Gap / issue | Evidence | Entry / reconsideration condition |
|---|---|---|---|
| Language coverage — JS | Generated subset lacks optional chaining/nullish coalescing, destructuring/default parameters, tagged templates, JSX/TypeScript syntax, and full ASI/ECMAScript grammar | `tests/fixtures/real_world/javascript_gap.js`, latest research reports in archive | Separate bounded grammar/binding/projection iteration; update contextual tables and real-world fixtures; regenerate tables; full verification |
| Language coverage — Python | Generated subset lacks `match`/`case`, walrus expressions, triple-quoted/deep nested format parsing, and full Python grammar | `tests/fixtures/real_world/python_gap.py`, latest research reports | Same bounded grammar workflow as JS; keep unsupported constructs explicit/lossless |
| Language generality | Only first- and second-language generated frontends exercise the architecture; structural/binding/layout files are still language-specific; no public plugin ABI or multi-agent package isolation | `src/engine/frontends/javascript/generated/` and `src/engine/frontends/python/generated/`, architecture review AL-1/AL-4, `experiments/independent_frontend/` | Add a third real language subset under one shared schema/scanner/binding contract; validate without copying JS/Python document adapters; require independent oracle coverage |
| Execution architecture | Whole-document/stateless fast paths vs item/session/recovery remain conceptually split; shared ownership is deadlocked by sidecar language glue and multiple execution variants | Architecture review AL-2/AL-3; `engine/document.rs`, `grammar/semantics/`, `session.rs` | Only after an approved architecture milestone; define artifact/version ownership and scanner/mode protocol, migrate JS then Python, preserve CoreTree/schema and canonical reference |
| Resumable recovery / incremental unification | Recovered prefix reuse and session/checkpoint reuse are validated separately; ambiguous/session/candidate paths intentionally stay canonical | Recovery/session suites and receipts | Design shared reusable descriptors only with differential evidence; do not weaken fallback/status accounting |
| Structural descriptor reuse | Item structure/cuts are rescanned by independent session/projection paths where the same source spans are unchanged | Latest research ranking; generated boundary/structure scanners | Share computed descriptors only where invalidation and zero-width boundary ownership are proven; measure work counters before/after |
| Nested-context adapter | JS template and Python f-string wrappers implement similar outer-checkpoint/inner-context machinery separately | `frontends/*/generated/nested.rs` | Factor a language-neutral helper when a third nested-context consumer exists or a concrete correctness/maintenance cost is measured |
| Runtime execution performance | Formal F2/F3 stable-host gates are open; semantic fusion historically at parity or slower than reference; contextual fallback overhead measured on limited host windows | [QUALIFICATION.md](QUALIFICATION.md), [PERFORMANCE-METHODOLOGY.md](PERFORMANCE-METHODOLOGY.md), runtime reports in archive | Dedicated stable host with matched probes and predeclared gates; do not use single/shared-host wins to promote defaults |
| Semantic table footprint | Fused/compact semantic table remains larger than reference in some views; a sparse/compact semantic-only layout may help if semantic fusion is retained | Runtime/table reports in archive | Evidence that semantic fusion is required and its footprint is material; require exact fallback/work-counter parity |
| Generated artifact footprint | Static dense manifest avoids runtime reconstruction but grows `generated_tables.rs` (2,333 → 11,197 lines) and the test binary (~2.8 → 3.5 MB); runtime metadata binding still constructs names once per process | M3 stabilization report | Compact dense encoding or build-time representation with same initialization/freshness/round-trip benefits and measured footprint trade-off |
| Qualification surface cleanup | `grammar::semantics::SemanticTree`/`parse_semantic*` remains a public qualification spike; moving differential tests to CoreTree snapshots was deferred | `src/engine/grammar/semantics/mod.rs`, `CORE-CONTRACTS` C13–C15, architecture review | Migrate dependent tests/examples to CoreTree snapshots first, then narrow/deprecate surface under a versioned change |
| Representation experiments | Arena/cached-schema/validation variants were not demonstrated as representation-independent wins; `SemanticTree` layout work was deferred | `EXPERIMENTS.md`, architecture review | New workload/profile evidence showing current allocations or validation dominate; separate qualification before any public storage change |
| Product-stack convergence | Legacy range-only outline, analysis facts/deep grammar, and CoreTree engine coexist; default/analysis behavior remains compatibility-bound | `src/frontends/`, `src/analysis/`, `src/engine/`, M3 review | Explicit product migration scope with before/after compatibility fixtures; do not merge for line-count aesthetics |
| Evidence durability | Raw receipts/checkpoints live only in ignored local `.cache/` (deliberately not committed); archived reports freeze historical measurements/path strings; historical M0/M1 source availability is partial | [EVIDENCE.md](EVIDENCE.md) | If durable publication is required, define an approved external artifact archive and record checksums; never commit raw receipts blindly |

## Non-goals without a new approved scope

- Structural rewrite of the immutable tree/schema/request/budget core.
- Promoting generated frontends or fused execution to production defaults.
- Weakening architecture size limits, contract tests, qualification gates, or
  benchmark predeclarations to land a change.
- Treating shared-host exploratory timings or ignored probes as definitive
  performance/correctness evidence.
- Rewriting archived measurements or historical receipts to match newer state.
