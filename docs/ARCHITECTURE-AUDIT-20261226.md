# Architecture Vision Audit and System-Wide Research Direction (2026-12-26)

**Status:** dated implementation audit and research-direction record.
Non-normative: canonical guidance remains [PRODUCT.md](../PRODUCT.md),
[DESIGN.md](../DESIGN.md), [ARCHITECTURE.md](../ARCHITECTURE.md) and
[AGENTS.md](../AGENTS.md). This audit records what source and existing evidence
show, what remains unknown, and where investigation should go next. It does not
start an implementation campaign, change product scope/numerical gates/
correctness contracts, rewrite historical receipts, or alter qualification
verdicts. **M32 remains OPEN; M5 Gate C/F2/F3 and historical verdicts remain
unchanged.**

**Audit scope:** current source at `f9f7551` (implementation `a5cb006`),
including `src/engine/`, `src/analysis/`, `src/application/`, legacy outline
modules, `integrations/pi*`, `grammars/`, `experiments/`, `tools/`, and the
existing qualification/evidence records. This is a documentation/source audit
only; no runtime suite was rerun for this record.

**Owner-approved vision:** [ARCHITECTURE.md](../ARCHITECTURE.md) §0 records the
22 technical directions approved 2026-12-26 and §5 records cross-cutting
invariants T1–T10. Those are technical directions and constraints, not new
numerical gates or a prescribed subsystem inventory. Representation, algorithms,
materialization and grammar specialization remain open research frontiers.

## 1. Implementation facts (source-verifiable)

### 1.1 Language foundation and parsing

- The crate contains two coexisting layers: legacy range-only outline/facts
  scanners (`src/{c,cpp,csharp,go,java,python}/`, `src/rust.rs`,
  `src/frontends/js_ts/outline/`, `src/component/`, `src/outline.rs`) and the
  core engine (`src/engine/`) with lossless lexing, immutable `CoreTree`,
  schemas/plans, queries/facts, incremental sessions, recovery and projection.
  An additional legacy deep JS/TS analysis parser exists under
  `src/analysis/js_deep/` (`analysis` feature).
- The default engine registry exposes **13 entries for 11 product languages**
  (`src/engine/registry.rs`): JS/TS/Python have procedural default frontends;
  JS and Python also have separate generated LALR frontends under
  `grammar-dev`; Rust/C/C++/Java/C#/Go have legacy outline defaults plus bounded
  generated frontends under `grammar-dev`; Vue/Svelte component frontends are
  under `grammar-dev`. TypeScript has no generated grammar and reuses the JS
  parser with a TypeScript token surface.
- Parsing is declarative-first at the grammar layer (`grammars/*.gr`,
  `*.pkg` + codegen), combined with procedural JS/TS/Python frontends and
  scanner/frontend adapters. Language knowledge is distributed across grammar
  productions, package manifests, generated bindings/tables, lexers/scanners,
  frontend adapters, recovery/projection hooks and legacy scanners.
- LR/GLR is the current baseline. Canonical reference LR/GLR is semantic truth;
  optimized/fused/compact variants fall back to it. The M32 Gate F audit records
  that the canonical LR(1) model table exceeds the compact 12-bit state
  capacity (6,147 states vs 4,096) and uses exact-reference fallback; LALR
  production tables remain supported. The expanded canonical LR(1) debug build
  is expensive (one isolated run was stopped after 10 minutes before the final
  rerun).
- `src/engine/grammar/generated_tables.rs` is one ~117.6k-line generated
  monolith shared by all generated frontends; regenerating one grammar rewrites
  all packages (M32 Gate F audit).
- `ParsePlan` currently has `FullSyntax`, `Surface` and `Outline`. Full-syntax
  results use the universal immutable lossless `CoreTree`; surface/outline use
  projection cuts. `engine::mixed` extracts component regions, routes embedded
  JS/TS and source-maps queries. Vue/Svelte now share a parsed template-markup
  parser; style bodies remain explicit opaque regions (M32 Gate F audit).
