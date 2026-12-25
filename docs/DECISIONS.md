# Architecture Decisions

> **Record only (non-normative).** ADR rationale ledger; current architecture/contracts are in [../ARCHITECTURE.md](../ARCHITECTURE.md).

Status: consolidated decision record for the stabilized M3 baseline. Decisions
are append-only when superseded; historical rationale remains in archived
reports. Related evidence is in [EVIDENCE.md](EVIDENCE.md), rejected trials in
[EXPERIMENTS.md](EXPERIMENTS.md), and remaining debt in
[ROADMAP.md](ROADMAP.md).

## ADR-001 — Preserve the immutable tree/schema/request core

- **Status:** Accepted (M3 consolidation, 2026-12-19; rationale consolidated
  from 2026-12-16..19 review/design records).
- **Context:** The research campaign evaluated representation, allocation,
  validation, and execution alternatives, including arena/flat storage and
  semantic-tree layouts. Measured gains were not demonstrated as
  representation-independent, while existing contracts were heavily tested.
- **Decision:** Retain the lossless immutable `GreenNode`/`CoreTree` storage,
  ID-based schema, request/plan, source-map, budget/accounting, lossless,
  projection, and snapshot-sharing contracts. Do not perform a structural core
  rewrite. Confine representation experiments to separate evidence-backed work.
- **Rationale/consequences:** The main issues were duplicated orchestration and
  sidecar language knowledge, not proven failure of tree storage. Keeping the
  core preserves compatibility and the differential oracle; future storage
  changes require fresh workload/qualification evidence. See `archive/STABILIZATION-20261219.md`,
  `archive/ARCHITECTURE-REVIEW-AND-STABILIZATION-20261219.md`.

## ADR-002 — One canonical semantic truth with derived guarded acceleration

- **Status:** Accepted (stabilization S3).
- **Context:** Multiple execution variants accumulated: scalar reference,
  compact/fused tables, kernels, closure prototypes, and qualification semantic
  trees. Their semantics and public roles overlapped.
- **Decision:** Treat the scalar LR/GLR reference and CoreTree semantic path as
  correctness truth. Treat fused/compact execution as derived acceleration;
  fused tables carry the source `ParseTable` digest and fall back to reference on
  mismatch or unsupported/error cells. Keep non-canonical compact/kernel/contract
  and E1/closure variants only through `engine::grammar::research` for
  differential/receipt reproduction. Qualification `SemanticTree`/`parse_semantic*`
  remains a separately named spike, not used by built-in frontends.
- **Rationale/consequences:** Preserves one oracle for parity and fallback while
  retaining research reproducibility. Public surface narrows; archived variants
  are not supported production APIs. See `archive/STABILIZATION-20261219.md`,
  `CORE-CONTRACTS.md` C13–C15, `tests/core_grammar_fused.rs`.

## ADR-003 — Compact fused runtime tables, not direct-codegen, for generated execution

- **Status:** Accepted after direct-codegen experiment rejected.
- **Context:** Direct-coded LR generated Rust failed the historical F2 efficiency
  criterion and required very large per-grammar code; polymorphic generic code
  also failed efficiency/scale. Compact/fused 64-bit table cells avoided
  per-grammar generated code while preserving table-driven runtime parity.
- **Decision:** Use table-driven compact/fused representations for generated
  frontends; do not adopt direct-codegen as a production or general runtime
  mechanism. Use static table manifests rather than runtime dense
  reconstruction (ADR-005). Keep performance claims tied to matched evidence;
  F2/F3 formal stable-host gates remain open.
- **Rationale/consequences:** Footprint/init gains are demonstrated in receipts;
  semantic fusion is near parity or slower than reference on measured
  workloads, so recognition fusion and semantic fusion are treated as distinct
  costs. See `EXPERIMENTS.md` (direct-codegen, unary closure/kernel entries),
  `archive/CORE-QUALIFICATION-20261217.md`, `archive/RUNTIME-REPRESENTATION-GENERALITY-RESULTS-20261218.md`.

## ADR-004 — Unified document orchestration with explicit strategy fallback

- **Status:** Accepted (stabilization S1).
- **Context:** Whole-document stateless paths, item/session paths, recovered
  prefix reuse, and projection had duplicated validation/ownership and could
  diverge in counters/status.
