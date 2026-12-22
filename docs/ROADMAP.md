# Roadmap and Backlog — post-M3

Status: living backlog after M3 stabilization with committed/tagged M4
(language-package manifests, shared generated artifact/token plumbing, the third
opt-in Go subset, stateful checkpoint continuation/retention accounting, and
allocation-attribution fixes), the post-M4 core-hardening audit, and the bounded
M5 capability increment on `main` (no new milestone tag/default change). M5's
implementation/scoped qualification is recorded in
`archive/M5-QUALIFICATION-REPORT-20261220.md`; the formal stable-host Gate C
attempt (2026-12-22) passed full-parse/outline/query and advantage checks but
failed per-frontend non-regression for Go incremental latency and generated-JS
peak memory, so Gate C remains OPEN and M5 is implementation-ready, not
performance-qualified (`archive/M5-GATE-C-QUALIFICATION-20261222.md`). Items below require explicit approval/scope, preserve M3
defaults and contracts unless separately approved, and have an entry/reconsideration condition recorded in
[DECISIONS.md](DECISIONS.md) and [EXPERIMENTS.md](EXPERIMENTS.md).

## Completed baseline (do not redo without new evidence)

- Immutable lossless `GreenNode`/`CoreTree`, schema IDs/validation, request/plan
  contracts, budget/accounting, source/recovery contracts, query/facts, and
  tested incremental-session reuse.
- Canonical scalar LR/GLR reference and CoreTree semantic execution with
  derived compact/fused acceleration, context-aware table guards, and fallback.
- Whole-document clean/projected fast paths, recovered/prefix reuse and
  canonical suffix fallback; projection cut ownership and nested lexical/parser
  contexts for generated JS templates and Python f-strings.
- Post-M4 core-hardening audit: manifest/schema/recovery validation at codegen
  and artifact construction, adversarial package validation and checkpoint
  provenance tests, extension-surface classification, and verification-matrix
  assessment (`archive/CORE-HARDENING-20261220.md`); no core lock or governance
  enforcement added.
- Real-world bounded JS/Python generated frontend coverage on top of shared
  structural scanning, contextual terminal capability, projection, sessions,
  and explicit gap fixtures.
- M3 S0–S4 stabilization: unified document orchestration, immutable static
  dense artifact initialization/validation once, narrowed runtime surface with
  archived research facade, and canonical documentation/evidence.
- M4 working-tree language representation: declarative `grammars/*.pkg`
  language packages with inline production annotations, static package
  metadata/binding emission, shared generated token mapping and artifact
  assembly, and a third opt-in Go subset validated through the shared
  document/session/projection path with an independent `go/parser` oracle.
- M4 working-tree continuation: resumed generated parses retain and extend
  checkpoints across JS/Python/Go sequential edits with fresh-parse parity;
  generated artifacts initialize from zero-allocation static grammar metadata;
  constant-GOTO discovery uses compact vector/arena state; opaque projection
  span token vectors are capacity-precomputed. See
  `archive/M4-STATEFUL-AND-ARTIFACT-20261220.md`.
- M4 working-tree allocation attribution: retained checkpoint accounting counts
  shared immutable tree nodes once with reusable scratch; projection collapse
  precomputes exact token capacity; incremental lex preallocates bounded
  edit-derived headroom and state scratch. See
  `archive/M4-RETAINED-ALLOCATION-20261220.md`.
- M4 closeout audit: reconciled original objectives against evidence, added
  leading-trivia heap accounting and allocation-free evidence-key scratch for
  retained accounting, fixed stale ignored-test documentation counts, ran
  independent Go/Python/Tree-sitter oracles and matched M3→M4 probe evidence,
  and recorded final dispositions in `archive/M4-CLOSEOUT-20261220.md`.
  F2/F3 stable-host gates remain OPEN; no commit/tag/default change.
- M5 capability increment: bounded textual S-expression query language
  (`engine::query_text`) with predicates/quantifiers/alternation/limits/ranges;
  generated+default JS optional chaining/nullish/destructuring/default
  parameters (including default optional-call support); generated+default
  Python match/case structural subset and valid-context walrus (invalid
  standalone walrus rejected); generated Go result lists/variadics/type
  assertions/type switch marker; incremental JS destructuring boundary fix;
  frozen 36-snippet conformance suite + 8-file real-world corpus passing 100%.
  M5 left Go function literals/function types, generics, channels/select and
  broader stdlib/full-language gaps explicitly deferred; Gate C remains open
  (formal stable-host batch 2026-12-22 NOT PASS: Go incremental ~2x, generated-JS
  peak memory ~1.43x).