- Error recovery is schema/sync-set driven, bounded and progress-guaranteed with
  lossless error/missing structure and `Recovered`/`Partial` statuses. The M32
  audit records a prior Go coverage-vs-structure tension: permissive token-group
  grammar rules passed valid coverage but lost structured Go nodes; a structured
  grammar restored structure but dropped valid coverage. Late M32 work moved Go
  to structured canonical LR(1) with contextual brace terminals; full formal
  error-recovery quality remains unmeasured.

### 1.2 Execution, reuse and intelligence

- Incremental syntax reuses validated regions/checkpoints with lexical damage
  expansion, relex convergence, reuse descriptors and structural-equivalence
  tests against fresh parsing; uncertainty widens or falls back to full parse.
  Syntax equivalence does not imply semantic equivalence.
- No globally stable node identity is required: snapshots are revision-bound and
  node identity is revision-relative. Relationship/workspace facts carry
  revision/fingerprint checks and return lexical candidates with explicit
  uncertainty.
- Application runtime (`src/application/`) is request-driven, in-memory and
  bounded: `ApplicationRuntime` holds bounded active documents/sessions;
  `WorkspaceIndex` stores compact declaration candidates for explicitly
  registered paths; `RelationshipWorkspace`/`RelationshipIndex` and live checks
  compute conservative lexical relationship candidates/checks. No filesystem
  crawl/watch, persistent DB, background worker, shared daemon, LSP provider
  layer or semantic type resolver exists.
- Helper `--scale` sync overlaps applied/structural/relationship update stages
  with one scoped thread grouping (`integrations/pi-helper/src/service.rs`);
  there is no general parallel engine or adaptive parallel scheduler.
- The Pi helper is per-session/per-project JSONL over stdio, closed on session
  switch/shutdown. No shared runtime service, version negotiation/lifecycle for
  multiple clients, official Neovim adapter, config file, persistent cache,
  telemetry or package auto-download exists.

### 1.3 Representation, storage and cost accounting

- The universal lossless representation is full-tree `GreenNode`/`CoreTree`
  with inline-first trivia, parent-free immutable nodes and projection/event
  sinks for outline/facts. `grammar/semantics` also contains a non-production
  `SemanticTree`/F3 qualification spike; `grammar::research` hides non-canonical
  execution variants. No production alternate intermediate representation or
  selective-materialization engine is implemented beyond plans, projection cuts,
  event sinks, facts extraction and compact application indexes.
- `ParseBudget`/`WorkCounters` account for parser work (tokens, nodes, steps,
  stack/depth, GLR branches, diagnostics, speculative/recovery work, etc.);
  `ParseLimits`/`RuntimeLimits`/`IndexLimits`/`RelationshipLimits`/`CheckLimits`
  expose explicit limits; cooperative cancellation uses `CancelToken` and
  committed state is preserved on cancellation/failure. Emergency safety limits
  exist. There is no first-class runtime API reporting measured wall time,
  physical RSS/PSS, retained-versus-dead memory or per-stage costs; existing
  cost evidence comes from benchmark probes, helper stats fields and external
  measurement records.
- Workspace/relationship/check limits are fixed and explicit (for example
  workspace index defaults: 256 files, 1 MiB/file, 50,000 declarations,
  16 MiB estimated logical bytes; application defaults: 8 documents, 4 MiB
  live source). Reported 50k scale memory is helper/engine process HWM plus
  logical index accounting, not a full working-set/materialization model.

### 1.4 Extensibility, packages and research assets

- In-tree `grammars/*.gr` + `*.pkg` manifests are authoritative; codegen emits
  static built-in artifacts into the library. `FrontendRegistry` accepts custom
  `&'static dyn Frontend` with validated specs, and the library is embeddable,
  but there is no out-of-tree package distribution/loading format, versioned
  public package ABI, package isolation beyond validation, or independent
  package test/distribution toolchain.
- `grammar-dev` gates generated frontends, qualification harnesses and hidden
  research APIs; default `outline` keeps procedural JS/TS/Python and legacy
  outline paths. `experiments/` contains frozen non-production assets
  (`independent_frontend`, `e1_direct_codegen`). The repository also has a
  `spike/unify-js` branch, not part of current source.