- **Decision:** Put shared document orchestration, speculative budget handling,
  top-item/status flags, and clean/recovered/prefix decisions in
  `engine::document`. Generated languages implement a narrow document protocol
  (terminal mapping, cuts, projection rewrite). Keep separate canonical
  item/session/recovery strategies where behavior differs; invalid, dirty,
  ambiguous, partial, or mismatched fast results fall back to canonical paths.
- **Rationale/consequences:** One owner for fallback/accounting avoids silent
  divergence without forcing all execution strategies into one algorithm.
  Tests enforce fresh/session tree parity and exact fallback accounting. See
  `ARCHITECTURE.md` §5, `src/engine/document.rs`, `src/engine/document/generated.rs`.

## ADR-005 — Static dense manifests and one-time immutable artifact validation

- **Status:** Accepted (stabilization S2).
- **Context:** Generated artifacts rebuilt dense tables from compact tables and
  repeatedly validated invariant binding/recovery metadata on runtime paths.
- **Decision:** `grammar_codegen` emits a static dense manifest; generated
  artifacts construct `ParseTable` directly from it and validate table,
  binding, schema, and recovery invariants once in immutable
  `GeneratedArtifacts`/`ValidatedEntry`. Debug builds and external frontends
  retain full tree validation; built-in release frontends rely on constructor
  invariants and collect opaque regions.
- **Rationale/consequences:** Cold initialization improved substantially in
  matched single-sample probes and structural behavior stayed identical. The
  trade-off is larger generated source/binary size and one-time metadata
  binding; compact encoding remains backlog. Trust boundaries stay explicit.
  See `archive/STABILIZATION-20261219.md` §3, §8.

## ADR-006 — Keep generated frontends and grammar tooling opt-in

- **Status:** Accepted (reaffirmed at M3).
- **Context:** Generated JS/Python subsets demonstrate framework generality and
  real-world coverage, but remain bounded and use experimental grammar
  artifacts; procedural frontends are default compatibility paths.
- **Decision:** Keep generated frontends, grammar tooling, qualification
  harnesses, and archived research under `grammar-dev`; keep default registry
  `javascript`, `python`, `typescript`, and require explicit separate scope to
  promote or change defaults. Do not add a public plugin ABI without evidence.
- **Rationale/consequences:** Prevents bounded subset coverage from regressing
  production behavior and preserves a clean default dependency surface. See
  `Cargo.toml`, `src/engine/registry.rs`, `tests/core_engine.rs`.

## ADR-007 — Contextual terminals are a grammar/table/runtime capability

- **Status:** Accepted.
- **Context:** Contextual keywords (`from`/`as`/`of` in JS; `type` in Python,
  object-brace ambiguity) otherwise cause duplicated grammar towers or
  language-specific parser hacks.
- **Decision:** Grammar declarations specify `contextual PRIMARY FALLBACK [...]`.
  Validation/digests/round-trip include them; `ParseTable` stores compact
  fallback lists plus a derived primary bitmask and resolves according to parser
  state. Canonical, GLR, optimized, and semantic paths share that contract.
- **Rationale/consequences:** Eliminates duplicate grammar towers and
  supports both real consumers without sidecar parser workarounds. Contextual
  resolution has measured overhead on some paths; it is accepted as capability
  cost and only revisited if matched data shows material impact. See
  `archive/CONSOLIDATED-CONTEXTUAL-AND-PYTHON-MODERN-20261219.md`,
  `tests/core_grammar_contextual_terminals.rs`.

## ADR-008 — Projection is lossless cut/reparenting with shared structural scanning

- **Status:** Accepted.
- **Context:** Earlier projection computed cuts in separate scanners, could
  mis-handle zero-width layout tokens, and duplicated language boundary logic.
- **Decision:** Language scanners compute structure/cuts once per item;
  projection consumes precomputed cuts and a shared pruned keyed rewrite
  preserves exact zero-width token ownership. Clean projected whole-document
  paths use a borrowed prepared view and projected entry parser; dirty or
  unsupported cases fall back to canonical item/session paths.
- **Rationale/consequences:** Expanded valid fixtures become Complete/lossless
  with token inventory and session parity, while projection stays a lossless
  view contract. See `archive/CONSOLIDATED-FOLLOWUP-20261219.md`,
  `archive/CONSOLIDATED-STRUCTURAL-AND-NESTED-INTERPOLATION-20261219.md`,
  `src/engine/projection.rs`.

## ADR-009 — Accept transparent-tail cache; reject broader per-node cache variant

