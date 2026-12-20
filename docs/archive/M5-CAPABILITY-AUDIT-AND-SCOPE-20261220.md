# M5.0 Capability Audit and Frozen Scope (2026-12-20)

Status: M5.0 audit and finite execution scope. This document records the
evidence-based starting position for M5 relative to Tree-sitter, the frozen
capability priorities, acceptance evidence, and the finite research budget.
It is a baseline/scope record; implementation results are in
`docs/archive/M5-QUALIFICATION-REPORT-20261220.md`.

## 1. Identities inspected

- `code-outline` baseline commit:
  `981eba35ef63244b1c630e82837e1fd012793a43` (`main`, post-M4 core hardening;
  M4 tag `m4-generalized-framework`).
- Tree-sitter reference clone:
  `.cache/code-parser-20261215/phase12-20261217/tree-sitter-src`, commit
  `e1cd46a8f2b029821a8bbd049b56d436bf37ce37` (2026-12-15), language ABI
  versions 13–15.
- Representative grammar references from the local crate registry:
  - `tree-sitter-javascript 0.25.0`, git
    `44c892e0be055ac465d5eeddae6d3e194424e7de`;
  - `tree-sitter-python 0.25.0`, git
    `293fdc02038ee2bf0e2e206711b69c90ac0d413f`;
  - `tree-sitter-go 0.25.0`, git
    `1547678a9da59885853f5f5cc8a99cc203fa2e2c`.
- Source/design documents read before scoping: `AGENTS.md`,
  `docs/CORE-CONTRACTS.md`, `docs/ARCHITECTURE.md`, `docs/DEVELOPER-GUIDE.md`,
  `docs/QUALIFICATION.md`, `docs/PERFORMANCE-METHODOLOGY.md`,
  `docs/EXPERIMENTS.md`, `docs/EVIDENCE.md`, `docs/DECISIONS.md`,
  `docs/ROADMAP.md`, M4 closeout/core-hardening reports, and the archived
  Tree-sitter study. Source was checked directly for current capabilities in
  `src/engine/`, `src/engine/grammar/`, and
  `src/engine/frontends/{javascript,python,go}/`.

## 2. Capability matrix (baseline)

Status vocabulary: **S** supported, **P** partially supported, **M** missing,
**D** supported through a different mechanism, **N** not applicable,
**G** intentional non-goal, **U** unique code-outline capability.
Priority: **P0** essential for a practical replacement in the frozen scope,
**P1** important competitive usability, **P2** optional/long-term.