## 2. Measured evidence already in the repository (not rerun here)

Use the owning records; this section only distinguishes measured evidence from
hypotheses and non-measurements.

- **M31 (audited checkpoint):** mandatory gates recorded PASS, including
  full-synchronous helper sync on 5 MiB document p95 47.69 ms and 50k workspace
  peak/HWM ≤128 MiB (helper 122.63 MiB, application index 113.94 MiB);
  stretch targets unmet (≤64 MiB, ≤15 ms). M32 final-source remeasurement and
  noisy-host caveats are recorded separately in the M31/M32 matrices; do not
  merge them into a new PASS.
- **M30 comparative/evidence record:** JS/Python/Go matched full-parse and
  incremental ratios vs pinned Tree-sitter recorded in
  [PRODUCT-0.1-GAP-MATRIX.md](PRODUCT-0.1-GAP-MATRIX.md); peak memory,
  structural query latency, error-recovery quality and 8 other languages remain
  NOT MEASURED. M30 148-file corpus lossless/schema 148/148; formal L2–L4,
  L5a and Pi product qualification remain NOT MEASURED/unqualified.
- **M32 (OPEN):** Gate B frozen valid corpus shows high coverage
  (108/108 valid lossless/schema/incremental in the pilot) but formal error
  recovery/Gate B remains incomplete; Gate C/D pilots are partial (for example
  cross-file affected-location pilot 66.7% with Java 0/32), not formal gates;
  Gate E not measured; Gate F consolidation audit is NOT PASS due to residual
  duplication/debt; Gate G cannot pass while preceding gates are open.
- Historical M5 Gate C/F2/F3 OPEN/NOT PASS verdicts, M30 Pi-baseline non-claims,
  M16 partial history and all archived qualification receipts remain intact.

## 3. Architectural limitations and consequential problems

These are source/evidence-backed architectural problems with cross-layer
implications; they are not claims about missing numerical gates.

1. **Fragmented language foundation and duplicated parsing stacks.**
   Legacy outline scanners, legacy deep JS/TS analysis parser, procedural
   JS/TS/Python engine frontends, generated subset frontends, and generated
   bindings/adapters encode overlapping language knowledge and recovery/
   projection behavior. JS/TS/Python maintain dual legacy/generated stacks
   (Python with distinct indentation/f-string implementations; TS with no
   generated grammar). Cross-layer effects: recovery/projection parity,
   incremental reuse/checkpoints, query/fact behavior, correctness drift,
   consolidation cost, and package extensibility all depend on this split.
   This is real debt already recorded in ADR-010 and M32 Gate F.
2. **Grammar/representation concentration and parsing-algorithm baseline.**
   A single generated table monolith couples regeneration and artifact size;
   canonical LR(1) state growth hits compact table limits on the expanded JS
   grammar; Go demonstrated coverage-vs-structure/recovery tension under
   current grammar mechanisms; LR/GLR is the only production algorithm family.
   Cross-layer effects: grammar compilation/runtime representation, error
   recovery precision, load/init cost, package isolation, and the ability to
   research alternative parsing algorithms or grammar specialization.
3. **Full-tree materialization is still the main full-syntax representation.**
   `CoreTree` and projection-based plans exist, but there is no implemented
   selective-materialization mechanism for intelligence/working-set requests
   beyond plans, cuts, events, facts extraction and indexes. Every full-syntax
   consumer pays for the canonical tree even when only facts/relationships are
   needed. Cross-layer effects: memory/latency for workspace/working-set
   workloads, the storage-versus-recomputation trade-off, and the ability to
   merge/remove intermediate representations after experiments.
4. **Relationship/workspace intelligence is recomputation-heavy and not
   working-set-centric.** Workspace and relationship indexes store compact
   lexical facts for explicitly registered files, while active/open/relevant
   dependency selection, compact metadata for the remaining workspace,
   dependency-aware relinking and semantic continuity across edits are not
   explicit mechanisms. Helper scale sync still runs outline, structural delta
   and relationship update as a synchronous pipeline with coarse bounds and
   skip rules. Cross-layer effects: 50k resource pressure, incremental/edits
   cost, recall/precision (especially cross-file), and adaptive computation.
   Full-file recomputation is a valid baseline, but the trade-off has not been
   systematically mapped.