- **Status:** Accepted (variant rejected).
- **Context:** Repeated short transparent reduction tails caused redundant
  simulation/dispatch on canonical semantic execution.
- **Decision:** Cache up to bounded transparent-tail recipes in a lazy
  fixed-size parser-stack cache (no shared artifact heap) and replay with exact
  budget/profile/checkpoint parity; fall back to scalar on invalid/cycle/budget
  cases. Do not apply cache lookup after every node reduction.
- **Rationale/consequences:** Paired same-process 24 KB semantic runs improved
  (~0.785× JS, ~0.887× Python in the recorded shared-host window), while the
  after-every-reduction variant was ~0.88× slower and was rejected. Evidence is
  host-conditioned; no default behavior change. See
  `archive/CONSOLIDATED-TRANSPARENT-AND-REAL-WORLD-20261219.md` and
  `EXPERIMENTS.md`.

## ADR-010 — Language-owned lexical/node semantics remains the target architecture direction

- **Status:** Accepted direction; not implemented as a structural replacement.
- **Context:** Architecture review found grammar/language knowledge split
  across wrappers, scanners, bindings, and boundary logic (AL-1..AL-4).
- **Decision:** Preserve current M3 baseline and record a selective
  subsystem-evolution direction: a grammar-attached language package
  (scanner/mode + node/field/production metadata), selective stateful document/
  incremental/recovery engine, eliminating duplicate execution variants through
  evidence-backed replacement. No structural replacement starts without a new
  approved milestone and third-language/generalization evidence.
- **Rationale/consequences:** This debt is real but did not justify a rewrite
  during M3; moving it now would risk contracts without evidence. See
  `archive/ARCHITECTURE-REVIEW-AND-STABILIZATION-20261219.md` §Findings/§Decision,
  `ROADMAP.md`.

## ADR-011 — Tree-sitter is an external reference, not a dependency or parity claim

- **Status:** Accepted.
- **Context:** Tree-sitter provides a mature observable parser reference; the
  project study inspected its grammar/tooling model and compared selected
  fixtures. Different error/node/shape contracts prevent naive equivalence.
- **Decision:** Keep Tree-sitter optional/manual comparison via tools and
  fixtures, never a runtime dependency, and compare only defined observable
  contracts on matched fixtures. Do not claim complete Tree-sitter replacement
  or performance parity from limited probes.
- **Rationale/consequences:** Preserves dependency/feature boundaries and keeps
  comparisons honest. See `archive/TREE-SITTER-STUDY-20261217.md`,
  `tools/tree_sitter_observable_probe.py`, `archive/CONSOLIDATED-CONTEXTUAL-AND-PYTHON-MODERN-20261219.md`.

## ADR-012 — Real-world coverage grows in bounded, opt-in increments

- **Status:** Accepted.
- **Context:** Grammar expansion exposed architecture gaps (contextual
  terminals, duplicated towers, boundary bugs) and bounded subset limits.
- **Decision:** Add modern language coverage incrementally to generated subset
  grammars/bindings/layout/projection, with supported and explicit gap fixtures;
  nested template/f-string contexts use the shared restartable outer /
  non-restartable inner wrapper pattern. Keep unsupported constructs lossless and
  non-Complete/diagnostic; do not imply full JavaScript/Python coverage.
- **Rationale/consequences:** Capability grows without silently changing default
  frontends or hiding gaps. Current supported/gap boundaries are in README and
  `tests/fixtures/real_world/`. See `archive/CONSOLIDATED-STRUCTURAL-AND-NESTED-INTERPOLATION-20261219.md`.

## ADR-013 — Stabilization trade-offs accepted for M3

- **Status:** Accepted.
- **Decision:** Accept the static-manifest size increase for faster cold
  initialization and simpler runtime artifacts; accept release-built-in trust
  boundary with debug/external full validation; keep canonical fallback on
  semantic/session uncertainty; preserve `grammar-dev` gate and procedural
  defaults; leave F2/F3 formal gates open rather than waiving them.
- **Rationale/consequences:** These choices preserve correctness/compatibility
  and remove duplicated runtime work with measured structural parity. Residual
  costs are tracked in `ROADMAP.md`. See `archive/STABILIZATION-20261219.md`
  §5–§9.

## ADR-014 — Documentation has one canonical hierarchy and a frozen archive