| Capability | Baseline status | Priority | Evidence / practical boundary |
| --- | --- | --- | --- |
| Grammar expressiveness | P | P0 | Declarative `.gr` sources with tokens, precedence, precedence overrides, contextual terminals, bounded GLR annotations, and `%node`/field bindings. No regex terminals, external scanners, dynamic precedence, inheritance, or lexer states. |
| Grammar validation/codegen | S | P0 | `src/engine/grammar/{parse,validate,lr,codegen}` builds canonical/LALR tables, validates reachability/conflicts/fields, emits pinned static tables and package metadata; freshness tested by `core_grammar_qualification`. |
| Lexical analysis / contextual tokenization | P | P0 | Lossless canonical JS scanner (regex-vs-division, templates, JSX opaque), Python layout/indentation/fstrings, Go ASI; contextual fallback terminals are grammar/package driven. No general external-scanner protocol. |
| LR/GLR parsing and ambiguity | P | P0 | Canonical LR(1), LALR(1), precedence conflict resolution, bounded GLR branches/forests. No Tree-sitter-style cost-ranked version selection/dynamic precedence repair. |
| Error recovery and incomplete source | P | P0 | Explicit `ParseStatus`, missing/error tokens, package insertion/sync recovery, lossless recovery, later-declaration reachability. Recovery quality is bounded and not cost-ranked like Tree-sitter. |
| Incremental parsing / edit reuse | S | P0 | Incremental lexing, top-level item reuse with explicit boundary safety, generated session checkpoints and fresh-parse parity; direct lexical checkpoint continuation for stateful lexers. |
| Structural representation / navigation | S | P0 | Immutable lossless `CoreTree`/green tree with node/token kinds, fields on nodes, spans, deterministic walk, schema validation, hash-consing/sharing contracts. Fields carried on tokens are not materialized as tree fields. |
| Structural query / match / capture | P | P0 | Typed `Pattern`/`SyntaxQuery` matched nodes/fields/tokens/captures; missing textual pattern syntax, predicates, quantifiers, alternation, explicit limits/ranges. |
| Included ranges / nested languages | S/P | P1 | `included_ranges`, physical/selected yield contracts, source maps, opaque regions, and nested JS template/Python layout adapters exist. No general injected-language registry/dynamic nested grammar protocol. |
| Projection / selective materialization | S | P0 | Surface/Outline plans with explicit cut contracts, opaque-region accounting, lossless projection and structural scanning. |
| Language package development | S | P1 | `.gr`/`.pkg` packages, static generated artifacts, validation, three opt-in generated languages, documented touchpoints. No public external plugin ABI (intentional trusted in-tree model). |
| Grammar generation/debugging/diagnostics | P | P1 | Deterministic codegen, conflict/validation diagnostics, provenance digests, freshness round-trip. No interactive conflict-trace/dot-graph UI or grammar test DSL parity. |
| Resource management | S | P0 | `ParseBudget`/`ParseLimits`, deterministic work counters, bounded recursion/GLR/query limits, source limits, allocation/retention accounting and stress tests. |
| Public integration capabilities | S | P1 | `Engine`, `Frontend`, `FrontendRegistry`, parse plans/requests, `IncrementalSession`, tree walk/query, schema/registry APIs. No binary ABI/stable external language loader (intentional non-goal). |
| Performance characteristics | P | P0 | Existing F2/F3 formal qualification remains OPEN; shared-host latency evidence inconclusive. Selective projection and deterministic accounting are architectural advantages, not a claimed Tree-sitter win. |
| Representative frontend depth | P | P0 | JS/Python procedural frontends plus generated JS/Python/Go subsets. Baseline generated gaps: JS destructuring/optional chaining/nullish; Python match/case + walrus; Go multi/named results, variadics, type assertions/type switches. |
| Real-world qualification harness | P | P1 | Existing real-world fixtures, language oracle tests, qualification coverage; M5 froze a 36-snippet conformance suite and 8-file real-world corpus plus complex/malformed/edit workloads. |
| Tree-sitter parity claims | N/P | P0 | Tree-sitter is an external reference, not a dependency. No full-language or competitive-performance claim is made by audit alone. |