5. **Resource costs are only partially observable at runtime.** Work counters and
   limits are transparent, and measurements exist in reports/tools, but runtime
   APIs do not expose measured time/physical memory/retained-versus-dead bytes/
   per-stage costs uniformly. Without this, adaptive budgeting, parallel
   decisions, and working-set policy risk being speculative. Cross-layer
   effects: budget/accounting, cancellation/reclamation, cache/persistence,
   multi-client runtime, and honest UX reporting.
6. **Provider/runtime/integration surface is narrow.** The Pi helper is a
   per-session process with direct engine selection; native default plus
   configurable ordered LSP/native providers with capability-aware fallback,
   shared long-lived runtime/lifecycle/versioning, config/cache UX and Neovim
   coexistence are unimplemented targets. Cross-layer effects: integration
   duplication, lifecycle/memory isolation, fallback correctness, capability
   negotiation, and product-level UX; implementation should not be prescribed
   before research into actual workloads and benefits.
7. **Package extensibility is in-tree only.** Grammar/package validation and
   codegen boundaries are real, but adding/distributing a language still means
   built-in static generation and source-tree integration; there is no
   out-of-tree package path or versioned contract. Cross-layer effects:
   codegen/table ownership, cold init/trust boundaries, ABI/versioning,
   independent testing/distribution, and the risk of experimental backends
   accumulating in production.
8. **Error tolerance and adversarial/combinatorial costs need whole-system
   evidence.** Recovery is bounded and lossless locally, and adversarial/
   complexity tests exist, but formal error-recovery quality, large-grammar
   ambiguity/branch behavior, malformed-input adversarial coverage and
   incremental-vs-fresh semantic equivalence are not measured globally. Cross-
   layer effects: grammar design, parser algorithm/table limits, recovery
   diagnostics, query/fact trust, and progressive/partial results.

## 4. Hypotheses (explicitly unproven, for investigation)

Do not treat these as decisions or promises:

- **H1 (language foundation):** A canonical language-package foundation with
  shared scanner/grammar/recovery/projection machinery and justified specialized
  extensions could reduce dual-stack drift and recovery/projection divergence;
  evidence must show equal/better correctness, incremental parity and
  performance across at least three structurally different languages.
- **H2 (grammar/algorithm):** Grammar compilation/specialization or an
  alternative parsing algorithm (beyond current LR/GLR baseline) could improve
  ambiguity/error-recovery/state-size trade-offs or startup/table footprint, but
  may increase complexity or regress latency; comparative workloads are needed.
- **H3 (representations):** Workload-oriented intermediate representations
  (selective materialization, compact facts, projected/event-centric views) may
  reduce memory and latency for intelligence/working-set workloads relative to
  mandatory full-tree construction; lossless/query/incremental contracts and
  equivalence must be preserved, and some representations may be simpler to
  merge or remove rather than retain.
- **H4 (working set):** Prioritizing current/open/agent-active files plus
  relevant dependencies, with compact metadata for the rest of the workspace,
  could improve resource/latency behavior at 50k+ scale and multi-client
  sharing; it may not beat simple bounded indexes for small workspaces and could
  hurt cross-file recall if discovery/uncertainty is mishandled.
- **H5 (cost observability):** First-class measured-versus-logical cost
  accounting during research could make adaptive budgeting, selective
  parallelism and storage/recomputation choices evidence-based, at the risk of
  measurement overhead or misleading attribution if boundaries are unclear.
- **H6 (extensibility/runtime):** Package-first distribution with independent
  validation/testing and a shared long-lived runtime/provider layer could
  reduce integration duplication and language onboarding cost, but ABI/
  versioning/lifecycle complexity may outweigh benefits before real integration
  demand exists; Neovim coexistence remains open.