- **Status:** Accepted (post-M3 documentation consolidation).
- **Decision:** Living canonical docs are indexed in `docs/README.md`; dated
  reports/handoffs/reviews move byte-for-byte to `docs/archive/` and are not
  edited. Root README/AGENTS/MEMORY point to the hierarchy; negative results and
  evidence inventories are maintained in `EXPERIMENTS.md` and `EVIDENCE.md`.
- **Rationale/consequences:** Prevents stale historical claims from being read
  as current state while preserving reproducibility and original measurements.
  Raw receipts remain ignored under `.cache/`; archived path strings remain
  historical. This decision governs documentation only, not runtime.

## ADR-015 — M4 language packages plus Go as the third-language generality proof

- **Status:** Accepted for the post-M3 M4 working tree.
- **Context:** ADR-010 recorded language knowledge (schema, token mapping,
  recovery, field/production bindings) split across generated bindings and
  language glue, and required third-language/generalization evidence before a
  structural replacement.
- **Decision:** Make `grammars/*.gr` inline production annotations plus
  `grammars/*.pkg` manifests the authoritative in-tree language-package source.
  Resolve manifests during code generation into static package data emitted
  with tables and schema bindings; construct/validate immutable
  `GeneratedArtifacts` once at initialization; share token mapping and
  generated-document orchestration across frontends. Add a bounded Go subset as
  the third-language proof using shared document/session/projection paths and
  an independent `go/parser` oracle. For Go composite literals, use an explicit
  bounded-GLR conflict on `primary` because contextual `LBRACE` fallback is
  blocked by LALR-merged block-shift lookahead in parenless control headers.
- **Rationale/consequences:** Removes duplicated JS/Python binding/wrapper glue
  and validates the package abstraction on a third language without changing
  defaults, trait surfaces, or adding a public plugin ABI. Go coverage remains a
  bounded opt-in subset; unsupported constructs stay lossless/explicit, and no
  runtime performance claim is made. See
  `archive/M4-LANGUAGE-PACKAGE-AND-GO-20261220.md` and `ROADMAP.md`.

## ADR-016 — M4 checkpoint continuation, bounded retention accounting, and derived allocation fixes

- **Status:** Accepted for the post-M3 M4 working tree.
- **Context:** M4 continuation records post-prefix checkpoints to reduce repeated
  suffix parsing and retains them in a session-owned bounded cache. Reviewing
  allocation attribution showed that per-checkpoint duplicate node accounting
  spent temporary traversal allocations and over-counted shared immutable tree
  nodes; projection collapse over-reserved interior tokens; incremental lex
  exact old-length capacities forced whole-document vector growth for small
  edits. Flattened sequence snapshots still clone child vectors, and chunking
  them was measured and rejected for this round.
- **Decision:** Keep the immutable `Arc<GreenNode>` structural core and cloned
  checkpoint branch snapshots. Retain checkpoints only through trusted-suffix or
  verified full-input continuation with fresh-parity/recovery fallback; count
  reachable shared tree nodes once across all retained checkpoints, include
  branch sequence/leading-trivia heap and shared evidence once, and reuse
  session-owned traversal scratch (discarded on reset). Keep oldest evidence-group
  eviction under explicit retention limits. Precompute exact collapse capacity;
  reserve bounded replacement-derived incremental-lex headroom; do not add a
  persistent/chunked sequence representation or public table ownership/ABI
  change without new matched evidence.
- **Rationale/consequences:** Preserves correctness, lossless/schema/budget
  contracts, and fresh structural parity while removing avoidable accounting and
  allocation work. Retained-byte accounting is approximate logical/live storage,
  not physical RSS; snapshot child-vector cloning, ~1,000 artifact-init
  allocations, descriptor reuse, and nested-adapter duplication remain explicitly
  deferred. F2/F3 formal stable-host gates stay open; shared-host timings are not
  qualification evidence. See
  `archive/M4-STATEFUL-AND-ARTIFACT-20261220.md`,
  `archive/M4-RETAINED-ALLOCATION-20261220.md`, and the final M4 closeout report.

## ADR-017 — M5 uses bounded shared query/grammar capabilities without default promotion

- **Status:** Accepted (M5 implementation increment; working tree, no new tag).
- **Context:** The M4 framework had strong contracts but a missing textual
  structural query layer and generated-frontend syntax gaps on representative
  JS/Python/Go workloads. The frozen M5 scope prioritized shared capability
  completeness and correctness over a new optimization campaign.