The M3 scope, verification, and deliberate trade-offs are in
[archive/STABILIZATION-20261219.md](archive/STABILIZATION-20261219.md) and
[archive/ARCHITECTURE-REVIEW-AND-STABILIZATION-20261219.md](archive/ARCHITECTURE-REVIEW-AND-STABILIZATION-20261219.md).

## Remaining backlog

Ordering reflects expected leverage and dependencies, not an already-approved
campaign. Entry conditions are required before work starts.

| Area | Gap / issue | Evidence | Entry / reconsideration condition |
|---|---|---|---|
| Language coverage — JS | M5 closed optional chaining/nullish/destructuring/default parameters in generated+default frontends; remaining gaps are tagged templates, JSX/TypeScript syntax, full ASI/ECMAScript, and interpolated templates in the default procedural parser (generated supports nested templates) | `tests/fixtures/real_world/javascript_patterns.js`, `javascript_remaining_gap.js`, `tests/m5_qualification.rs` | Separate bounded grammar/binding/projection iteration; update contextual tables/fixtures; regenerate tables; preserve explicit gaps and full verification |
| Language coverage — Python | M5 closed generated+default match/case structural subset and valid-context walrus; remaining gaps are full pattern grammar (class/as), triple-quoted/deep nested format parsing, and full Python grammar | `tests/fixtures/real_world/python_match.py`, `python_gap.py`, `tests/m5_qualification.rs` | Same bounded grammar workflow as JS; keep unsupported constructs explicit/lossless |
| Language coverage — Go depth | M5 closed result lists/variadics/type assertions/type-switch marker; function literals/function types were rejected due GLR/checkpoint interaction; generics, channels/select, labels/goto remain gaps | `tests/fixtures/real_world/go_expanded.go`, `grammars/go_subset.gr`, `EXPERIMENTS.md` | Design LR(2)/state-split or checkpoint-safe GLR treatment with concrete evidence before adding closures/generics/channels; preserve session checkpoint parity |
| Language generality | Third-language Go subset now exercises the shared package/document/session/projection path, narrowing the earlier two-language gap; language packages remain in-tree manifests with no public plugin ABI or multi-agent isolation, and Go/schema/layout details remain language-specific where the language requires it | `src/engine/frontends/{javascript,python,go}/generated/`, `grammars/*.pkg`, `tests/go_generated_frontend.rs`, `tests/go_oracle_qualification.rs`, architecture review AL-1/AL-4 | Next step requires a concrete external/plugin isolation requirement or a fourth real language with its own independent oracle; preserve shared orchestration and do not promote generated frontends without separate scope |
| Execution architecture | Whole-document/stateless fast paths vs item/session/recovery remain conceptually split; shared ownership is deadlocked by sidecar language glue and multiple execution variants | Architecture review AL-2/AL-3; `engine/document.rs`, `grammar/semantics/`, `session.rs` | Only after an approved architecture milestone; define artifact/version ownership and scanner/mode protocol, migrate JS then Python, preserve CoreTree/schema and canonical reference |
| Resumable recovery / incremental unification | Recovered prefix reuse and session/checkpoint reuse are validated separately; ambiguous/session/candidate paths intentionally stay canonical | Recovery/session suites and receipts | Design shared reusable descriptors only with differential evidence; do not weaken fallback/status accounting |
| Structural descriptor reuse | Item structure/cuts are rescanned by independent session/projection paths where the same source spans are unchanged | Latest research ranking; generated boundary/structure scanners | Share computed descriptors only where invalidation and zero-width boundary ownership are proven; measure work counters before/after |
| Nested-context adapter | JS template and Python f-string wrappers implement similar outer-checkpoint/inner-context machinery separately | `frontends/*/generated/nested.rs` | Factor a language-neutral helper when a third nested-context consumer exists or a concrete correctness/maintenance cost is measured |
| Stateful checkpoint continuation | Resumed parses extend checkpoints (-29% deterministic resumed actions); unique-node retention accounting and projection/lex allocation fixes cut continuation edit allocations/retained bytes sharply (see latest report), while flattened sequence snapshots still clone child vectors (~30 KB on the 160-line JS edit2) and chunked snapshots were measured/rejected | `tests/m4_stateful_convergence.rs`, `archive/M4-STATEFUL-AND-ARTIFACT-20261220.md`, `archive/M4-RETAINED-ALLOCATION-20261220.md`, baseline/final probe logs | Keep bounded retention with fresh-parity and allocation evidence; revisit persistent sequence snapshots only with independent ownership/invalidation design and matched improvement; keep F2/F3 open |
| Runtime execution performance | Formal F2/F3 stable-host gates are open; semantic fusion historically at parity or slower than reference; contextual fallback overhead measured on limited host windows | [QUALIFICATION.md](QUALIFICATION.md), [PERFORMANCE-METHODOLOGY.md](PERFORMANCE-METHODOLOGY.md), runtime reports in archive | Dedicated stable host with matched probes and predeclared gates; do not use single/shared-host wins to promote defaults |
| Semantic table footprint | Fused/compact semantic table remains larger than reference in some views; a sparse/compact semantic-only layout may help if semantic fusion is retained | Runtime/table reports in archive | Evidence that semantic fusion is required and its footprint is material; require exact fallback/work-counter parity |
| Generated artifact footprint | Static dense manifest avoids runtime reconstruction; emitted static grammar metadata removed runtime full-grammar construction and shrank `generated_tables.rs` (16,071 → 14,789 lines in the M4 continuation), but initialization still performs ~1,000 allocations and dense encoding growth remains; allocation attribution found no safe generic preallocation for fresh lex documents without source-biased over-reservation | M3 stabilization report, `archive/M4-STATEFUL-AND-ARTIFACT-20261220.md`, `archive/M4-RETAINED-ALLOCATION-20261220.md` | Compact dense encoding or build-time/static table ownership with same initialization/freshness/round-trip benefits and measured footprint trade-off |
| Qualification surface cleanup | `grammar::semantics::SemanticTree`/`parse_semantic*` remains a public qualification spike; moving differential tests to CoreTree snapshots was deferred | `src/engine/grammar/semantics/mod.rs`, `CORE-CONTRACTS` C13–C15, architecture review | Migrate dependent tests/examples to CoreTree snapshots first, then narrow/deprecate surface under a versioned change |
| Representation experiments | Arena/cached-schema/validation variants were not demonstrated as representation-independent wins; `SemanticTree` layout work was deferred | `EXPERIMENTS.md`, architecture review | New workload/profile evidence showing current allocations or validation dominate; separate qualification before any public storage change |
| Product-stack convergence | Legacy range-only outline, analysis facts/deep grammar, and CoreTree engine coexist; default/analysis behavior remains compatibility-bound | `src/frontends/`, `src/analysis/`, `src/engine/`, M3 review | Explicit product migration scope with before/after compatibility fixtures; do not merge for line-count aesthetics |
| Evidence durability | Raw receipts/checkpoints live only in ignored local `.cache/` (deliberately not committed); archived reports freeze historical measurements/path strings; historical M0/M1 source availability is partial | [EVIDENCE.md](EVIDENCE.md) | If durable publication is required, define an approved external artifact archive and record checksums; never commit raw receipts blindly |

## M4 closeout research disposition

Each remaining direction is explicitly assessed in
[archive/M4-CLOSEOUT-20261220.md](archive/M4-CLOSEOUT-20261220.md); deferred
items are not M4 correctness blockers. Reopen only with the stated evidence:
flattened sequence snapshot sharing needs an ownership/invalidation design and
matched retained/allocated improvement (chunking rejected in E-14); generated
artifact static table ownership/initialization reduction needs an ABI-safe
design with matched init/footprint evidence; structural descriptor reuse needs
a measured repeated-computation hotspot; nested JS/Python adapter unification
needs a third consumer or demonstrated correctness/maintenance risk; fresh-lex
preallocation needs a source-aware bound proven safe on comment/trivia-heavy
inputs; production promotion/F2/F3 needs the dedicated stable-host predeclared
qualification.

## Non-goals without a new approved scope

- Structural rewrite of the immutable tree/schema/request/budget core.
- Promoting generated frontends or fused execution to production defaults.
- Weakening architecture size limits, contract tests, qualification gates, or
  benchmark predeclarations to land a change.
- Treating shared-host exploratory timings or ignored probes as definitive
  performance/correctness evidence.
- Rewriting archived measurements or historical receipts to match newer state.