## 5. Proposed system-wide research directions

Problem-driven and cross-layer; no solution is prescribed before investigation.

1. **Language foundation and consolidation map.** Inventory all language
   knowledge/execution variants across legacy, procedural, generated, analysis
   and component paths; identify true duplication versus justified
   specialization; evaluate candidate ownership/boundary changes (including
   package/manifest/scanner/grammar/recovery/projection boundaries) against
   correctness, extensibility, regression and resource evidence. Preserve
   architecture guardrails/contracts while allowing research to challenge
   module and ownership boundaries.
2. **Grammar correctness, recovery and parsing-algorithm frontier.** Establish
   whole-source error-recovery and ambiguity evidence, then investigate grammar
   compilation, GLR/ambiguity handling, table/state representations,
   specialization and alternative parsing algorithms where they address real
   language requirements. Include adversarial/large-grammar behavior and
   grammar-development cost; do not assume LR/GLR is permanent.
3. **Selective intermediate representations and materialization.** Experiment
   with simple baselines for selective execution/materialization, compact facts
   and workload-oriented representations; compare storage versus recomputation,
   lossless/query/incremental equivalence, memory/reclamation and complexity.
   Explicitly decide which representations to improve, merge or remove rather
   than accumulating them.
4. **Working-set-centric intelligence and progressive discovery.** Model
   active/open/dependency-relevant sets plus compact metadata for the rest of
   the workspace; investigate dependency-aware invalidation, reuse and relinking
   of affected relationships with revision consistency and semantic continuity;
   test progressive discovery without false completeness and measure cross-file
   recall/precision, scale and churn reclamation.
5. **Computation accounting and adaptive resource policy.** Make actual costs
   visible during research (work counters plus measured time/memory/retention
   where meaningful), attribute duplication/fallbacks, and evaluate minimal
   adaptive computation and selective parallelism only when measured benefits
   exist; retain emergency safety limits and cancellation/failure-safe
   publication.
6. **Extensibility, providers and shared runtime research.** Investigate
   package-first onboarding/distribution/versioning and independent package
   validation; investigate native-default ordered LSP/native provider fallback
   and shared-runtime lifecycle/isolation for official long-lived integrations,
   including Neovim coexistence. Validate against real workloads before adding
   infrastructure; avoid speculative infrastructure and experimental backends in
   production.
7. **Cross-cutting correctness/robustness evidence.** Ensure every direction
   above preserves T1–T10: unjustified duplicate computation, dependency-aware
   invalidation, incremental/fresh equivalence, transparent accounting, revision
   consistency, cancellation/failure-safe publication, physical reclamation
   under churn, explicit fallback, adversarial robustness and recorded
   evidence-based decisions. Use research branches for long-lived exploration
   and consolidate deliberately; formal gates verify results but do not choose
   the research strategy.

## 6. Reconciliation actions in this record

- Added owner-approved 22 technical directions and T1–T10 invariants to
  `ARCHITECTURE.md` §0/§5, updated current checkpoint/language-routing facts
  (M32 state, shared Vue/Svelte template, Go structured LR(1), generated table
  coupling).
- Updated `PRODUCT.md` to reflect the native-first/extensible/lightweight
  framework direction and replace gate-driven research/stopping wording with
  problem-driven system-wide research; product scope, numerical gates,
  historical verdicts and M32 OPEN remain unchanged.
- Updated `DESIGN.md` for selective execution/composable regions direction,
  working-set/progressive-discovery direction, compact facts/representation
  caveats, resource-cost observability direction, provider/LSP/Neovim target
  boundaries and current Vue/Svelte capability notes.
- Updated `AGENTS.md` research/qualification process for problem-driven
  system-wide research, gates-as-verification role, long-lived research
  branches/consolidation, one-heavy-workload default, evidence-based decisions
  and T1–T10 preservation while keeping qualification gate tracking intact.
- Added this audit record and linked it from the documentation map. No code,
  tests, corpora, receipts, gates or historical campaign verdicts were changed.
  M32 remains OPEN/NOT PASS.