- **Decision:**
  - Add a bounded textual S-expression query layer in `engine::query_text`
    compiled against `LanguageSpec`, preserving the existing typed `query`
    API. Execution is read-only, deterministic, ranged, and bounded by explicit
    step/capture limits; predicates are dependency-free.
  - Expand the opt-in generated grammars and, where applicable, the default
    procedural JS/Python frontends for concrete high-value constructs (JS
    optional chaining/nullish/destructuring/default params; Python match/case
    structural subset + valid-context walrus; Go result lists/variadics/type
    assertions/type switch marker).
  - Fix the generated-JS selective item boundary split at destructuring
    pattern `}` rather than treating the explicit-semicolon item as finished.
  - Reject a Go function-literal/function-type GLR expansion that caused
    method-receiver parsing ambiguity and disabled session checkpoint reuse;
    defer it rather than weaken checkpoint contracts.
  - Keep generated frontends opt-in (`grammar-dev`), production defaults
    unchanged, and Gate C performance qualification OPEN under the existing
    stable-host protocol.
- **Consequences:** No core representation rewrite or duplicated language
  execution machinery is introduced. The query layer is reusable cross-language;
  frozen conformance/real-world suites now exercise M5 syntax and coverage.
  Remaining full-language/stdlib gaps and Go closure/generic gaps are explicit
  backlog items, not claims of complete Tree-sitter parity.

## ADR-018 — M7 scales to six qualified frontends via shared generated and JS/TS machinery

- **Status:** Accepted and **M7 COMPLETE** in the frozen six-language
  first-checkpoint scope (project-owner accepted 2026-12-22 after closeout
  audit; annotated tag `m7-six-language-checkpoint`; production defaults
  unchanged; M8 not opened).
- **Context:** The frozen M7 scope (`docs/M7-SCOPE.md`) required extending the
  qualified engine portfolio from JavaScript/Python/Go to six languages while
  also increasing practical coverage on the frozen M6 corpus. Full-language
  rewrites and duplicated execution machinery were out of scope.
- **Decision:**
  - Add opt-in generated Rust and C# frontends through a shared
    `frontends/simple_generated.rs` item/document/session/projection layer;
    keep their lexers, schemas, packages and item-cut markers explicit.
  - Qualify TypeScript through the existing shared JS/TS scanner/parser/spec
    core, applying shared parser/lexer fixes rather than forking a duplicate
    TypeScript grammar.
  - Add bounded JS/Python/Go grammar and recovery capabilities selected from
    frozen M6 diagnostics; retain deterministic LR subsets instead of an
    ambiguous broad GLR expansion.
  - Keep generated frontends behind `grammar-dev`, keep production defaults
    unchanged, and make no full-language/Tree-sitter-parity or performance
    claim.
- **Consequences:** The six-language checkpoint reuses generated-document,
  recovery, projection, session/checkpoint and JS/TS core paths while keeping
  language-specific syntax isolated. Rust/C# remain bounded subset frontends;
  remaining TypeScript recovered files, practical JS/Python/Go incompleteness,
  M5 Gate C/F2/F3 debt, and M8 performance work remain explicit open items.


## ADR-019 — M8–M12 scale the 11-language portfolio through shared packaging and mixed-region routing

- **Status:** Accepted and **M8–M12 COMPLETE** within the frozen bounded scale
  scope (2026-12-22; `docs/M8-M12-SCOPE.md`); production defaults unchanged and
  M5 Gate C/F2/F3 remain OPEN/NOT PASS.
- **Context:** The overnight scale mandate required scaling framework frontends
  without adding languages beyond the existing 11 and without weakening
  production contracts. M8 handoff identified package token-coverage gaps,
  duplicated declaration lexing and missing mixed-language region APIs.
- **Decision:**
  - Add generated C, C++ and Java subset frontends over existing package/
    generated-document machinery; share declaration lexing through
    `frontends/shared/decl_common.rs` and reject unbound syntax token kinds in package
    validation.
  - Add `engine::mixed` as the single layer for document regions, embedded
    parse results, source maps and routed queries; keep template markup/style
    syntax explicitly unsupported rather than claiming full parsing.
  - Add Vue/Svelte document frontends over a shared component lexer/parser and
    route embedded scripts through the existing JS/TS frontends.
  - Keep all new frontends behind `grammar-dev`, leave default feature surfaces
    unchanged, and map all 11 `Language` variants to registered frontends only
    when qualified.
