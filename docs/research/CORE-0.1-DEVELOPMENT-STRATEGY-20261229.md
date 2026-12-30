# Core 0.1 development strategy (2026-12-29)

**Type:** living, evidence-updated strategy record (non-normative). Product
contracts remain owned by [PRODUCT.md](../../PRODUCT.md),
[DESIGN.md](../../DESIGN.md) and [ARCHITECTURE.md](../../ARCHITECTURE.md);
execution rules live in [AGENTS.md](../../AGENTS.md).

## 1. Actual maturity snapshot

- L1/L2 and the lossless immutable tree are broadly usable: exposed validation
  split (`reserve-qual`) is 120/120 valid, 60/60 malformed-detected, 600/600
  incremental per language, with all mandatory targets still unchanged.
- Structural body depth is uneven below the block layer. Exposed audit of
  nonempty brace-language blocks: C 1859 blocks/0 unstructured, Java 1274/0,
  C# 981/0, C++ 1990/6, Rust 1960/6. Most remaining gaps are not block parsing
  but unsupported inner expressions/statements: raw expression/local-declaration
  ratio in exposed corpus is C 2485/3205, C++ 3055/3430, Java 397/1055, C#
  760/1170, Rust 889/1968 (some raw declarations are naturally initializer-free;
  the ratio is a prioritization signal, not a pass/fail metric).
- Common structural expression blockers observed in real code: multi-token
  punctuation recognition in postfix chains (`::`, `->`, `?.`, `++`, `--`),
  casts/type arguments/template arguments, lambdas/closures, initializer and
  struct literals, and expression-bodied members (notably C#).
- L2 declaration facts are strong on exposed valid inputs but recovery
  declaration precision/recall still has language gaps (especially JavaScript
  recall, C/C++/Python precision). Gate B formal reserve remains unconsumed.
- Gate C/D/E/F/G implementation/qualification is still largely absent or
  pending; Gate F loader and L3/L4 vertical consolidation are not mature.
- Verification is expensive: full canonical gate is multi-feature and includes
  release grammar qualification; keep inner-loop targeted and reserve formal
  runs for immature-risk points.

## 2. Strategy (leverage-first, evidence-adjusted)

1. **Structural depth with language-owned roles (current top priority).**
   Extend the shared expression/statement shape engine where one improvement
   unlocks many real files (`op()`-based postfix operators, casts, type/template
   arguments, lambdas, initializer/struct literals, expression-bodied members).
   Keep behavior lossless and source-role-owned per frontend; prefer schema
   kinds/roles that serve queries/facts over raw token passthrough. Track raw
   statement ratio and unstructured block count before/after on exposed corpora.
2. **Consolidate L1-L4 paths instead of duplicating language knowledge.**
   Structural roles should feed queries/facts/relationships where vertical
   capability needs them; move remaining per-language declaration/member/body
   scans into shared mechanisms only when semantics are truly common. Remove
   obsolete duplicated paths once parity evidence exists.
3. **Evaluate shared structural post-pass architecture on measured cost.**
   Keep it while it wins on correctness/coverage/runtime/maintenance. Split or
   replace any all-or-nothing or language-branching hotspot when profiling or
   repeated gaps show systemic cost; do not add fixture-specific heuristics.
4. **Vertical capability and qualification readiness in parallel.**
   Implement missing L3/L4/relationship and package-loader capabilities needed
   for Core 0.1, then build gate harnesses that measure those capabilities.
   Qualification validates the result; it does not dictate implementation order.
   Freeze/run final reserve only when implementation and tooling are stable.
5. **Keep verification proportional.** Targeted tests/probes and focused clippy
   for each change; canonical gate at meaningful checkpoints; formal reserve
   runs once per frozen scope; preserve raw receipts in `.cache/`.

## 3. Non-goals / guardrails

- Do not weaken product contracts, mandatory targets, budgets/accounting,
  lossless/fresh equivalence, or reserve independence.
- Do not accumulate language-specific heuristics for corpus mismatches; fix
  shared causes and add generalized regressions.
- Do not claim PASS from exposed validation splits or regenerate/freeze formal
  reserve evidence after viewing results without a disjoint confirmation split.
- Do not merge to main, push, or publish release without owner authorization.

## 4. Review triggers

Re-evaluate this strategy when: a structural slice no longer moves exposed
raw/block metrics materially; a shared abstraction needs more language-specific
branches than it removes; profiling shows structural/pass cost dominating parse
time/memory; or a vertical capability requires changing representation/contract
boundaries.

## 5. Slice log

### 2026-12-29 — Slice 1: multi-token postfix operator recognition

Evidence from exposed reserve-qual audit showed split punctuation tokens in
postfix chains (`::`, `->`, `?.`, `++`, `--`) caused whole expressions to fall
back to raw-local-declaration shape even when the block itself was structured.
Recognizing postfix operators through the shared operator reader (rather than
raw first-token text equality) removed a large shared expression-depth blocker:
exposed structured statement/raw counts changed C 3205/2485→1998/1509, C++
3430/3055→2098/1673 and Java 1055/397→974/314 (audit counts include legitimate
initializer-free declarations and blocks; used as directional evidence, not a
qualification metric). Added generalized regression
`structural_body_pass_structures_multi_token_postfix_operators` across C/C++/
Java/C#/Rust.

Next leverage candidates in this strategy: cast/type-argument expressions,
lambda/closure expressions, initializer/struct literals, expression-bodied
members, then consolidation of structural roles into queries/facts/vertical
capabilities. Re-evaluate after the next slice against the same exposed audit
and canonical tests.

Slice 1 canonical verification: `tools/check.sh` (with `CARGO_BUILD_JOBS=1`)
exits 0; receipt `.cache/wave8/tools-check-struct-postfix.log` sha256
`1e4c50abbb30ba59c5dca3eb32a8f2807b2201083cd5b324689631133aa45fdd`.

### 2026-12-29 — Slice 2: casts and generic/template argument groups

Added shared language-owned prefix-cast parsing for C/C++/Java/C# (new
`cast_expression` role, optional per-language node kind) and type/template
argument groups for C++/Java/C#/Rust (shared `generic_arguments` role;
Rust reuses its existing `generic_arguments` kind; path/qualified and
post-member forms included). Exposed statement-audit raw counts after the postfix
slice improved again: C 1509→1343 (total 1998→1863), C++ 1673→1357
(2098→1801), Java 314→283 (974→948), C# 748→528 (1160→1065), Rust 889→839
(1968→1946). Regressions `structural_body_pass_structures_prefix_casts` and
`structural_body_pass_structures_generic_calls` cover lossless/schema/query
across languages. Next leverage candidates: lambda/closure expressions,
initializer/struct literals, expression-bodied members, then vertical
consolidation/qualification.

Slice 2 canonical verification: `tools/check.sh` (with `CARGO_BUILD_JOBS=1`)
exits 0; receipt `.cache/wave8/tools-check-struct-cast-generic.log` sha256
`3b34bc559ca94d47798e85459461c1c5e640c7905dbf290fabdf941e81291860`.

### 2026-12-29 — Slice 3: lambda/closure expressions

Added shared lambda/closure parsing with language-owned syntax families:
Java/C# arrow lambdas (`->`/`=>`, identifier and parenthesized parameters),
C++ capture lambdas (`[...] (params) ... { body }`) and Rust closures
(`|...|`/`||`/`move |...|`), producing `lambda_expression`/`closure_expression`
nodes through optional schema roles. Regression
`structural_body_pass_structures_lambdas_and_closures` covers C++/Java/C#/Rust
with lossless/schema/query checks and incremental edit parity against fresh
parsing. Next leverage candidates: initializer/struct literals and
expression-bodied members, then vertical role consolidation.

## Review-driven re-prioritization (2026-12-29, independent architecture review)

Evidence reviewed against source/records; the independent review's central
findings are accepted with nuance:
- **Accepted source-confirmed risks:** L1-L4 lacks a demonstrated single
  vertical data flow; declaration extraction is duplicated between Core
  frontend lowering and legacy `parse_outline` paths; Core diagnostic summary
  facts are consumed by `take_declaration_facts`, so repeated lowering/edits
  fall back to legacy parsing; helper update paths still invoke legacy parsing
  alongside Core parsing; raw-statement-ratio is only a proxy and cannot order
  the roadmap.
- **Not accepted by default:** do not treat all existing acceleration or
  structural work as unjustified without measurement; do not discard canonical
  LR/GLR/reuse correctness or legacy compatibility. Existing landed slices
  remain evidence-backed where they produce real query/consumer capability.
- **Revised order (paused broad structural coverage):**
  1. Implement and verify a vertical L1-L4 slice on representative Core
     languages (start JS/TS/Python + one generated-language path): source ->
     session/summary -> non-destructive declaration facts -> outline artifact
     -> workspace/relationship consumer, with revision/invalidation correctness
     and duplicate-compute evidence. First concrete target: preserve summary
     declaration facts across repeated lowering/edits and make active helper
     updates consume Core-derived artifacts instead of re-parsing legacy.
  2. Controlled simplification comparison on representative exposed workload:
     canonical parse vs summary/projection/fast path vs recompute vs legacy
     declaration path; record correctness and cost. Retain/remove/defer
     machinery by total system benefit, not historical investment.
  3. Only then resume structural depth where each slice names the concrete
     consumer/query/fact unlocked and a rejection condition; keep lossless,
     fresh/incremental equivalence, and resource discipline.
  4. Close vertical L3/L4/language expansion and qualification after
     implementation/data-flow stability; keep reserve-formal unconsumed until
     preflight is clean. Product contracts, mandatory targets, and the
     Tree-sitter competitiveness goal are unchanged.

Slice 3 (lambdas/closures) canonical verification: `tools/check.sh` exits 0
(receipt `.cache/wave8/tools-check-struct-lambda.log` sha256
`77aae448aba4865fe42b12feb02774e58a1f05e8195b15a5083878a6521b033b`). Broad
structural expansion is now paused per the review-driven re-prioritization.

### 2026-12-29 — Vertical slice 1: non-destructive facts -> Core artifact -> helper update

Implemented the first vertical review-driven slice instead of broad structural
expansion:
- `DiagnosticSession::declaration_facts_snapshot` exposes collected facts
  without consuming summary state; `ApplicationRuntime::lower_outline_artifact`
  now snapshots so repeated lowering and incremental edits keep updating facts.
- Pi-helper active-document updates (`integrations/pi-helper/src/service.rs`)
  now apply the Core edit first, reuse the runtime's cached/lowered outline
  artifact (or runtime outline artifact for outline backends), and only fall
  back to legacy `parse_outline` when no lowered artifact exists. Structural
  delta and relationship update derive from that single artifact; the old
  per-update legacy parse + parallel parse path is removed for the Core-lowered
  path.
- Correctness/invalidation evidence: new regression
  `summary_lowering_preserves_declaration_facts_across_lower_and_edit`
  (lower -> edit -> lower updated artifact) passes; existing summary-retention
  regression passes; Pi-helper protocol suite 47/47 passes.