Micro-aliases and small lexical variants are intentionally not counted as
separate capabilities. Where code-outline uses a different mechanism (for
example explicit parse statuses/budgets and lossless projection contracts
instead of Tree-sitter's ABI/stack layout), parity is judged by observable
capability behavior, not implementation shape.

## 3. Confirmed gaps selected for M5

Concrete baseline probes established these gaps before implementation:

1. **No textual structural query language.** The engine could only construct
   typed Rust `Pattern` values; common query use cases (named patterns, fields,
   wildcards, captures, alternation, quantifiers, predicates, ranges, bounded
   work) were unavailable.
2. **Generated JS grammar rejected real-world modern constructs.**
   `tests/fixtures/real_world/javascript_gap.js` parsed `Recovered` with
   diagnostics because `?.`, `??`, and object/array destructuring patterns were
   not mapped/parsed. The default procedural JS parser already handled most of
   this syntax.
3. **Generated Python grammar rejected valid match/case and walrus syntax.**
   A match/structural-pattern fixture parsed `Recovered`; `:=` was not mapped.
   The default procedural Python parser handled match and parenthesized walrus,
   but over-accepted a standalone invalid `total := ...` statement.
4. **Generated Go grammar lacked common declaration/postfix forms.**
   Multiple/named result lists, variadic parameters, type assertions, and
   `.(type)` type switches were absent. A closure/function-literal expansion was
   prototyped and rejected because its GLR ambiguity disabled existing session
   checkpoint reuse for method items (see report/experiments).
5. **Incremental reuse boundary split destructuring declarations.** After JS
   destructuring support was added, an edit earlier in a file reparsed the
   destructuring item through the selective item path and split
   `const {name} = value;` at the pattern `}`; fresh parsing was complete but
   incremental parsing recovered. This was confirmed against the task's
   fresh/incremental equivalence contract and fixed at the boundary scanner.
6. **No frozen M5 qualification corpus/harness.** Existing tests covered
   supported/gap fixtures, but not a unified M5 conformance + real-world +
   recovery + projection + query suite across all three representative
   languages with explicit acceptance thresholds.

## 4. Frozen M5 scope and acceptance criteria

The scope is bounded to the existing trusted in-tree architecture and the
three representative frontends; it is **not** a full-language parity claim.

### P0 (100% required)

| P0 item | Frozen acceptance criteria |
| --- | --- |
| P0-1 Grammar/package validation + deterministic codegen | Checked-in tables regenerated by `grammar_codegen`; freshness, round-trip, reachability/coverage and adversarial package validation tests PASS. |
| P0-2 Lossless lexical/contextual streams | Existing JS/Python/Go lexical contracts preserved; new tokens mapped without fallback loss; lossless token partition and schema checks PASS. |
| P0-3 LR/GLR + ambiguity contracts | Existing canonical/LALR/GLR tests PASS; no new unresolved conflict; conflict resolution/precedence contracts unchanged. |
| P0-4 Recovery/incomplete source | Known malformed JS/Python/Go inputs remain lossless/explicit (never silently Complete), with diagnostics and bounded recovery; known unsupported fixtures remain explicit. |
| P0-5 Incremental editing/state reuse | Fresh/incremental structural equivalence on required M5 fixtures and existing session suites; no fallback regression; JS boundary split bug fixed and regression-tested. |
| P0-6 Structural representation/schema/projection | All required fixtures validate lossless and schema in FullSyntax/Surface/Outline, with projection cuts and lossless yield. |
| P0-7 Structural query capability | New textual S-expression query compiles against `LanguageSpec` and supports named node/token patterns, field prefixes, wildcards, string token matches, captures, alternation, quantifiers, predicates (`eq`, `not-eq`, `starts-with`, `ends-with`, `contains`, `not-contains`, `any-of`), ranges and deterministic step/capture limits; diagnostics/budget tests PASS; cross-language queries PASS. |
| P0-8 Representative JS/Python/Go depth | JS: optional chaining/call/subscript, nullish coalescing/assignment, object/array destructuring (nested/default/rest) and pattern/default parameters. Python: match/case structural sequence/mapping/OR/literal/wildcard patterns and walrus in valid expression contexts. Go: multiple/named result lists, variadic parameters, type assertions and type-switch syntax. All qualified on frozen conformance + real-world corpus. |
| P0-9 Resource bounds | Query step/capture limits and existing parse/GLR/recovery budgets remain effective; no unbounded matcher path or new allocation contract regression. |

### P1 (at least 90% required; 10 grouped items)

| P1 item | Status target / acceptance |
| --- | --- |
| P1-1 Textual query predicates/ranges/limits | Required (part of P0-7 implementation) with negative diagnostics. |
| P1-2 Cross-language shared query verification | Required over JS/Python/Go qualified fixtures. |
| P1-3 Real-world qualification corpus | Frozen corpus manifest, licenses/hashes, 100% acceptance in test; broader probes recorded honestly. |
| P1-4 Complex/incremental/recovery qualification | Required tested workloads for all three frontends. |
| P1-5 Default procedural JS/Python parity | Expanded constructs verified on default frontends; remaining JS template opaque gap recorded. |
| P1-6 Grammar qualification coverage | New productions/tokens exercised by updated corpus; coverage test PASS. |
| P1-7 Public session/query integration | `DocumentSnapshot::query_text`/`IncrementalSession::query_text` available and tested. |
| P1-8 Go closure/function-literal + generic depth | Deferred/partial: function literals/function types not enabled because the bounded GLR ambiguity regressed checkpoint reuse; documented as remaining gap. |
| P1-9 Performance comparator/measurement readiness | Measurement plan/methodology preserved; formal comparison blocked by unstable shared host/F2-F3 OPEN. |
| P1-10 Documentation/evidence reconciliation | Audit, report, canonical docs, receipts and verification command record updated. |

This gives 9/10 grouped P1 items complete (90%) if verification completes
cleanly; P1-8 remains explicitly deferred rather than silently counted.

### P2 (non-blocking)

- Additional languages beyond JS/Python/Go.
- JSX/TypeScript full grammar and generated support (remains an explicit gap).
- Full Python/Go language grammars and broad stdlib acceptance.
- External plugin ABI, sandboxing, or hostile-package isolation (intentional
  non-goal under trusted in-tree model).
- Interactive grammar visualizer/dot conflict tracing, mutation-fuzzing
  campaign, and full backend performance campaign.
- Structural descriptor reuse/chunked sequence snapshot and nested adapter
  unification (existing deferred items).

## 5. Acceptance oracles and measurement plan

- **Grammar conformance oracle:** frozen 36-snippet suite (12 per JS/Python/Go)
  in `tests/m5_qualification.rs`, asserting Complete status, zero diagnostics,
  lossless yield, schema validity, and Full/Surface/Outline success.
- **Real-world oracle:** frozen 8-file corpus under
  `tests/fixtures/m5/real_world/` with source/license manifest and SHA-256
  record in the receipt bundle; generated frontends and default JS/Python
  frontends must be 100% Complete/lossless/schema-valid (threshold >=99%).
- **Independent language semantics:** existing Python `ast` and Go `go/parser`
  oracle tests remain the independent-oracle mechanism; M5 does not replace
  them with parser self-agreement. External oracle commands are run/recorded
  in the qualification receipt when available.
- **Incremental contract:** each edit must produce `Complete`, zero
  diagnostics, structural equality with fresh parse of the new source, lossless
  and schema-valid tree, and no unexpected fallback.
- **Recovery contract:** malformed and known-gap inputs must be lossless and
  either non-Complete or carry diagnostics; later declarations remain
  reachable/observable where applicable.
- **Resource contract:** query limits must return `QueryError::LimitExceeded`;
  parse budgets/GLR limits and existing stress/accounting tests remain PASS.
- **Competitive performance:** follows
  `docs/PERFORMANCE-METHODOLOGY.md`; requires a qualified stable host and the
  predeclared F2/F3 protocol. Shared-host exploratory timings are not gate
  evidence. Gate C remains unverified while the environment blocker exists.

## 6. Frozen research budget and stop rule

Budget for M5:

- **Work packages:** 8 maximum (audit/freeze; shared query; JS depth; Python
  depth; Go depth; qualification corpus/harness; verification/evidence/docs;
  performance qualification). No automatic renewal.
- **Optimization hypotheses:** at most 2 implementation experiments per
  hypothesis, and only within remaining work packages. M5 does not reopen
  broad representation/performance optimization campaigns.
- **Scope changes:** none for interesting but non-blocking capabilities; P2
  items stay deferred unless a mandatory gate requires one.
- **Stop:** when all mandatory gates that can be evaluated pass, stop
  implementation, run final audit/verification, reconcile docs/evidence, and
  close. If a mandatory gate is blocked by environment, report implementation
  readiness and the external blocker separately; do not assume the gate passed.