- **Consequences:** The framework now exercises 11 languages through shared
  schema/package/document/session/recovery/projection infrastructure, with
  bounded subset completeness and explicit unsupported-region reporting.
  Full-language parity, performance promotion, M5 requalification and M13
  expansion remain deferred.


## ADR-020 — M13 bounded core evolution: H1 incremental tail-splice work avoidance

- **Status:** Accepted and **M13 COMPLETE** within the frozen bounded Core
  Improvement scope (project-owner accepted Gate A PASS in frozen scope
  2026-12-23 after finite closeout audit; annotated tag
  `m13-core-evolution-qualified`; `docs/M13-SCOPE.md`). M5 remains
  IMPLEMENTATION READY, Gate C OPEN / NOT PASS, F2/F3 OPEN; at the M13-A closeout, M14 had not opened.
- **Context:** M5 remediation evidence identified O(tokens) avoidable copying/
  shifting of tail tokens, checkpoints and state bytes during incremental
  lexical edits, even for zero-delta edits. M13 authorized one bounded core
  improvement experiment with evidence gates, without changing parser/tree/
  query/semantics contracts or production defaults.
- **Decision:**
  - Accept H1 in `src/engine/lex_incremental.rs`: bulk-copy unchanged tail
    tokens for zero-delta edits; bulk-copy the tail checkpoint state arena once
    and rebase each tail checkpoint `state_start` with checked relative/base
    arithmetic; retain the existing shifted path for non-zero-delta edits.
  - Keep Gate A acceptance tied to paired A/B evidence: >=15% median reduce on
    all three generated JS/Python/Go incremental workloads, no p95 or
    allocation-byte/peak increase, no fresh-parse regression >5%, and full
    correctness verification.
  - Record provenance accurately: one exploratory H1 diagnostic preceded the
    consolidated M13-SCOPE record; thresholds/acceptance were fixed before
    formal paired measurement and accept decision. Allocation accounting is not
    physical RSS.
  - Respect Mandatory Stop Policy after owner acceptance: no use of remaining
    experiment budget for further optimization/benchmark, no production-default
    or 12th-frontend change, no automatic M14.
- **Consequences:** Shared generated incremental edit latency improves 20–32%
  in paired probe evidence with no allocator/peak or fresh-parse regression;
  H1 does not resolve M5's JS/Go peak-memory Gate C blockers and is not a Gate
  C pass. Application integration gaps and recommended M14 priorities remain
  tracked in `docs/APPLICATION-INTEGRATION.md`; M5/F2/F3 stay open.

## ADR-021 — M14 application runtime composes existing language layers

**Status:** Accepted for the frozen M14 bounded scope (2026-12-23).

- Keep application APIs behind the opt-in `application` feature; add
  `application-serde` separately, with no default-feature or language-count
  change.
- Let `ApplicationRuntime` own application document identity/revision and
  active parser sessions. Use the existing incremental core for built-in
  JS/TypeScript/Python and the legacy range-only API for the other outline
  frontends; surface `OutlineOnly` and `Candidate` rather than inventing
  completion or semantic confidence.
- Reuse the existing JS/TS analysis layer through a revisioned pass-through
  adapter. Do not add another resolver or reinterpret unresolved facts.
- Keep the workspace index explicit-registration and in-memory. Store bounded
  declaration facts/candidate locations, not source, trees or sessions. Query
  names produce sorted candidates, never cross-file resolution.
- Use the existing mixed-document source maps for one-shot Vue/Svelte feedback
  helpers; do not imply incremental embedded-session reuse.
- Defer filesystem discovery/watchers, persistence, Pi integration, an LSP
  protocol and compiler semantics. The caller remains responsible for discovery
  and actual filesystem/symlink boundaries.

The full trade-offs, finite defaults, and evidence are in
[`M14-SCOPE.md`](M14-SCOPE.md) and
[`APPLICATION-INTEGRATION.md`](APPLICATION-INTEGRATION.md). **M14 is COMPLETE**
within the frozen technical scope. Two earlier probe runs on superseded
binaries are preserved and excluded from Gate E; the corrected final candidate
has one qualifying run after the closeout integrity fix. The measurement-
sequencing deviation remains disclosed. No unqualified process-compliance or
comparative LSP claim is made. M5 Gate C and F2/F3 remain OPEN / NOT PASS.