- Development cost probe on exposed reserve-qual JS/TS/Python files
  (66 files, one declaration-name edit each; `.cache/wave8/vertical-probe.json`
  sha256 `99db0b988e59e1d6cb90197e93a22eff506f3b5eb8fdb1b8ef96b25861ea748f`): old legacy-parse edit path `79,695 µs` vs new
  runtime-artifact edit path `41,767 µs` (~1.9x), new fallbacks `0`; declaration
  parity ignoring scope indices is JS 0/74, Python 0/612, TypeScript 2/86
  mismatches (TS class field arrow `x` and cast-arrow `gc` are Value under Core
  semantics vs Function in legacy). These are development measurements, not
  formal Gate E evidence; the TS classification difference is recorded for
  consumer review/fallback policy.

### Open vertical-slice gaps to close next (evidence from slice 1)

1. Facts snapshot lower clones `Vec<DeclarationFact>` per cache miss and then
   allocates `Vec<Declaration>`; replace with borrowed fact lowering and measure
   retained memory/churn (summary facts now persist for session lifetime).
2. Artifact `outline::ParseResult` carries no revision/status/coverage field;
   relation `parse_uncertain` derives only from legacy diagnostics, so Core
   recovered/partial/opaque uncertainty can under-report through artifact
   consumers. Carry explicit coverage/uncertainty metadata (or a bound artifact
   wrapper) and preserve runtime revision/source checks.
3. Helper `core_lowering_allowed` currently limits Core summary lowering to
   Python/JS/TS; runtime artifact lowering now also covers retained Core trees
   and mixed script delegation (C#/Vue regressions pass) and helper runtime
   artifact attempts extend to generated/mixed before legacy fallback. Helper
   grammar-dev protocol expectation was updated to expect `incremental_core` /
   `complete` for Core-backed C++ instead of the default-feature `outline_only`
   profile; both helper profiles now pass 47/47. Remaining: generated/mixed
   parity profiling; Core TS cast-arrow policy recorded and generic-arrow
   class-field lowering gap fixed with regression.
4. Add recovered/partial + cached-artifact regressions: stale legacy fallback
   cached into runtime must not mask Core uncertainty or revision changes;
   partial/recovered edits must preserve explicit unknown/uncertain coverage.
5. Re-run canonical and helper suites after each fix; reserve-formal remains
   unconsumed until vertical preflight is clean.

Vertical slice 1 canonical verification: `tools/check.sh` exits 0 (receipt
`.cache/wave8/tools-check-vertical-facts.log` sha256
`bf1bb9cd1449e758ae47a88a4c1ab329f3e61651d532624cf512014ca596455b`).

### 2026-12-29 — Vertical slice 1b: borrow facts, coverage metadata, generated/mixed path

Closed the first evidenced gaps from slice 1:
- Added `DiagnosticSession::declaration_facts_ref` and changed
  `outline_from_facts` to accept `&[DeclarationFact]`; runtime artifact lowering
  no longer clones all facts before materializing the outline. `ParseResult`
  now carries `coverage_uncertain`; relationship extraction folds it into
  `coverage.parse_uncertain`, and helper legacy fallbacks mark it when runtime
  status/diagnostics are not Complete.
- `ApplicationRuntime::lower_outline_artifact` now also lowers from retained
  clean Core full trees (`Backend::Core`) and from a repaired full diagnostic
  session after recovery; helper open/update paths attempt runtime artifacts for
  all languages (generated C#/C++/etc and mixed Vue/Svelte included) before
  legacy fallback.
- Added regressions: `relationship_coverage_preserves_explicit_artifact_uncertainty`,
  `runtime_lowers_generated_and_mixed_artifacts_across_edits` (C# and Vue),
  `recovered_core_document_does_not_publish_cached_lowered_artifact`; all pass;
  default Pi-helper protocol suite remains 47/47. Remaining known limits:
  `DiagnosticSession` summary facts still persist for session lifetime (memory
  not yet profiled), helper grammar-dev protocol test retains its old
  outline-only expectation for C++ (separate feature-profile issue), and
  Core-vs-legacy TS field/cast classification parity remains documented; the
  generic-arrow class-field gap was subsequently fixed (2026-12-30).

Vertical slice 1b canonical verification: `tools/check.sh` exits 0 (receipt
`.cache/wave8/tools-check-vertical-borrow-coverage.log` sha256
`3cd58520c39363dc74311998e51ddbd1dfd7d22f71bc540c862a5377ab444b64`).

### 2026-12-29 — Retained-memory accounting for summary facts

Split `DiagnosticSession::memory_stats` into `session/diagnostic/memory.rs`
(keeping `diagnostic.rs` under the 600-line band) and added explicit
`declaration_facts` count + `declaration_fact_bytes` logical retained estimate;
runtime `RuntimeStats` now exposes `estimated_facts_bytes` and includes it in
`estimated_retained_bytes`, clearing to zero on close. Regressions
`summary_memory_stats_account_for_declaration_facts_across_edits` and
`diagnostics_runtime_stats_account_for_fact_bytes_and_close_clears_them` pass.

Development probe on exposed reserve-qual JS/TS/Python (`.cache/wave8/memory-probe.json`
sha256 `7d51797bd8c1ca0f1b3ba3aac3955db92b8f735eaa9eacd5b4eab5db5b543025`):
JS avg facts `3.52` / `328 B` (max `1792 B`, avg total `24,113 B`); Python avg
`24.63` / `1,579 B` (max `12,544 B`, avg total `45,083 B`); TS avg `4.78` /
`410 B` (max `1792 B`, avg total `12,277 B`); after valid rename edits retained
fact bytes stay in the same order (JS `335 B`, Python `1,933 B`, TS `433 B`).
This is logical retained accounting on exposed files, not formal measured RSS.

Retained-memory slice canonical verification: `tools/check.sh` exits 0 (receipt
`.cache/wave8/tools-check-vertical-memory.log` sha256
`f7eaf7f0d04690d1fbbf684e2f5a9d9fe8892c437076f152d51ddcc6faae423a`).

### 2026-12-30 — Workspace/index coverage uncertainty propagation

Extended `ParseResult::is_coverage_uncertain()` to a shared predicate used by
relationship extraction; `WorkspaceIndex`/`SourceBackedWorkspaceIndex` now carry
per-file uncertainty into `SymbolCandidate.coverage_uncertain` and
`LookupCoverage.uncertain_files`, updating counters across upsert, incremental
replace, rejection, rename and removal. New regressions
`workspace_propagates_artifact_coverage_uncertainty` and
`source_backed_workspace_propagates_coverage_uncertainty` verify clean->uncertain
->clean transitions and removal. This closes the vertical artifact/enumeration
coverage propagation gap; formal reserve and remaining qualification harnesses
still remain.

### 2026-12-30 — Gate B TypeScript decorated/ambient declaration recovery

Closed a concrete Gate B/vertical declaration gap: Core parser and TypeScript
declaration lowering previously dropped decorated top-level declarations and
all class members behind member decorators, and failed to name/lower ambient
`declare module`/`module "x"` blocks with nested declarations. Added parser
support for string module names and TypeScript import/export/declare statements
inside ambient/namespace blocks, plus lowering for decorated wrappers, member
decorator skipping, direct string module names, and unnamed `declare global`
blocks. Regression `typescript_decorated_and_ambient_modules_lower_declarations`
covers clean and recovered trees. Exposed reserve-qual malformed declaration
recall now TS 553/608 (was 455/608), Svelte 221/241 (was 220/241), all languages
detect 60/60; valid remains 120/120 and incremental 600/600 per language.
Remaining TS misses are 52 property signatures and 2 method signatures inside
inline object types/type-literal members plus 1 object-literal method, outside
the bounded declaration-lowering subset (legacy parity baseline also omits
these). Overall Gate B declaration/precision gaps in C/C++/JS/Python/Svelte and
all formal Gates C/D/E/F/G remain open; reserve-formal remains unconsumed.

### 2026-12-30 — Checkpoint handoff (pause point)

Current branch `research/system-wide-core` contains workspace/index coverage
dependency propagation and TypeScript decorated/ambient declaration recovery;
canonical `tools/check.sh` exited 0, receipt
`.cache/wave8/tools-check-workspace-ts-recovery.log` sha256
`052bc768a51ff3e91a66dd52618444e66e5cd0641ea5cb3ef3962500c3b22910`.
Next session resume directly from this checkpoint: keep `reserve-formal`
unconsumed; remaining development gaps are TS inline object/type-literal member
declarations (exposed reserve-qual TS recall 553/608), other Gate B
declaration/precision gaps (C/C++/JS/Python/Svelte), and formal Gate C/D/E/F/G
harnesses/implementation (Gate F bounded out-of-tree package loader still
unimplemented). Do not treat exposed reserve-qual results or this checkpoint
check as formal PASS.

### 2026-12-30 — Review-driven L1–L4 consistency consolidation

Closed the reproduced vertical findings from the independent review at
`45ae057` without changing product contracts or consuming the formal reserve:
- Mixed regions now share byte-safe component descriptors and dialect routing
  (`engine::regions`, `engine::regions::component`) across Core mixed parsing,
  declaration lowering and relationship tokenization. Fixed the Vue UTF-8
  slicing panic, stopped tokenizing unsupported script dialects, and propagated
  unsupported region uncertainty through runtime artifacts, relationship
  snapshots and helper fallbacks while keeping host document completeness
  separate from embedded-script coverage.
- Runtime artifact lowering is centralized: `declarations()` and
  `lower_outline_artifact()` share one materializer, both Core full and
  diagnostic-fact sessions are covered, and artifact producer choice is tracked
  per document so edits cannot switch between legacy and Core facts
  inconsistently. Added `application::source_outline_artifact` as the same
  Core-backed producer entry for non-active consumers; helper updates no longer
  pre-parse legacy outlines before applying runtime edits, use runtime artifacts
  for structural/workspace/relationship updates, pass runtime tokens, and the
  large-JS parallel legacy relationship path was removed.
- Relationship compact updates now compare imports/exports as well as
  declarations, so module-specifier-only edits report both `ImportChanged`
  changes. Coverage predicates use `ParseResult::is_coverage_uncertain` across
  structural deltas, relationship workspace/index caches and incremental active
  patches; lazy workspace updates and single renames refresh coverage metadata
  and retain compact per-declaration metadata so lookup/context are independent
  of cache residency while still checking source freshness. JavaScript `var`
  bindings are function-scoped while `let`/`const` remain block-scoped.
- Added `tests/review_vertical_consistency.rs` (8 tests covering mixed
  Unicode/unsupported scripts, API-order artifact parity, compact import delta,
  coverage propagation, cold/seeded lazy lookup, incremental/rename coverage,
  and JS `var` scope) plus helper protocol regression
  `active_python_assignment_edit_keeps_core_declarations_in_context`.
- Verification: `tools/check.sh` exits 0 (receipt
  `.cache/review-vertical-check.log` sha256
  `9a60a1e2b0e3be175b1f3d8a7624186548917061b23494d48766743ce542c962`);
  Pi-helper protocol 48/48 in both default and `grammar-dev` profiles (receipts
  `.cache/review-vertical-helper-default.log` sha256
  `fc530631e99069e07cbbafe8ac2d1b3a73825e2129129219fde22531982b6563` and
  `.cache/review-vertical-helper-grammar.log` sha256
  `ebf01b06679241292589d2e93120d50b034277f75a5dfbb71a439e959c00faa9`).
- Remaining open work is unchanged: formal reserve/qualification gates C/D/E/F/G
  and the broader Core 0.1 gate matrix still need valid contract evidence;
  exposed development results are not formal PASS.

### 2026-12-30 — Vertical L1–L4 parity/performance probe and runtime producer closure

Added `examples/vertical_consistency_probe.rs` (required features
`application,grammar-dev`) covering all 11 frontends across procedural,
generated and mixed groups at 5 iterations each. The probe measures tokenize,
fresh parse, runtime full, diagnostics collecting/plain, mixed parse,
relationship snapshot, edit/lowering and cold/warm lazy-workspace paths; it
checks L2 declaration and relationship parity across full, diagnostics summary,
API-order, edit-history and cache-residency paths, and records work counters and
p50/p95 timings. It also exposes materialization misses/cache hits and reports
Core-vs-legacy inventory differences explicitly instead of asserting parity for
the documented TS/Rust/legacy policy differences.

First probe run exposed 65 mismatches: all non-collecting clean Core diagnostic
runtimes still produced legacy outline artifacts (and marked them uncertain),
so `declarations()`, `lower_outline_artifact()` and relationship consumers
varied by API order/open mode and by frontend (Python/C++/C#/Rust counts
differed). Closed the shared cause in runtime artifact materialization:
- Clean Core diagnostic sessions without captured facts now materialize the
  same Core fact artifact through a shared `core_fact_artifact` producer when
  `declarations()` or `lower_outline_artifact()` is requested, caching the
  revision artifact in both orders. Recovered/unsupported-lowering sessions
  still keep their explicit `None`/uncertainty behavior.
- Added cross-frontend regression
  `diagnostics_plain_runtime_matches_full_core_producer_and_api_order_across_frontends`
  covering all 11 fixtures and both API orders; the probe now reports
  `parity_ok=true`, `mismatches=0`, 11 languages × 5 iterations.
- Helper integration keeps its explicit `core_lowering_allowed`/mixed policy
  for legacy-fallback languages (verified 48/48 in both profiles) so existing
  helper range/focus contracts are preserved; the runtime itself now has one
  Core artifact producer for clean L2 requests.

Probe output receipt `.cache/review-vertical-probe.json` sha256
`3d2f81497acd929a057d7ade5c1fc7019dd30426265f94c518cf15c276bdc97f` (55
samples/operation across 11 languages; mixed parse 10 samples): illustrative
p95 µs on this host — tokenize 54, fresh parse 2283, runtime full open+lower
267, diagnostics collect open+declarations 310, diagnostics plain
open+declarations 474, edit+lowering 196, relationship snapshot 205, lazy lookup
cold 6 / warm 2, mixed parse 268. Logical counts: every language reports 1
direct tokenize call, 1 fresh parse call, 6 runtime opens, 8 declarations
calls, 4 materialization misses and 4 cache hits for the measured paths (4
materialization misses include the two explicit non-collecting/ordering
paths). These are development measurements, not formal qualification evidence.

Stage-2 verification: `tools/check.sh` exits 0 (receipt
`.cache/review-vertical-check-stage2.log` sha256
`2e1946accadbe866963d7c41d0c393e261ca214eb74897c1e5968ad3c3eafa14`);
Pi-helper protocol 48/48 default/`grammar-dev` (receipts
`.cache/review-vertical-helper-default-stage2.log` sha256
`81ce0abe7908f43f1aba8692c3788f0b68ebba4ddca35b60c50b9889b4d8dbdd`,
`.cache/review-vertical-helper-grammar-stage2.log` sha256
`40647bb12fa4b141123034088e81f59f6c81243ef001edd660f10c66ca8adca7`).
Formal reserve and qualification gates remain unconsumed/open.

### 2026-12-30 — Recovered/multi-file workflow probe and Gate F preflight

Extended the vertical evidence with `examples/vertical_workflow_probe.rs`
(required features `application,grammar-dev`), covering:
- **Recovered/malformed inputs across all 11 frontends:** every recovered case
  reports identical status/diagnostics/opaque/declaration/coverage outcomes
  across full runtime, collecting diagnostics, and non-collecting diagnostics
  paths in both API orders (`lower_outline_artifact` before/after
  `declarations()`). All 11 cases report `lower_before_present=false`,
  `lower_after_present=false` after fixing runtime lowering to never expose an
  uncertain fallback cached by `declarations()` as a lowered artifact; the
  fallback remains available via `cached_outline_artifact` with uncertainty and
  declarations still match.
- **Multi-file L3/L4 workflows:** JavaScript, generated Rust and mixed
  Svelte→JavaScript producer/consumer import + rename workflows compare
  `RelationshipWorkspace` edits, fresh-at-after workspace snapshots,
  `RelationshipIndex` active deltas/cross-file candidates, and lazy
  workspace lookup. All 3 workflows report matching fresh delta (1 change),
  2 cross-file affected entries and 1 lazy edited-producer candidate;
  retained bytes: workspace ~3.0 KiB vs compact index ~0.57 KiB; illustrative
  update times 53–77 µs workspace / 47–56 µs index.
- **Memory/RSS and Gate F preflight:** process snapshot rises from ~2.9 MiB
  RSS/HWM before the probe to ~16.2 MiB HWM after all recovered/workflow
  delegation work (development observation only, not a product gate). Registry
  preflight has 13 ids, 0 invalid specs, duplicate registration rejected; the
  out-of-tree package loader remains explicitly `not_implemented` (Gate F OPEN).
  Core-vs-legacy declaration signatures remain equal for the sampled JS/Svelte
  and differ for sampled Rust as already documented.

Probe receipts: `.cache/review-vertical-probe.json` sha256
`d90307d063858072873050a40147596a50e81d0ad89620a4bbc088aa53129eac`
(11 frontends, 0 mismatches) and
`.cache/review-vertical-workflow-probe.json` sha256
`07d0c0d276bd0f8314976ce54456750eab3c78c14608517675e7900eca1d56da`
(11 recovered cases + 3 workflows, 0 mismatches). Stage-3 canonical
verification: `tools/check.sh` exits 0 (receipt
`.cache/review-vertical-check-stage3.log` sha256
`cdf6fbc056842111079069845e06efd9cd4c8582bcd985390abecd7dd6bd69d1`);
Pi-helper protocol 48/48 both profiles (receipts
`.cache/review-vertical-helper-default-stage3.log` sha256
`20aa62376d54bef2129c30c25219a0ef14c25791827fe4674fac51075b88d691`,
`.cache/review-vertical-helper-grammar-stage3.log` sha256
`3654c8fd3f8705159ffa082c43c5df7048387ee1dd264ec7de3895c610e96223`).
Added regression
`recovered_declarations_fallback_never_publishes_lowered_artifact_by_order`.
Remaining open: formal reserve/qualification gates, Gate F out-of-tree package
loader, helper legacy policy for non-core-lowering languages, and broader
resource-scale measurements.

### 2026-12-30 — Exposed Gate B/C/D preflight harnesses and evidence

Built and ran exposed-split preflight tooling without touching `reserve-formal`:
- Added `tools/qualification/gate_c_evaluate.py` and
  `examples/gate_preflight_probe.rs` (required features
  `application,grammar-dev`), plus a tooling self-test for seeded L2
  positive/negative matching and manifest-hash validation. The probe emits
  declaration facts and Gate D single-file check aggregates over an explicit
  valid manifest; the evaluator joins Gate C L2 Tree-sitter seed labels and
  records `formal_status = NOT_MEASURED`.
- Regenerated current-pin labels for the exposed `b` split (historical label
  files were pinned to older extractor implementations):
  `.cache/review-gate-b-labels-current.json` and
  `.cache/review-gate-c-l2-seed-current.json`, then ran `holdout_probe` +
  `gate_b_evaluate.py` and `gate_c_evaluate.py` on that exposed split only.
- **Gate B preflight (exposed `b`, current labels):** valid clean C/C++/C#/
  Svelte 119/120, Go 117/120, others 120/120; malformed detection 60/60 all;
  localization Go 58/60, Python 59/60, Vue 59/60, others 60/60; incremental
  600/600 all; intact declaration gaps remain (e.g. TypeScript 265/410,
  C++ 3659/4007, Go 1696/1698). Receipt
  `.cache/review-gate-b-evaluation-b.json` sha256
  `e18ea0a9f9e9826558a75b56e52df4aa81062478bd60083e041bf6f0e0fa137c`.
- **Gate C L2 seed preflight (exposed `b`):** positive seed recall C 115/150,
  C++ 144/150, C# 149/150, Go 150/150, Java 150/150, JavaScript 147/150,
  Python 149/150, Rust 150/150, Svelte 149/150, TypeScript 138/150,
  Vue 145/150; negative identifier rejection C/C++/Go/Java/JS/Python/Rust/
  Svelte/Vue 150/150, TypeScript 148/150, C# 145/150; real L2 gaps remain
  (C conditional/recovered tails, TS accessor/object methods, Vue Options API
  methods). Receipt `.cache/review-gate-c-preflight-b-current.json` sha256
  `02de48956ab5e7c806c63dc9422e8bb227ec3c971559f3673cb2bf4bf8a0ec2f`;
  formal Gate C L3/L4 remain NOT_MEASURED.
- **Gate D clean preflight (exposed valid files, no independent labels):**
  single-file checks emit both uncertain and certain findings on syntactically
  valid real-world files (e.g. C/C++ MissingModule/MissingReturn, Rust
  DuplicateDeclaration/CallNonCallable, JS MissingModule/WrongArity), so
  formal Gate D labels/ON-OFF resource contract remain mandatory and OPEN.
  Gate E Tree-sitter comparison and Gate F out-of-tree package loader remain
  OPEN; registry preflight is still 13 valid ids with duplicate rejection and
  loader `not_implemented`. `reserve-formal` remains untouched.
- Tooling self-test `python3 tools/qualification/selftest.py` passes.
  Stage-4 canonical verification `tools/check.sh` exits 0 (receipt
  `.cache/review-vertical-check-stage4.log` sha256
  `90066906195e61e11daaeea8c0a506c1cc1580850b6518837bedc8d453cbd29e`).

### 2026-12-30 — Owner-approved bounded Gate F package loader

Implemented the bounded versioned data-package loader authorized by
`CORE-0.1-DECISION-RECORD-20261229.md` §2.4 (grammar-dev):
- New `engine::package_loader` (`PackageRegistry::discover` /
  `discover_with_limits`, `PackageEntry`, `PackageLoadLimits`,
  `PackageLoadError`, `PackageQuery`) discovers child package directories under
  an explicit root. Each package has `package.meta` (`format = 1`,
  `data-version`, unique `id`, `name`, built-in `base` frontend id, optional
  table algorithm), `grammar.gr`, `package.pkg` and optional `queries.txt`
  (`name<TAB>query`). Discovery validates version/schema/grammar/manifest/query
  compilation against the base schema within byte/count limits; per-package
  errors are deterministic and isolated from sibling packages; duplicate ids,
  built-in id collisions, mismatched meta/manifest ids and malformed metadata are
  rejected. Parser table/artifact construction is lazy (`is_compiled()` false
  for unused packages) and immutable; updated package files are accepted by
  re-running discovery in the same binary.
- Loaded `PackageFrontend` reuses the base built-in tokenizer/incremental lexer
  and declaration lowering, implements FullSyntax parse/document/recovery/edit,
  schema validation, queries (`PackageQuery::compiled`) and facts, and routes
  through `parse`, `IncrementalSession` and `DiagnosticSession` runtime paths.
  Projection plans, arbitrary native code, downloads and non-built-in base
  frontends are explicitly outside this bounded 0.1 package contract.
- Added `tests/package_loader.rs` (2 tests) covering two real out-of-tree
  generated/policy packages plus query package, parse/recover/edit/query/facts,
  diagnostic runtime route, version/grammar/manifest/budget rejection, fault
  isolation, unused-package laziness, duplicate/built-in validation and updated
  package data reload. Traced full-suite receipt: `tools/check.sh` returns 0
  including `package_loader`; `.cache/review-vertical-check-stage5.log` sha256
  `e36a9f87c4466f10b23b0d63b1053670559c8a43051d511d4234bf04caa85caf`.
  Release focused run passes 2/2 in 1.26s. Updated workflow probe reports loader
  format 1 available (`gate_f_preflight.out_of_tree_loader =
  bounded_data_package_loader`), receipt
  `.cache/review-vertical-workflow-probe.json` sha256
  `94bcc4f278a55133e592549ca373af0efebbf2b23da447abe544ce6cfbe1413b`.
- Gate F remains OPEN as a formal qualification verdict: the bounded loader
  implementation exists and its development tests pass, but independent
  qualification/formal reserve evidence, broader package ecosystem obligations
  (unqualified parts listed above) and fresh disjoint qualification runs are
  still required.

### 2026-12-30 — Helper producer policy and Rust modifier range alignment

Closed the remaining helper producer split and one contract-level Core/legacy
declaration divergence:
- Helper active-document consumers now always use the runtime-owned artifact
  (`runtime_artifact_allowed` no longer gates by language/size); open-time
  eager fact collection bounds remain a performance policy only, and
  recovered/unsupported-lowering paths keep the explicit uncertain legacy
  fallback. Helper protocol passes 48/48 in both default and `grammar-dev`
  profiles without legacy/Core switching by language.
- Rust generated declaration lowering now expands range/signature starts over
  leading lexer-trivia visibility modifiers (`pub`, `pub(crate)`,
  `pub(in path)`) via a shared `SchemaDeclarationRules` start hook, matching the
  documented first-modifier range contract and legacy Rust outline ranges;
  wave1 Rust fact expectations updated to assert `pub ...` spans. Remaining
  Core-vs-legacy differences are language-policy/representation differences
  (e.g. TypeScript accessor classification) rather than range artifacts.
- Verification: `tools/check.sh` exits 0; receipt
  `.cache/review-vertical-check-stage6.log` sha256
  `190af531638e1d494381c5700b8424c04f4b5acbf3fca69c4de21e541bf5ab6e`.
  Pi-helper protocol 48/48 default/`grammar-dev` (receipts
  `.cache/review-vertical-helper-default-stage6.log` sha256
  `1570b79af23d5e46c513a0ea77212c0eb575a30e5318080eb12807e4ceac7ed9`,
  `.cache/review-vertical-helper-grammar-stage6.log` sha256
  `d2606e4d9ad32298bff299486906aa7eaa23580f3295ba9a774d0063f2465e39`).
  Vertical probes remain parity-clean updated receipts:
  `.cache/review-vertical-probe.json` sha256
  `7e34aeb588e29fa68ffa2af2c66ea93ebddac27198d30d3a92c028ace7cc117b` and
  `.cache/review-vertical-workflow-probe.json` sha256
  `ae99e4cc5db02535b8e4e57dc17ec1063d5abcaee5cd5004c74d7e5d743e2466`.
- Remaining exposed Gate B/C gaps (C preprocessor alternate-branch declaration
  recall, TypeScript/Vue object-literal method declarations, other Gate B
  intact-recovery dimensions) and Gate D/E/formal-reserve qualification remain
  open and are the next preflight targets.

### 2026-12-30 — C aggregate facts, Gate E timing preflight and Gate D ON/OFF preflight

Closed the C-specific declaration-fact gap exposed by Gate C seed preflight and
built the remaining Gate E/Gate D preflight harnesses without touching
`reserve-formal`:
- C generated aggregate lowering now extracts trailing declarator names after
  the body (`typedef enum { ... } Color;`, `typedef struct { ... } Point,
  *PointPtr;`, nested `enum { ... } field;` / `struct { ... } nested;`) from
  the aggregate node's trailing token list. Anonymous typedef aggregates expose
  the first declarator as the container fact with body members parented to it;
  extra declarators become aliases; anonymous non-typedef aggregates stay
  transparent and expose field/value declarators under the enclosing parent.
  `node_name_spans` emits the same trailing declarator names. Added regressions
  `c_generated_lowers_aggregate_trailing_declarators_and_alternate_branches`
  and kept existing C/C++/wave1 conformance green.
- Tried also tokenizing C/C++ alternate `#else`/`#elif` branches to recover
  branch-only declarations; this raised C Gate C seed recall to 150/150 but
  broke item boundary balancing on malformed/truncated real files (C malformed
  intact-declaration recall 0.928→0.854, C++ 0.913→0.782), so the skip remains.
  With only the aggregate fix: exposed C Gate C seed recall rises 115→136/150;
  C malformed intact-declaration recall rises 0.928→0.945 (precision
  0.928→0.929); C++ unchanged. Remaining C misses are declarations only in
  skipped alternate preprocessor branches; TS/Vue seed misses are object-literal
  methods/local block bindings outside the lowering's document/member scope.
- Also verified the exposed `b` valid manifest still has one C file
  (`VisualPng.c`) that Tree-sitter itself reports with a parse error, so the
  exposed valid 119/120 C number is a manifest/oracle preflight issue rather
  than a Core clean-parse regression; exposed manifests were not rewritten and
  formal valid manifests must be revalidated before reserve consumption.
- Added `examples/gate_e_core_probe.rs` and `tools/qualification/gate_e_compare.py`
  for per-language full-parse and incremental-edit latency ratios against the
  pinned Tree-sitter libs on the same exposed valid files and incremental edit
  sequences. Exposed `b` preflight: Core full-parse p50/p95 ratios are
  0.10–0.72/0.10–0.73 (all ≤1.0), but incremental p50/p95 ratios are 1.98/1.27
  C, 1.84/1.28 C++, 2.29/9.82 C#, 4.86/26.75 Go, 4.08/10.03 Java, 1.08/6.74
  JavaScript, 1.34/2.30 Rust (Python/Svelte/TS/Vue already ≤1.0), with
  22–151 fallback edits per language—a real Gate E performance/fallback gap.
  Query latency, peak memory, grammar coverage and error recovery remain
  NOT_MEASURED in this preflight. Receipts
  `.cache/review-gate-e-core-b.json` sha256
  `fe9169c55587c7d2e32923db7f4af4c7c9bc3d8d535ab617cb57fe5c0a0627d8` and
  `.cache/review-gate-e-compare-b.json` sha256
  `5959347f1651253a13e4d744849ec49561c770cd0959567e607311f3f97827a1`.
- Extended `examples/gate_preflight_probe.rs` with per-finding inventories and
  split artifact/snapshot versus check-only timing; added
  `tools/qualification/gate_d_preflight.py` to validate frozen-label schema and
  manifest hashes, emit non-independent parser-observed candidates, and compute
  check-ON/OFF ratios. Exposed `b` check-only overhead is ~2–5% of check-OFF
  parse+snapshot p50 with zero check errors; certain/uncertain inventories are
  emitted for all languages but independent Gate D labels remain absent.
  Receipts: `.cache/review-gate-preflight-probe-b-stage8.json` sha256
  `b474657ba861358a1d564e15321c87843b32015b611bdab72b04d8e39633f51e`,
  Gate C `.cache/review-gate-c-preflight-b-stage8.json` sha256
  `efec75d878bcbd6415090ec35ac067588a1db87de0adbefbbe2b254fbeb967fb`,
  Gate D `.cache/review-gate-d-preflight-b-stage8.json` sha256
  `c3da228c97f06ed5d8f16e60c44765418686a0002294da5a97cd53f4479d162a`,
  candidates `.cache/review-gate-d-candidates-b-stage8.json` sha256
  `3597e1fff4b0daaa5de398a14e16bb41a26d94ea88cdcefdfa5b77e97965481b`.
  Gate B exposed malformed receipt after C fix:
  `.cache/review-gate-b-malformed-b-stage7b.json` and evaluation
  `.cache/review-gate-b-evaluation-b-stage7b.json` sha256
  `91283edd082700ee2fe466f40144913cf7552f5c7c1fc4fe15d3f6de106a0cc6`
  (C recall 0.945/precision 0.929, localization 60/60; C++ unchanged).
- Tooling self-tests extended with Gate D label validation/matching and Gate E
  percentile checks (`python3 tools/qualification/selftest.py` PASS).
- Verification: canonical `tools/check.sh` (CARGO_INCREMENTAL=0,
  CARGO_BUILD_JOBS=2) exits 0; receipt
  `.cache/review-vertical-check-stage8.log` sha256
  `8cbf9a3007172e6f296e226efbffca3607032586c80131748b5f2a0bbda09878`.
  Exposed malformed probe receipt
  `.cache/review-gate-b-malformed-b-stage7b.json` sha256
  `304039f9657c2eef454857a3965e48711c31c82d373698d9c93343ce5733dc33`.
  Vertical probes remain parity-clean after the C change: receipts
  `.cache/review-vertical-probe-stage8.json` sha256
  `dd905bea78dac4378b77ac61926b0aef1f5ce3cb071deb7b25fe2781af87086c` and
  `.cache/review-vertical-workflow-probe-stage8.json` sha256
  `5f0d7eebbcf48a3f195f914b00089260c68c6e3891729c431deef5c7c48d7349`.
  Pi-helper protocol remains 48/48 both profiles (receipts
  `.cache/review-vertical-helper-default-stage8.log` sha256
  `3ee443e30c3ed898b09670c06eeb7f3fa5b084f52932e5bd85cdccead6c519db`,
  `.cache/review-vertical-helper-grammar-stage8.log` sha256
  `c75d60842fbf71879a5a3dc42f368b945f15c36f389a23d043ace1e26631ed0b`).
- Remaining open: Gate E incremental fallback performance, query/memory/
  recovery comparison dimensions, independent Gate D labels, formal fresh
  disjoint reserve for B/C/D/E/F/G, and residual Gate B/C declaration gaps.

### 2026-12-30 — Gate E incremental recovered-state reuse and validation fast paths

Addressed the exposed Gate E incremental fallback/latency gap without changing
incremental/fresh equivalence contracts:
- `src/engine/frontends/shared/simple_generated.rs` now runs the structural
  post-pass on each clean top-level item even when the surrounding document is
  Recovered (per-child flags exclude error/recovered/partial/opaque items).
  Previously recovered documents skipped structural body shapes completely, so
  reusing clean items after an error fix could not equal a fresh Complete tree;
  now recovered→complete reuse is structurally safe.
- `src/engine/session/localized.rs` permits localized reconstruction from a
  recovered previous revision when old diagnostics overlapping the edited range
  are replaced by fresh region diagnostics; diagnostics inside the reparsed
  region but outside edited bytes or straddling reuse boundaries still force
  the conservative full fallback (preserving fresh diagnostic equality).
- Validation fast paths: `preprocessor_diagnostics` uses binary search over
  opaque token intervals instead of per-line linear scans; shared trailing
  operator validation no longer allocates a syntax-token/macro-vector on every
  edit; Go validation streams the token stream without allocating a filtered
  syntax vector. For previously Complete/clean revisions, a single-token
  identifier/keyword/number/character text edit that is not at document start
  (and contract-neutral for text-based validation) reuses the empty validation
  result; all other edits still run full validation.
- Added `tools/qualification/validate_manifest.py` to revalidate manifest
  contract/file hashes, byte counts, unique content and the C/C++ abstain
  Tree-sitter no-syntax-error rule before reserve consumption. Running it on
  exposed `b` finds 125 C/C++ files whose pinned Tree-sitter parse reports
  errors (including the known `VisualPng.c` and preprocessor-split `else`
  patterns); exposed manifests remain historical/unchanged and fresh formal
  manifests must be validated with this tool before formal use.
- Extended Gate E preflight with an all-node structural query latency proxy
  (`(_) @node` / `Pattern::any_node()`) and per-category incremental work
  counters/fallback reasons. Exposed `b` after changes: incremental equality is
  600/600 all 11 languages; fallback counts drop C 87→9, C++ 103→14, C# 71→55,
  Go 147→72, Java 22→12, JS 118→109, Python 117→108, Rust 58→44, Svelte
  125→108, TS 151→125, Vue 120 (component path unchanged). Final exposed
  preflight incremental p50/p95 ratios: C 1.47/0.81, C++ 1.17/0.99, C#
  1.84/8.25, Go 2.88/19.55, Java 3.46/8.38, JS 0.87/8.53, Python 0.35/0.52,
  Rust 1.07/1.71, Svelte 0.20/0.20, TS 0.43/0.47, Vue 0.46/0.48; full-parse
  p50 ratios are 0.08–0.62 and all-node query latency ratios 0.00–0.02 (query
  equivalence, memory and recovery comparison dimensions still NOT_MEASURED).
- Evidence receipts: canonical `tools/check.sh` (CARGO_INCREMENTAL=0,
  CARGO_BUILD_JOBS=2) exits 0, receipt
  `.cache/review-vertical-check-stage9.log` sha256
  `9ed4af1f00ed773c6eea47b8861600c7800078ebba39f56e6ace6f5fb0b66e08`.
  Gate B incremental `.cache/review-gate-b-incremental-b-stage10.json` sha256
  `adf32e86dc6d6efd0c16f10d49f541687e69a4a167932d524a54f41e84347461` and
  evaluation `.cache/review-gate-b-evaluation-b-stage10.json` sha256
  `48d60d7f6df224142933cd14b67487df76f20bfad43f39fae6eca0bb8df81e5c`;
  Gate E `.cache/review-gate-e-core-b-stage10.json` sha256
  `ffdbe93389755f24705fec3afc7c81ba868e22b9cb0ddd495b734d431c1f16f5` and
  `.cache/review-gate-e-compare-b-stage10.json` sha256
  `1065474ecf23debe15d8e2242d94abd8be9885b9753e98df1d19522095f01861`;
  manifest validation `.cache/review-validate-manifest-b.json` sha256
  `63dc70f7ad949551e04c0e37d0a68b4381fc7348800073ec02e997ea7f35006e`
  (125 violations on exposed `b`, exit 1). Vertical probes remain parity-clean
  (`.cache/review-vertical-probe-stage9.json` sha256
  `09dae54cfba7c1ab9ea419f014c0d34bd428e11a72e51aa12e641336e37df783`,
  `.cache/review-vertical-workflow-probe-stage9.json` sha256
  `7f3c28031427017d88c0f322edeca28c60620cdcb65013c01c628638a484a465`);
  helper protocol 48/48 both profiles (receipts
  `.cache/review-vertical-helper-default-stage10.log` sha256
  `44bf1942905da21736b35fe8829f8650506fb658ae85fd33450794ea2cca4883`,
  `.cache/review-vertical-helper-grammar-stage10.log` sha256
  `3bdf698a4a3b3f343d7896e196d352871fc78e9558d704a6b241e0331f23aeb4`).
- Added focused regressions for recovered→complete structural reuse without
  fallback and Go validation-neutral identifier vs first-keyword edits.
- Remaining open: higher incremental latency for item-at-a-time generated
  frontends (C#/Go/Java/Rust and C p50 still > baseline), query equivalence/
  memory/recovery Gate E dimensions, independent Gate D labels, fresh disjoint
  formal reserve validation/run for B/C/D/E/F/G.

### 2026-12-30 — Gate E incremental micro-optimizations and query/recovery preflight

- Rejected and reverted a trial enabling `GeneratedEntrySessionState`
  checkpoints for all `SimpleGenerated` frontends: it exposed C item-driver vs
  whole-document tree divergence on 4/120 exposed valid files and gave no
  consistent incremental latency win (details in `docs/EXPERIMENTS.md`).
- Kept behavior-neutral hot-path reductions: lazy transformed-children
  allocation and materialization capacities in the shared structural pass, and
  RHS-delimiter short-circuiting before left-operator checks in shared and Go
  validation. Canonical `tools/check.sh` (CARGO_INCREMENTAL=0,
  CARGO_BUILD_JOBS=2) exits 0 with receipt
  `.cache/review-vertical-check-stage12.log` sha256
  `bab85b8286468f82a1666f659eab0ff5b1f106cb1737698c53c1c8764d573476`.
- Gate E preflight now records `(identifier) @id` capture digests per file and
  optional malformed-detection comparison. Exposed `b` final preflight:
  full-parse p50/p95 ratios 0.09–0.74/0.09–0.73; incremental p50/p95 ratios C
  1.62/0.87, C++ 1.39/1.15, C# 2.13/9.52, Go 3.49/23.48, Java 4.06/10.10, JS
  0.98/9.86, Python 0.44/0.62, Rust 1.15/1.99, Svelte 0.24/0.23, TS 0.48/0.51,
  Vue 0.51/0.55 (all-node query latency 0.00–0.03). Identifier-query exact
  digest equivalence is only 0–6/120 files per language (Svelte/Vue unsupported
  in Core structural query without `identifier` node kind), exposing a real
  query coverage/equivalence gap rather than a PASS. Malformed detection is
  Core 60/60 all languages vs pinned Tree-sitter Go 58/60, Python 57/60, Svelte
  31/60, Vue 30/60, others 60/60; recovery localization/reachability and peak
  memory comparison remain NOT_MEASURED.
- Receipts: Gate E `.cache/review-gate-e-core-b-stage11.json` sha256
  `0455446bafdac51ce86ee3414ae5159c0c1bd957c19e658375a665c707f660e7` and
  `.cache/review-gate-e-compare-b-stage11.json` sha256
  `e6b6597bde48d8da516fda370828e3a342648b6ba8da3a12d6c123c92bd971db`.
  Gate B incremental remains 600/600 fresh-equivalent all 11 languages
  (`.cache/review-gate-b-incremental-b-stage11.json` sha256
  `adf32e86dc6d6efd0c16f10d49f541687e69a4a167932d524a54f41e84347461`, evaluation
  sha256 `48d60d7f6df224142933cd14b67487df76f20bfad43f39fae6eca0bb8df81e5c`).
  Vertical probes remain parity-clean (receipts
  `.cache/review-vertical-probe-stage11.json` sha256
  `604abc31b6e45b94731ba09b2ca7a3238c04be2e22260ee7f6d31afbe5f60c06`,
  `.cache/review-vertical-workflow-probe-stage11.json` sha256
  `b588294aeedc44036985283f5765aa403248c14abe0c857537fdc7bee517e433`);
  helper protocol 48/48 both profiles (receipts
  `.cache/review-vertical-helper-default-stage11.log` sha256
  `c571b410b590ad21fcf84b4648387d13e7b4a806043d12ae732cac68e90b60fd`,
  `.cache/review-vertical-helper-grammar-stage11.log` sha256
  `74985540bc8b6dfcea21cee5f3e15a43e9621a2dffebd9d35ab1dd8edcb6b2ca`);
  qualification tooling self-tests PASS.
- Remaining open: generated-frontend incremental latency above Tree-sitter
  (C/C++/C#/Go/Java/Rust), semantic identifier/query equivalence coverage,
  isolated peak-memory and recovery-quality comparison, independent Gate D
  labels, fresh disjoint formal reserve validation and formal B–G runs.

### 2026-12-30 — Gate E peak-memory preflight

Added `examples/gate_e_memory_probe.rs`, `tools/qualification/tree_sitter_memory_harness.c`
and `tools/qualification/gate_e_memory.py`: for each language, an isolated Core
process retains all valid-file Core results after a warmed baseline, while a C
harness dynamically loads the pinned Tree-sitter runtime/grammar, retains all
trees, and reports process VmHWM delta from the same warmed-after-load baseline.
Exposed `b` preflight peak-delta ratios (Core/Tree-sitter, all ≤1.0):
C 0.395, C++ 0.343, C# 0.185, Go 0.482, Java 0.438, JavaScript 0.410,
Python 0.352, Rust 0.180, Svelte 0.071, TypeScript 0.374, Vue 0.134.
Receipt `.cache/review-gate-e-memory-b.json` sha256
`ca2406743e0ebf4fec342f3740ba7871f303587df625cc73e6116f5ac09a6d23`.
This is retained-tree process-HWM preflight only; formal Gate E still requires
frozen workload/allocator/process-boundary methodology plus the remaining
query-equivalence and recovery-quality dimensions. Canonical `tools/check.sh`
exits 0 with receipt `.cache/review-vertical-check-stage13.log` sha256
`c355e487d97a55f95a6da76fe4ce03ea7a679c45ca19f64045d7b193cc5453ee`.

### 2026-12-30 — Session structural block cache and final Gate E preflight

Added a bounded per-session structural block cache used by localized region
reparsing:
- `src/engine/budget/structural_cache.rs` stores transformed `GreenChild`
  subtrees keyed by exact raw block source slice (width + two independent mixing
  hashes), bounded at 512 blocks / 512 KiB source width via FIFO eviction; keys
  are per-session/frontend and cached nodes contain relative widths only
  (position independent). The key is computed before flattening so cache hits
  skip both flattening and structural parse/materialization.
- Shared structural transform checks/inserts the cache before flattening a
  block, so unchanged method/function bodies inside a reparsed class/top-level
  item reuse atomic structural nodes instead of re-running the structural
  parser/materializer; positions/spans are derived from tree widths as before.
- Added `Frontend::document_validation_has_findings_after_edit` and a shared
  conservative local validation fast path for generated C/C++/Java/C#/Rust
  (policy flags per language; preprocessor/bracket/`@`/newline/directive/line-
  start-sensitive edits fall back to full validation) alongside Go's local
  validation path. Regressions cover local trailing-operator detection plus
  sensitive fallback edits; all 11 languages remain 600/600 fresh-equivalent.
- Verification: canonical `tools/check.sh` (CARGO_INCREMENTAL=0,
  CARGO_BUILD_JOBS=2) exits 0; receipt
  `.cache/review-vertical-check-stage16.log` sha256
  `302ec79b14eec4bddb3ec1f2ba05ad106563496eca96baf5f5d23825849f0ff6`.
  Gate B incremental remains 600/600 fresh-equivalent all 11 languages
  (`.cache/review-gate-b-incremental-b-final.json` sha256
  `adf32e86dc6d6efd0c16f10d49f541687e69a4a167932d524a54f41e84347461`).
- Final exposed Gate E preflight: full-parse p50/p95 ratios 0.08–0.60/0.08–0.62;
  incremental p50/p95 ratios C 1.12/0.76, C++ 0.84/0.64, C# 1.53/6.25, Go
  2.64/19.92, Java 2.85/5.73, JS 0.85/6.73, Python 0.37/0.56, Rust 0.90/1.29,
  Svelte 0.20/0.19, TS 0.42/0.46, Vue 0.47/0.49 (all-node query latency
  0.00–0.03). Identifier-query exact digest equivalence remains 0–6/120 files
  per language; malformed detection remains Core 60/60 vs Tree-sitter Go 58/60,
  Python 57/60, Svelte 31/60, Vue 30/60; recovery localization/reachability
  preflight result is recorded above. Retained-tree memory peak-delta ratios
  are 0.031–0.481 (all ≤1.0 preflight). Receipts:
  `.cache/review-gate-e-core-b-final.json` sha256
  `ce54a095f09f5fa65e4bdf11d3b55f55582ddbdfc856268834443468dbf8e29a`,
  `.cache/review-gate-e-compare-b-final.json` sha256
  `1740359b9ae2929cce359a05151e9d090b56f38a3d0e56db84091e08b4550a80`,
  `.cache/review-gate-e-memory-b-final.json` sha256
  `01cacbabfb80623f88e1e94dedf75756f8e44d3e1ea3a8a02929e030b41bc742`.
  Vertical probes remain parity-clean (receipts
  `.cache/review-vertical-probe-final.json` sha256
  `56d79b00436a8fe05bab2c24f07ec1ccdde8b80a83a76ccf92440cedbaab1e7b`,
  `.cache/review-vertical-workflow-probe-final.json` sha256
  `f1e3803b32fb39f55d18d7e48de54b9419541b870db96492bb7f013bbd54c378`);
  helper protocol 48/48 both profiles (receipts
  `.cache/review-vertical-helper-default-final.log` sha256
  `6285ed30134399f2ff482350079cc92af5b6bed7428cb485a1c3e250d54fb650`,
  `.cache/review-vertical-helper-grammar-final.log` sha256
  `2838517c184ccf18a55085d941a8055da5d08bdeff8f0d28ca478b1b2b2cfd95`);
  qualification tooling self-tests PASS.
- Remaining open: generated-frontend incremental latency still above Tree-sitter
  for C/C#/Go/Java (C++/Rust/JS now ≤1.0 preflight); identifier-query
  equivalence coverage; formal memory/recovery methodology; independent Gate D
  labels; fresh disjoint formal reserve validation and formal B–G runs.

### 2026-12-30 — Gate E recovery preflight and Gate D independent review protocol

- Added `tools/qualification/gate_e_recovery.py`: compares Core malformed
  receipt against pinned Tree-sitter error ranges + declaration extraction using
  frozen Gate B exposed labels and the same localization-window/declaration
  matching rules. Exposed `b` preflight (localization / intact-declaration
  recall / precision):
  - C: Core 60/60, 0.945, 0.941 vs Tree-sitter 57/60, 1.000, 0.986
  - C++: 60/60, 0.913, 0.789 vs 55/60, 1.000, 0.999
  - C#: 60/60, 0.991, 0.937 vs 50/60, 1.000, 0.999
  - Go: 58/60, 0.999, 0.992 vs 57/60, 1.000, 0.994
  - Java: 60/60, 0.970, 0.982 vs 50/60, 1.000, 0.973
  - JavaScript: 60/60, 0.994, 0.910 vs 49/60, 1.000, 0.921
  - Python: 59/60, 0.894, 0.755 vs 56/60, 0.999, 0.994
  - Rust: 60/60, 1.000, 0.995 vs 56/60, 1.000, 0.997
  - Svelte: 60/60, 0.937, 0.987 vs 28/60, 0.633, 1.000
  - TypeScript: 60/60, 0.646, 0.964 vs 51/60, 1.000, 0.979
  - Vue: 59/60, 0.852, 0.991 vs 30/60, 0.730, 1.000
  Receipt `.cache/review-gate-e-recovery-b.json` sha256
  `6770266c73cd5d375c65735bf2cb09a2b21ddd9f57760d0ab29764973e62304f`.
  The historical exposed label file's `manifest_sha256.malformed` value
  (`54ed5f6a…`) differs from the current exposed malformed-manifest hash
  (`fd3d961c…`); all 660 label paths and per-entry file SHA-256 hashes match,
  and the mismatch is recorded in the receipt (`labels_manifest_hash_match:
  false`) without rewriting historical labels. Recovery preflight remains
  `NOT_MEASURED` formally; localization/recall/precision only, not full
  reachability/uncertainty semantics.
- Tightened Gate D independent-review preparation: `gate_d_preflight.py` now
  rejects `label_scope = complete` labels without independent review metadata
  (`reviewer`, `reviewed_on`, `independent: true`, `protocol_version: 1`,
  `parser_output_used_as_oracle: false`) and per-finding `review_status`;
  README documents the candidate-packet -> independent source/oracle review ->
  frozen complete-label workflow. Seed/candidate files remain explicitly
  non-independent and never formal PASS evidence. Qualification selftests
  updated and PASS.
- Remaining open: Gate D actual independent labels; fresh disjoint formal
  reserve validation/run for B–G; generated incremental latency still above
  baseline for C/C#/Go/Java; identifier-query equivalence coverage; formal
  memory/recovery methods beyond preflight.

### 2026-12-30 — Generated-entry checkpoints with structural cache for C++/C#/Java/Rust

- Added shared `SimpleGeneratedEntryAdapter` and enabled session-native
  `GeneratedEntrySessionState` checkpoints for C++/C#/Java/Rust only: open
  session trees verify 120/120 fresh-parity per language on exposed valid files
  and incremental holdout stays 600/600 all languages. C remains on localized
  root reuse (its macro/declaration item-driver trees diverge from
  whole-document trees on 4/120 exposed files). Session parse budgets now carry
  the structural block cache through both localized and general/checkpoint
  drivers; recovered-state localized reuse remains available and resets stale
  parser state.
- Localized/recovered reuse plus structural cache improved final exposed Gate E
  incremental p50/p95 ratios to: C 0.91/0.53, C++ 0.83/0.44, C# 1.50/4.08, Go
  2.77/20.16, Java 2.46/4.30, JS 0.90/6.08, Python 0.40/0.58, Rust 0.93/1.07,
  Svelte 0.21/0.21, TS 0.44/0.48, Vue 0.47/0.49; full-parse p50/p95 0.08–0.63/
  0.08–0.63. Identifier-query exact digest equivalence remains 0–6/120 files per
  language; malformed detection Core 60/60 vs Tree-sitter Go 58/60, Python
  57/60, Svelte 31/60, Vue 30/60; memory retained-tree peak-delta ratios
  0.071–0.481.
- Verification: canonical `tools/check.sh` (CARGO_INCREMENTAL=0,
  CARGO_BUILD_JOBS=2) exits 0; receipt
  `.cache/review-vertical-check-stage17.log` sha256
  `7df6078a4672d919d953804bbf001baf7a26c122b65e03d0ce792a219211293d`.
  Receipts: Gate E core `.cache/review-gate-e-core-b-final.json` sha256
  `40032de24b68683890234cc288dfb6bbbb8fa4204322e5b1a689fefcac02a6b8`,
  compare `.cache/review-gate-e-compare-b-final.json` sha256
  `6ec1483647f08846bc2f941e6da7f576bdb4a04428b3816cd7e27961cdd4c542`,
  memory `.cache/review-gate-e-memory-b-final.json` sha256
  `e668911faf78cb2fabac9ba3bdff3c45556cfa7b9baa624a055ad0c27be1570a`;
  Gate B incremental remains 600/600
  (`.cache/review-gate-b-incremental-b-final.json` sha256 `adf32e86…`);
  vertical probes parity-clean (`.cache/review-vertical-probe-final.json` sha256
  `9126d32ce3de355b89cc2b3f3472ecec074f2455bce1dac79241238f0ec7a3af`,
  `.cache/review-vertical-workflow-probe-final.json` sha256
  `489817ef00bb8ec8f32129535475d5ebabd2128e4c28a539885e8abf7e68f718`);
  helper 48/48 both profiles (`.cache/review-vertical-helper-default-final.log`
  sha256 `be8dfe17c159ca266f9369095c1d87dec731c9522c99a436877150b1441ad9ed`,
  `.cache/review-vertical-helper-grammar-final.log` sha256
  `3d4e28c61e60affd8e96f0f9b1f3ff5e654000f1007fc85df9958489594f53e2`);
  qualification selftests PASS.
- Remaining open: incremental latency still above Tree-sitter for C#/Go/Java;
  identifier-query equivalence coverage; formal memory/recovery methodology;
  independent Gate D labels; fresh disjoint formal reserve validation/run for
  B–G.

### 2026-12-30 — Localized raw-token mapping, recovered reuse, and combined checkpoint path

- Fixed localized root reconstruction to map raw-token ranges when generated
  parsers insert zero-width synthetic tokens (Go implicit semicolons; 44/120
  exposed valid Go files had tree token_count > lexed token count and bypassed
  localization). Added raw positive-width leaf counting with an exact-count
  guard and kept O(1) token_count mapping for raw-compatible trees.
- Combined localized root reconstruction with session-native generated-entry
  checkpoints for C++/C#/Java/Rust by passing the session parser state into
  localized region parsing and normalizing edit state once before either path.
  Go session checkpoints remained disabled after measurement showed checkpoint
  overhead made localized incremental latency worse on the exposed corpus.
- Localized reuse now carries unchanged recovered/error prefix/suffix items
  when diagnostics are attributable (PARTIAL/OPAQUE/CONTEXT_SENSITIVE still
  fall back), and treats diagnostics as half-open at region boundaries without
  carrying EOF/boundary diagnostics when no reusable prefix/suffix exists.
  Added Go regression covering synthetic semicolons plus a recovered edit
  followed by a later localized edit; full canonical suite passes.
- Exposed `b` Gate E final incremental p50/p95 ratios: C 0.97/0.57, C++ 0.91/
  0.51, C# 1.51/4.03, Go 1.66/6.96, Java 2.46/4.41, JS 0.86/8.69, Python
  0.38/0.55, Rust 0.96/1.11, Svelte 0.21/0.21, TS 0.44/0.48, Vue 0.48/0.51;
  full-parse p50/p95 0.08–0.61/0.08–0.60. Go incremental p50 improved
  90.9→53.8 us and p95 3393→1163 us; fallback counts C 9→6, C# 55→43, Go
  72→16, Java 12→6, Rust 44→38, TS 125→123. Fresh equivalence remains 600/600
  all 11 languages. Identifier-query exact digest equivalence remains 0–6/120
  files per language; malformed detection unchanged (Core 60/60 vs Tree-sitter
  Go 58/60, Python 57/60, Svelte 31/60, Vue 30/60); retained-tree peak-delta
  memory ratios 0.05–0.481.
- Verification: canonical `tools/check.sh` (CARGO_INCREMENTAL=0,
  CARGO_BUILD_JOBS=2, local TMPDIR after clearing stale target artifacts that
  exhausted btrfs metadata) exits 0; receipt
  `.cache/review-vertical-check-stage19.log` sha256
  `0ffa1146e2d329531cc95e15a9f115243346ac5b405cc1e8eb7390c7547c0227`.
  Receipts: Gate E core `.cache/review-gate-e-core-b-final.json` sha256
  `19a8173424f3f18fc9897ef14baed89aa3dc2d3518e9b888ed037def6ba1ca8b`,
  compare `.cache/review-gate-e-compare-b-final.json` sha256
  `c9e290f2e389d8d37c37b4eb3b2297062fa6fe8a6440b7564b2500426927e1b1`,
  memory `.cache/review-gate-e-memory-b-final.json` sha256
  `d85ce27752dc031bc3521fbf7a8eb02c43c6bead1cd180302dd957f6600e46aa`;
  Gate B incremental `.cache/review-gate-b-incremental-b-final.json` sha256
  `ce48940468bd8c173b81117ad79801986bd9df3e94dd878033af12ecbfd354f0`,
  evaluation `.cache/review-gate-b-evaluation-b-final.json` sha256
  `f18783b620c43db41051b7b493d6b626e3e87a382b49d63394a4de359b44e6e0`;
  vertical probes parity-clean (`.cache/review-vertical-probe-final.json` sha256
  `103de6c1cf7b7b06a1f974cf0883c9120ee4fb6a34461e0eb249ddd052440df1`,
  `.cache/review-vertical-workflow-probe-final.json` sha256
  `06030d957320d0d7cb15bd694bca90af54f9e9805497d049ad69d7baef1274cb`);
  helper protocol 48/48 both profiles (`.cache/review-vertical-helper-default-final.log`
  sha256 `97777b1c464bcecb1e3f215b7070c9a29025a6cb032ccb2734baa22eb4d474d5`,
  `.cache/review-vertical-helper-grammar-final.log` sha256
  `0a91e9f3df0c14c5a7eb216f53c813cc774c20023cb3ade74d5b00f9326e4971`);
  qualification tooling self-tests PASS.
- Remaining open: incremental latency still above Tree-sitter for C#/Go/Java;
  identifier-query equivalence coverage; formal memory/recovery methodology;
  independent Gate D labels; fresh disjoint formal reserve validation/run for
  B–G.

### 2026-12-30 — Shared structural header/schema lookup fast paths

- Added `decl_header::syntax_header_tokens`, stopping declaration name-token
  traversal at the first top-level `{`, `=>`, or `;` instead of flattening
  entire class/method bodies. C#/Java/C++/C node-name spans now use header
  tokens except enum bodies and C aggregate trailing declarators, which retain
  full views. Structural block content hashing now mixes 8-byte chunks while
  preserving the 128-bit session-local key.
- Added direct-index fast paths for node/field names and binary-search fast
  paths for token names/trivia with conservative linear fallback, preserving
  correctness for arbitrary/non-canonical specs. This removed repeated linear
  schema scans from structural transformation and token mapping.
- Exposed `b` Gate E final incremental p50/p95 ratios: C 0.99/0.57, C++ 0.90/
  0.46, C# 1.37/3.50, Go 1.66/6.78, Java 2.27/3.72, JS 0.84/5.85, Python
  0.36/0.53, Rust 0.91/1.02, Svelte 0.21/0.19, TS 0.41/0.45, Vue 0.48/0.49;
  full-parse p50/p95 0.07–0.57/0.08–0.58. C#/Java incremental p50 improved
  from 1.51/2.46 to 1.37/2.27; all 11 languages remain 600/600 fresh
  equivalent. Identifier-query exact equivalence remains 0–6/120 files per
  language; malformed detection unchanged (Core 60/60 vs Tree-sitter Go 58/60,
  Python 57/60, Svelte 31/60, Vue 30/60); retained-tree peak-delta memory ratios
  0.083–0.481.
- Verification: canonical `tools/check.sh` (CARGO_INCREMENTAL=0,
  CARGO_BUILD_JOBS=2, local TMPDIR) exits 0; receipt
  `.cache/review-vertical-check-stage20.log` sha256
  `a21f84a2c9a57130e566687146b2d38a3858209924379575e84ab87cd1bf1e02`.
  Receipts: Gate E core `.cache/review-gate-e-core-b-final.json` sha256
  `b5297c4de09e9551a836692fef99ba5c043b6b96268bbcdad5495ba3bdd7a6db`,
  compare `.cache/review-gate-e-compare-b-final.json` sha256
  `c0838034ddbadbaf0bc8624a345ff10cb3ad4d048bc87c17f2646fa52de1559f`,
  memory `.cache/review-gate-e-memory-b-final.json` sha256
  `f188566bce10e7821b253186c3108f03563324997411018f8bec5560ffbfc660`;
  Gate B incremental remains 600/600 at
  `.cache/review-gate-b-incremental-b-final.json` sha256
  `ce48940468bd8c173b81117ad79801986bd9df3e94dd878033af12ecbfd354f0`
  (evaluation `f18783b620c43db41051b7b493d6b626e3e87a382b49d63394a4de359b44e6e0`);
  vertical probes parity-clean (`.cache/review-vertical-probe-final.json` sha256
  `634e012372711e7d10d4fd42599058e3cb1a81f65f49350d71386dd3b25c7e45`,
  `.cache/review-vertical-workflow-probe-final.json` sha256
  `05088889d6ae7c165f51b90b4b2e4cb609442d28e16f54776f811e488ebf8c26`);
  helper protocol 48/48 both profiles (`.cache/review-vertical-helper-default-final.log`
  sha256 `a8b306ceb5610fe9e64b378962131ed98b249ae0d6eaf4af9a4bd67ae1fe3e56`,
  `.cache/review-vertical-helper-grammar-final.log` sha256
  `031b8dc083c78e70d50fda5d2248a9d57d6b28ffaf7401c9caaa568d87c40f92`);
  qualification tooling self-tests PASS.
- Remaining open: incremental latency still above Tree-sitter for C#/Go/Java;
  identifier-query equivalence coverage; formal memory/recovery methodology;
  independent Gate D labels; fresh disjoint formal reserve validation/run for
  B–G.

### 2026-12-30 — Region-local lexer diagnostics and generated recovery ownership

- Localized reconstruction now accepts lexer diagnostics whose spans lie fully
  inside the reparsed region and normalizes them with item diagnostics. Go's
  edit validation fast path also runs from recovered states, checking package/
  EOF anchors only when the edit reaches them and local operator pairs around
  the change. Generated frontends opt into region-owned diagnostic replacement
  via `Frontend::localized_region_owns_diagnostics`; procedural/mixed
  frontends keep conservative overlap-only dropping.
- Conservative recovered edit paths no longer pass stale stateful checkpoints
  into localized parsing, then reset parser state as before. Removed unused
  session-local document-unchanged/parse-tree-invariant forward flags.
- Exposed `b` Gate E final incremental p50/p95 ratios: C 0.94/0.55, C++ 0.76/
  0.39, C# 1.18/3.20, Go 1.40/3.57, Java 2.09/3.51, JS 0.79/5.53, Python
  0.32/0.49, Rust 0.82/0.93, Svelte 0.17/0.17, TS 0.41/0.45, Vue 0.39/0.37;
  full-parse p50/p95 0.06–0.56/0.06–0.56. Fallback counts: C 3, C++ 8, C# 0,
  Go 0, Java 1, JS 109, Python 106, Rust 2, Svelte 108, TS 123, Vue 120.
  Holdout freshness stays 600/600 all 11 languages; identifier-query exact
  equivalence remains 0–6/120 files per language; malformed detection
  unchanged (Core 60/60 vs Tree-sitter Go 58/60, Python 57/60, Svelte 31/60,
  Vue 30/60); retained-tree peak-delta memory ratios 0.083–0.481.
- Verification: canonical `tools/check.sh` (CARGO_INCREMENTAL=0,
  CARGO_BUILD_JOBS=2, local TMPDIR) exits 0; receipt
  `.cache/review-vertical-check-stage21.log` sha256
  `f2607fa4f1d7fbe3347c0648cc6fb217aca8a5f2d498af44bc2f858b23495c19`.
  Receipts: Gate E core `.cache/review-gate-e-core-b-final.json` sha256
  `d12ba914dd652069e898e4dfb48eb3000c867a031c1507c2494c53671e3e9333`,
  compare `.cache/review-gate-e-compare-b-final.json` sha256
  `28a864ff741454751ffc638148945fd568303a5bb0af957030c92859a5049bf8`,
  memory `.cache/review-gate-e-memory-b-final.json` sha256
  `97e50dfc65dfd6ce4e0205b3d563ba353fe07fb7974201310f7276d8a7218567`;
  Gate B incremental remains 600/600 at
  `.cache/review-gate-b-incremental-b-final.json` sha256
  `9c6119e20ce612204cea05a6ebac62c2c462e9222bf8c52b03d344eb5f145c48`
  (evaluation `660d40494427d8f690436d5eccaa5907f1eab77f3011f7d3cf5c7d853b267532`);
  vertical probes parity-clean (`.cache/review-vertical-probe-final.json` sha256
  `531559b192aaecc1388f066007e9721bb93fdbd9c792bcc9e8fe5239511d7964`,
  `.cache/review-vertical-workflow-probe-final.json` sha256
  `cab58a9243218f51f95a957d54e3f4f40d1b389da385c34d4d9009d8b9150d9f`);
  helper protocol 48/48 both profiles (`.cache/review-vertical-helper-default-final.log`
  sha256 `b6f5421c243fa06a8870cb26fdbac492bd86b8740f171e8eb5744c5566b2c04d`,
  `.cache/review-vertical-helper-grammar-final.log` sha256
  `6237b43a74282a51000524da42199ca7a09b8e265f66eab75dad02f3edaa2c24`);
  qualification tooling self-tests PASS.
- Remaining open: incremental latency still above Tree-sitter for C#/Go/Java;
  identifier-query equivalence coverage; formal memory/recovery methodology;
  independent Gate D labels; fresh disjoint formal reserve validation/run for
  B–G.

### 2026-12-30 — Keep trusted localized recovered results

- The session previously discarded any non-Complete/diagnostic incremental
  result for a canonical full reparse even when localized reconstruction had
  already produced a fresh-equivalent result. This doubled recovered-edit work
  (notably generated `@@@` lexer-diagnostic edits) and overwrote localized work
  counters. Generated frontends whose `localized_region_owns_diagnostics`
  contract holds now keep trusted localized Complete/Recovered results;
  procedural/mixed frontends retain the canonical recovery pass.
- Added Go regression asserting a localized recovered edit matches fresh
  parse while retaining reused bytes and reparsing less than the whole source.
- Exposed `b` Gate E final incremental p50/p95 ratios: C 0.92/0.55, C++ 0.74/
  0.40, C# 1.22/3.07, Go 1.17/1.93, Java 2.01/3.20, JS 0.75/4.84, Python
  0.33/0.45, Rust 0.83/0.96, Svelte 0.21/0.20, TS 0.42/0.46, Vue 0.49/0.51;
  full-parse p50/p95 0.07–0.53/0.07–0.54. Go p95 ratio fell 3.57→1.93 and p50
  ratio 1.40→1.17. Fallback counts: C 3, C++ 8, C# 0, Go 0, Java 1, JS 109,
  Python 106, Rust 2, Svelte 108, TS 123, Vue 120. Holdout freshness stays
  600/600 all 11 languages; identifier-query exact equivalence remains 0–6/120
  files per language; malformed detection unchanged (Core 60/60 vs Tree-sitter
  Go 58/60, Python 57/60, Svelte 31/60, Vue 30/60); retained-tree peak-delta
  memory ratios 0.071–0.481.
- Verification: canonical `tools/check.sh` (CARGO_INCREMENTAL=0,
  CARGO_BUILD_JOBS=2, local TMPDIR) exits 0; receipt
  `.cache/review-vertical-check-stage22.log` sha256
  `5607a7b7a766fc8d9a2833e1c81d718171ead917e674967c6cbdbeb17092b6fb`.
  Receipts: Gate E core `.cache/review-gate-e-core-b-final.json` sha256
  `62b248b85731de0f1cce1407eb04a60ce95ca6c35280dbf1ff60b32f8172dca4`,
  compare `.cache/review-gate-e-compare-b-final.json` sha256
  `fa99a9a2cc6c2ae864061a5489a7845649a3be55eeb84be74d027e3d3c3e0941`,
  memory `.cache/review-gate-e-memory-b-final.json` sha256
  `344a04443c443458012a334fa816d2bd408f7db64b814a9f77e51b1ef2deb5c1`;
  Gate B incremental remains 600/600 at
  `.cache/review-gate-b-incremental-b-final.json` sha256
  `9c6119e20ce612204cea05a6ebac62c2c462e9222bf8c52b03d344eb5f145c48`
  (evaluation `660d40494427d8f690436d5eccaa5907f1eab77f3011f7d3cf5c7d853b267532`);
  vertical probes parity-clean (`.cache/review-vertical-probe-final.json` sha256
  `0c3a6c4d4d0d9e054856969629bb1de6580cb2d5191c57f7eb41d4f74f0d9343`,
  `.cache/review-vertical-workflow-probe-final.json` sha256
  `08883f8ab553838ffb00bc06abf6083cef4d497f0a57278880643b8c4236d0b6`);
  helper protocol 48/48 both profiles (`.cache/review-vertical-helper-default-final.log`
  sha256 `192dd8818216928d60685f9b5e6604b796130025546351c6a24effc5f0f71f28`,
  `.cache/review-vertical-helper-grammar-final.log` sha256
  `f3b5c754a874be71a8af0cd8d59b81b2c426ee2e7eee8a9f23945ae6b13d9ebe`);
  qualification tooling self-tests PASS.
- Remaining open: incremental latency still above Tree-sitter for C#/Java (Go
  p50 1.17, p95 1.93); identifier-query equivalence coverage; formal memory/
  recovery methodology; independent Gate D labels; fresh disjoint formal
  reserve validation/run for B–G.

### 2026-12-30 — Parse-invariant same-token tree reuse

- Added `Frontend::parse_tree_invariant_after_edit` and shared
  `shared/parse_invariance.rs`: for clean Complete FullSyntax revisions, the
  session reuses the entire tree without parsing or structural transform when
  a same-length edit preserves every token span/kind/flags and mapped grammar
  terminal, allowing only trivia or identifier/number/string/character
  spellings while rejecting structural keyword changes. Shared schema/session
  helpers moved duplicated old-token lookup and kept source files within the
  architecture size budget.
- This covers roughly half of exposed edits across generated languages. Added
  regression covering Go zero-reparse reuse, structural-keyword reparse
  (`if`→`qq`) for Java/C#/C, and a following resized Java edit using parser
  checkpoints after a reused rename.
- Exposed `b` Gate E final incremental p50/p95 ratios: C 0.48/0.30, C++ 0.28/
  0.39, C# 0.31/2.76, Go 0.54/1.27, Java 0.42/2.68, JS 0.84/5.60, Python
  0.37/0.51, Rust 0.46/0.75, Svelte 0.21/0.21, TS 0.42/0.48, Vue 0.47/0.47;
  full-parse p50/p95 0.08–0.54/0.08–0.59. All 11 languages are now at
  incremental p50 ≤1.0 on exposed preflight; C#/Go/Java p50 ratios moved from
  1.22/1.17/2.01 to 0.31/0.54/0.42. Fallback counts: C 3, C++ 8, C# 0, Go 0,
  Java 1, JS 109, Python 106, Rust 2, Svelte 108, TS 123, Vue 120. Holdout
  freshness stays 600/600 all 11 languages; identifier-query exact equivalence
  remains 0–6/120 files per language; malformed detection unchanged (Core 60/60
  vs Tree-sitter Go 58/60, Python 57/60, Svelte 31/60, Vue 30/60); retained-tree
  peak-delta memory ratios 0.084–0.481.
- Verification: canonical `tools/check.sh` (CARGO_INCREMENTAL=0,
  CARGO_BUILD_JOBS=2, local TMPDIR) exits 0; receipt
  `.cache/review-vertical-check-stage23.log` sha256
  `fded0a2f2b95dfdeb5a66662b06dc09957a45bc0f03266abd2a87b9da9197aeb`.
  Receipts: Gate E core `.cache/review-gate-e-core-b-final.json` sha256
  `42a4c6222d3ad92fcf09a12a027f8a943585d5f387805d1782c13d0f216b93a8`,
  compare `.cache/review-gate-e-compare-b-final.json` sha256
  `903b54def70814f4580730f4ae2c88a6877f066e3756a549b5736f8fcded764e`,
  memory `.cache/review-gate-e-memory-b-final.json` sha256
  `82e8980fd982ad2a9edd089beb96219e02249dacff4d3a8f50b2f458d5dfbb13`;
  Gate B incremental remains 600/600 at
  `.cache/review-gate-b-incremental-b-final.json` sha256
  `9c6119e20ce612204cea05a6ebac62c2c462e9222bf8c52b03d344eb5f145c48`
  (evaluation `660d40494427d8f690436d5eccaa5907f1eab77f3011f7d3cf5c7d853b267532`);
  vertical probes parity-clean (`.cache/review-vertical-probe-final.json` sha256
  `515129facce00263cd3f097c1a59e05c72768b85aeb43762cbe3e964c6b234cd`,
  `.cache/review-vertical-workflow-probe-final.json` sha256
  `a4602bb4e6652b62f07e347c5d615a121b2212b836e32fc627c224ad0ea9065d`);
  helper protocol 48/48 both profiles (`.cache/review-vertical-helper-default-final.log`
  sha256 `b86ba1ccb8aa523998fd919949d6fc9c4c52d4afc33b5e44e316e559ed052174`,
  `.cache/review-vertical-helper-grammar-final.log` sha256
  `2e5c7586d20d0b0eeb02d023ccb94278674bf319c5286f6ca9289e2ed6d0feee`);
  qualification tooling self-tests PASS.
- Remaining open: incremental p95 above baseline for C#/Java/Go/JS;
  identifier-query equivalence coverage; formal memory/recovery methodology;
  independent Gate D labels; fresh disjoint formal reserve validation/run for
  B–G.

### 2026-12-30 — Narrow Java/C# edited-member splicing

- Added `shared/member_reuse.rs` and `Frontend::try_reuse_edited_member`:
  for generated Java/C# containers, an edit confined to a member reparses only
  that member through the synthetic recovery wrapper, structurally transforms
  only the replacement member, and splices it into unchanged sibling/member
  containers while updating widths/token counts and noting the edit to parser
  checkpoints. Uncertain boundaries, recovery/ambiguity, or non-member edits
  fall back to localized/full parsing.
- Moved `EngineError` to `frontend/error.rs` to keep `frontend.rs` within the
  production size budget; added C#/Java member/container kind declarations.
- Exposed `b` Gate E final incremental p50/p95 ratios: C 0.50/0.31, C++
  0.26/0.36, C# 0.28/1.17, Go 0.53/1.30, Java 0.41/1.29, JS 0.84/5.71,
  Python 0.37/0.51, Rust 0.45/0.71, Svelte 0.21/0.21, TS 0.41/0.46, Vue
  0.47/0.49; full-parse p50/p95 0.08–0.58/0.08–0.58. C# p95 ratio improved
  2.76→1.17, Java 2.68→1.29; all 11 languages remain incremental p50 ≤1.0.
  Fallback counts: C 3, C++ 8, C# 0, Go 0, Java 1, JS 109, Python 106, Rust 2,
  Svelte 108, TS 123, Vue 120. Holdout freshness stays 600/600 all 11
  languages; identifier-query exact equivalence remains 0–6/120 files per
  language; malformed detection unchanged (Core 60/60 vs Tree-sitter Go 58/60,
  Python 57/60, Svelte 31/60, Vue 30/60); retained-tree peak-delta memory
  ratios 0.083–0.483.
- Verification: canonical `tools/check.sh` (CARGO_INCREMENTAL=0,
  CARGO_BUILD_JOBS=2, local TMPDIR) exits 0; receipt
  `.cache/review-vertical-check-stage24.log` sha256
  `df307ebe09645020e731015fbfb004e8c8045a93ff1ec8fd5d2c1cd4b2d5b61f`.
  Receipts: Gate E core `.cache/review-gate-e-core-b-final.json` sha256
  `ec7fb0d1e848e2609d29334c1ab342a28d92ce7031b72e7c2cae453fdb7ae575`,
  compare `.cache/review-gate-e-compare-b-final.json` sha256
  `891b0caf66df958601ccfc2b34f7c13a4b79e5f23945ba9f24bd8f5e942f92d7`,
  memory `.cache/review-gate-e-memory-b-final.json` sha256
  `7beee186862fff7d1b049601c0b8812e91b28301d6327caeb8780ce6761e9d21`;
  Gate B incremental remains 600/600 at
  `.cache/review-gate-b-incremental-b-final.json` sha256
  `9c6119e20ce612204cea05a6ebac62c2c462e9222bf8c52b03d344eb5f145c48`
  (evaluation `660d40494427d8f690436d5eccaa5907f1eab77f3011f7d3cf5c7d853b267532`);
  vertical probes parity-clean (`.cache/review-vertical-probe-final.json` sha256
  `6a3585f952318428ceb292a988231fbaa008f6e9b6f181743911f5b9d0a098bc`,
  `.cache/review-vertical-workflow-probe-final.json` sha256
  `e151fb433811ba60495cf099983577fe9828981f90c80f01be1ea5e8bdce7840`);
  helper protocol 48/48 both profiles (`.cache/review-vertical-helper-default-final.log`
  sha256 `17cc0a727c60518d5985453c07922108f11d7c4cebe38698246245a512c3c978`,
  `.cache/review-vertical-helper-grammar-final.log` sha256
  `19b84cff23b4fa213d6f257e57e7f3f8fc5397db53bb6690b37989a6f0522630`);
  qualification tooling self-tests PASS.
- Remaining open: incremental p95 still above baseline for C#/Java/Go/JS; JS is
  the largest gap. Identifier-query equivalence coverage; formal memory/recovery
  methodology; independent Gate D labels; fresh disjoint formal reserve
  validation/run for B–G.
