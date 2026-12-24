# code-outline

A Rust 2024 library for lossless source parsing, syntax indexing, and framework
experiments. Its production surface is primarily a range-based outline parser;
the stabilized M3 core adds an independent lossless parser engine with immutable
syntax trees, persistent incremental sessions, projections, recovery, and
derived execution accelerations. M4 (commit `6ea9bd301dc87da1c6b6a8fefa1c67f4d971b9a0`,
annotated tag `m4-generalized-framework`) adds declarative language-package
artifacts, shared generated-frontend token mapping and artifact assembly, a
third opt-in generated language subset (Go), stateful checkpoint continuation
from resumed parses, static grammar metadata for generated artifact
initialization, and audited retained-accounting and allocation fixes across the
three generated languages. The post-M4 core-hardening audit adds stricter
package/recovery validation, generated-spec validation at artifact construction,
and adversarial package/checkpoint tests without locking core evolution.

M5 (working-tree increment; no new milestone tag or production-default change)
adds a bounded textual structural query language, expands the representative
JavaScript/Python/Go subsets (JS destructuring/optional chaining/nullish;
Python match/case+walrus; Go result lists/variadics/type assertions), fixes an
incremental JS boundary split, and freezes a 36-snippet conformance suite plus
an 8-file licensed real-world corpus. Gate C competitive performance qualification remains **OPEN / NOT PASS** after
one valid stable-host batch and the final bounded remediation; M5 is
**IMPLEMENTATION READY**, not COMPLETE. Go-generated incremental median/p95
and generated-JS plus Go peak-memory deltas still miss frozen thresholds. The
remediation report is linked below; no M5 completion tag or production-default
change was made. M6 is **COMPLETE** within its frozen bounded coverage/reuse acceptance scope
(11/60 FullSyntax Complete; project-owner accepted 2026-12-22, annotated tag
`m6-coverage-reuse-qualified`). The M7 first checkpoint
(`docs/M7-SCOPE.md`) is **COMPLETE** within its frozen six-language acceptance
scope (project-owner accepted 2026-12-22 after finite closeout audit; annotated
tag `m7-six-language-checkpoint`): Rust and C# have opt-in generated engine
frontends, TypeScript is qualified through the shared JS/TS procedural engine
path, and the M6 practical corpus moves to 15/60 FullSyntax Complete (JS 9,
Python 2, Go 4) with no regressions. Five generated frontends (JavaScript,
Python, Go, Rust, C#) are distinct from the shared procedural TypeScript
frontend. M8–M12 are **COMPLETE within the frozen bounded scale scope**
(`docs/M8-M12-SCOPE.md`): the portfolio remains 11 languages (adding C, C++,
Java, Vue, Svelte), mixed-language component routing/source mapping is in
`engine::mixed`, and generated package validation/shared declaration lexing are
hardened. No full-language/Tree-sitter-parity or performance claim is made.
M13-A is **COMPLETE within its bounded Core Improvement scope**
(`docs/M13-SCOPE.md`; project-owner accepted 2026-12-23; annotated tag
`m13-core-evolution-qualified`): H1 removes avoidable incremental lexical
tail-splice work (paired incremental edit median ratios 0.761 JS-generated,
0.795 Python-generated, 0.675 Go-generated; allocation bytes/peak and fresh-parse
parity unchanged). Those are counting-allocator/wall-clock probe results, not
physical RSS and not a formal Gate C PASS. M5 remains **IMPLEMENTATION READY**,
Gate C **OPEN / NOT PASS**, and F2/F3 **OPEN**; production defaults are
unchanged at M13 closeout; M14 is **COMPLETE within its frozen bounded
application-runtime/workspace scope** (`docs/M14-SCOPE.md`; annotated tag
`m14-workspace-intelligence`). Two earlier probes on superseded binaries are
preserved and excluded; exactly one post-correction run qualifies the final
candidate. The sequencing deviation remains disclosed; no unqualified process
compliance is claimed. M5 Gate C/F2/F3 remain open. M13-B is **TECHNICALLY QUALIFIED — ACCEPTED
WITH OWNER-APPROVED SCOPE EXCEPTION** (H3 checkpoint representation, H4 Go
function-literal pressure case, H5 grammar-conflict diagnostics). The frozen
H4 implementation limit and ambiguous classification of two compile-only
sketches remain documented; campaign-level budget compliance is not claimed.
The consolidated findings and evidence are in
[`docs/M13-B-SCOPE.md`](docs/M13-B-SCOPE.md). The annotated milestone tag is
`m13b-architectural-evolution`.

**Current Pi integration status:** M15 is **COMPLETE within the frozen bounded
scope**: the opt-in extension/helper passed its real-Pi, stale-edit, frozen
workspace, resource, regression and documentation gates. M16 is **PARTIAL**:
Tasks 2–4 passed, but the one matched Task 1 comparison missed its token and
task-success gates; the memory-targeted workflow was unavailable. The qualified
M15 closeout is committed and pushed under annotated tag `m15-pi-integration`;
M16 has no completion tag. M16-B interface correction (focused context, allowlisted compact rendering, explicit outline, native-tool augmentation, feedback economy) is recorded in [`docs/M16B-INTERFACE-CORRECTION.md`](docs/M16B-INTERFACE-CORRECTION.md); its deterministic interface gates passed and the one prospective corrected-protocol pair still failed the token gate, so M16 remains PARTIAL and M16-B awaits owner disposition. M16-C interaction architecture (one intent-oriented `code_outline` tool, automatic stale reconcile, R1–R8 dispositions, 11-cell prospective suite) is in [`docs/M16C-INTERACTION-ARCHITECTURE.md`](docs/M16C-INTERACTION-ARCHITECTURE.md): deterministic gates passed, Task A prospective pair met the 20% token-reduction and success targets (30.3% reduction, correct answer), M16 remains PARTIAL due to unavailable Pi Lens/memory qualification and single-pair limits; M16-C changes remain uncommitted. See [`docs/M15-M16-SCOPE.md`](docs/M15-M16-SCOPE.md)
for exact results and limitations; M14's measurement-sequencing deviation
remains disclosed without an unqualified process-compliance claim.

**Current source state:** M3 remains the earlier release baseline
(`m3-stabilized-framework` pointing to
`cd13f40d7be22c52e44bc34a3bd9be775abeaef5`); M4 is committed, tagged, and pushed
(`m4-generalized-framework` pointing to
`6ea9bd301dc87da1c6b6a8fefa1c67f4d971b9a0`). The post-M4 hardening audit and M5 implementation increment are on `main` after
M4 (no new milestone tag or production-default change). M4 closeout evidence is summarized in
[`docs/archive/M4-CLOSEOUT-20261220.md`](docs/archive/M4-CLOSEOUT-20261220.md);
extension-surface boundaries and verification findings are in
[`docs/archive/CORE-HARDENING-20261220.md`](docs/archive/CORE-HARDENING-20261220.md).
M5 scope/audit is in
[`docs/archive/M5-CAPABILITY-AUDIT-AND-SCOPE-20261220.md`](docs/archive/M5-CAPABILITY-AUDIT-AND-SCOPE-20261220.md)
and its qualification results are in
[`docs/archive/M5-QUALIFICATION-REPORT-20261220.md`](docs/archive/M5-QUALIFICATION-REPORT-20261220.md).
The final Gate C remediation result is in
[`docs/archive/M5-GATE-C-REMEDIATION-20261222.md`](docs/archive/M5-GATE-C-REMEDIATION-20261222.md);
M6/M7 scopes, results, and acceptance gates are in `docs/ROADMAP.md` and `docs/M7-SCOPE.md`; M8–M12 scope/gates/results are in `docs/M8-M12-SCOPE.md`; M13-A scope/closeout is in `docs/M13-SCOPE.md` (annotated tag `m13-core-evolution-qualified`); the M13-B technically qualified closeout and owner-approved H4 scope exception are in `docs/M13-B-SCOPE.md` (tag `m13b-architectural-evolution`). M14 application APIs and boundaries are in `docs/APPLICATION-INTEGRATION.md`; its frozen scope and gate results are in `docs/M14-SCOPE.md`. The opt-in Pi adapter guide is `docs/PI-INTEGRATION.md`; M15–M16 frozen gates and append-only dispositions are in `docs/M15-M16-SCOPE.md`.

## Documentation map

| Start here | Purpose |
|---|---|
| [docs/README.md](docs/README.md) | Documentation hierarchy, ownership, and complete canonical/archive index |
| [docs/PI-INTEGRATION.md](docs/PI-INTEGRATION.md) | Opt-in Pi helper, tools, bounds, fallback, and troubleshooting |
| [docs/M15-M16-SCOPE.md](docs/M15-M16-SCOPE.md) | Frozen Pi integration/dogfooding gates and append-only results |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | Current module ownership, dependency rules, dataflow, feature gates, and known architectural debt |
| [docs/CORE-CONTRACTS.md](docs/CORE-CONTRACTS.md) | Normative engine contracts and explicit qualification status of extensions |
| [docs/DEVELOPER-GUIDE.md](docs/DEVELOPER-GUIDE.md) | Build/test workflows, frontend integration, debugging, and where to record findings |
| [docs/QUALIFICATION.md](docs/QUALIFICATION.md) | Current commands, gates, ignored probes, and verification records through M14 |
| [docs/PERFORMANCE-METHODOLOGY.md](docs/PERFORMANCE-METHODOLOGY.md) | Measurement protocol, host capture, and evidence rules |
| [docs/ROADMAP.md](docs/ROADMAP.md) | Completed scope, remaining backlog, and entry conditions for future work |
| [docs/CHANGELOG.md](docs/CHANGELOG.md) | Milestone history from the pre-campaign baseline through M3, M4, M5–M12, M13-A closeout, and M13-B owner-approved scope exception |
| [docs/DECISIONS.md](docs/DECISIONS.md) | Consolidated architecture decisions and rationale |
| [docs/EXPERIMENTS.md](docs/EXPERIMENTS.md) | Failed, rejected, superseded, inconclusive, and deferred experiment ledger |
| [docs/EVIDENCE.md](docs/EVIDENCE.md) | Source checkpoint, report, receipt, and benchmark evidence register |
| [docs/archive/README.md](docs/archive/README.md) | Frozen historical reports, handoffs, reviews, and dated research records |

## Feature matrix

| Feature / build | What it includes | What it does not include |
|---|---|---|
| default (`outline`) | Legacy range-only outline API (`parse_outline`, `Language`, `ParseResult`) and the always-compiled core engine modules | No Serde dependency; no generated grammar frontends |
| `--no-default-features` | Engine/frontend leaves and shared scan/span code required for a featureless library build (`cargo check --no-default-features`) | No legacy outline facade and no analysis facade |
| `analysis` (implies `outline`) | Optional Serde-backed fact engine, deep JS/TS fact grammar, and unified analysis profiles | Generated grammar frontends remain opt-in under `grammar-dev` |
| `application` (implies `outline`) | Opt-in revisioned document lifecycle, compact feedback DTOs, and bounded explicit-registration workspace declaration candidates across 11 languages | No default change, filesystem watcher/crawler, persistent database, cross-file resolver, Pi logic, or LSP |
| `application-serde` (implies `application`) | Opt-in `Serialize` implementations for compact application DTOs | Serde remains absent from the default build |
| `grammar-dev` | Declarative grammar tooling, language-package manifests, generated tables, generated JS/Python/Go frontends (`javascript-generated`, `python-generated`, `go-generated`), differential/qualification harnesses, and archived research APIs | Does not promote generated frontends to production defaults; ordinary default build stays unchanged |

With the default feature enabled, `--features grammar-dev` compiles the default
frontends plus the generated frontends. `grammar-dev` does not itself imply
`outline` when default features are disabled.

Default registry entries are `javascript`, `python`, and `typescript`.
`grammar-dev` adds `javascript-generated`, `python-generated`, and
`go-generated`. The generated frontends are qualification-grade, bounded subset
frontends; the procedural built-ins remain the shipping registry implementations.

## Core capabilities and boundaries

- **Lossless persistent trees.** `GreenNode`/`CoreTree` store width-based
  immutable nodes with ordered children, field IDs, tokens, trivia, missing
  leaves, and opaque-region descriptors. Lossless and schema validation are
  public checks at external boundaries.
- **Canonical semantics plus derived acceleration.** The scalar LR/GLR
  reference and CoreTree semantic path are the correctness truth. Fused and
  compact tables are derived runtime tables guarded by source table identity;
  mismatched tables fall back to the reference. Qualification-only semantic
  trees and E1/closure prototypes remain archived behind `engine::grammar::research`.
- **Execution strategies with explicit fallback.** Clean whole-document and
  project clean paths share validated immutable artifacts; malformed recovery,
  ambiguous inputs, and incremental/checkpoint paths fall back to canonical
  behavior where required. Incremental sessions reuse only validated prefix
  or item state and must match a fresh parse.
- **Projection.** `FullSyntax`, `Surface`, and `Outline` plans preserve a
  lossless tree for the included source; Surface/Outline collapse bodies and
  prune unnecessary structure. Included-range and selective plans retain
  explicit rejection when a frontend does not support them.
- **Recovery.** Malformed input returns lossless partial coverage with
  diagnostics and status; affected regions are marked and later declarations
  remain parseable. Whole-file ERROR swallowing is not an accepted recovery
  result.
- **Public surface and trust.** M3 narrowed runtime/qualification plumbing
  behind `engine::grammar::runtime` and the hidden `research` facade. Built-in
  release frontends rely on validated immutable artifacts and collect opaque
  regions; debug builds and external frontends retain full tree validation.

The detailed normative requirements, including experimental or qualification
gates, are in [docs/CORE-CONTRACTS.md](docs/CORE-CONTRACTS.md). Architecture
and dependency direction are in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

### Application adapter foundation

Enable `application` for a caller-owned, resource-bounded `ApplicationRuntime`
and explicit-registration `WorkspaceIndex`. The runtime routes JS/TS/Python
through incremental core sessions and labels legacy-outline results as
`OutlineOnly`/`Candidate` (Rust additionally routes through generated Core only
under `grammar-dev`); the workspace stores declaration facts, not source,
trees or sessions. The optional `analysis` integration passes through existing
JS/TS facts unchanged. Mixed Vue/Svelte source-map helpers require
`application,grammar-dev`. See [`docs/APPLICATION-INTEGRATION.md`](docs/APPLICATION-INTEGRATION.md)
and [`docs/M14-SCOPE.md`](docs/M14-SCOPE.md). This is not a full LSP or semantic
compiler engine; M5 Gate C and F2/F3 remain OPEN / NOT PASS.

## Language coverage

| Frontend | Availability | Current scope and explicit gaps |
|---|---|---|
| Legacy `outline` facade | Default | Rust, C, C++, C#, Go, Java, Python, JavaScript, TypeScript, Vue, Svelte. Range-based compatibility surface, not a lossless CST; historical limitations are retained in the archive |
| Legacy `analysis` facade | `analysis` feature | Fact engine and unified profiles over extra languages; not part of the CoreTree engine contract |
| Procedural JavaScript/TypeScript and Python engine frontends | Default build | Shipping CoreTree outline/full-syntax/recovery/session behavior used by core tests and registry |
| `javascript-generated` | `grammar-dev` only | Bounded modern JavaScript subset: imports/exports (named, aliases, namespace, default), object/array spread and rest, classes/function expressions, `async`/`await`, arrow functions, optional chaining/nullish coalescing, destructuring with defaults and property aliases, default/rest parameters, `for...of`, switch, regex literals, contextual `from`/`as`/`of`, nested template interpolation. Known gaps include tagged templates, labeled statements, JSX/TypeScript syntax, and full ECMAScript/ASI |
| `python-generated` | `grammar-dev` only | Bounded modern Python subset: decorators, lambda, multiple returns, `async`/`await`, `try`/`except`/`except*`/`else`/`finally`, async comprehensions, `with`, `yield from`, tuple/dict unpacking, contextual `type` aliases, PEP 695 type parameter lists on functions/classes/type aliases (bounds, defaults, `*Ts`, `**P`), `match`/`case` pattern matching, walrus named expressions, triple-quoted strings, f-strings with nested interpolation and format specs. Known gaps include match guards, parenthesized context managers, and full Python grammar |
| `go-generated` | `grammar-dev` only | Bounded Go subset: package/import declarations (single and grouped), const/var/type declarations, structs and interfaces, functions and pointer-receiver methods, slices/maps/struct composite literals, control flow and explicit/semicolon-inserted statement boundaries, lossless incremental lexing, sessions and projection. Known gaps include full Go expressions/type grammar, generics, variadic/multi-result signatures, labels/goto, and full `go`/`defer` body semantics; unsupported constructs remain lossless and explicit |

The real-world fixtures under `tests/fixtures/real_world/` and the M5 frozen
corpus under `tests/fixtures/m5/` record both positive coverage and explicit
gap behavior. Unsupported fixture constructs remain lossless and explicitly
non-Complete/diagnostic; they are not silently reported as Complete. The M5
query language is `engine::query_text::CompiledQuery` with
`DocumentSnapshot::query_text`. Generated frontends are opt-in validation
artifacts and are not production defaults.

## Quick start

Requires Rust 1.98 or later.

```sh
cargo build
cargo test
cargo test --features analysis
cargo test --features grammar-dev -- --test-threads=1
tools/check.sh
cargo check --no-default-features
```

Use `tools/check.sh` for the automated formatting, architecture, Clippy, and
test matrix. Full `grammar-dev` qualification takes longer because it includes
large-grammar and qualification suites; ignored manual probes are listed in
[docs/QUALIFICATION.md](docs/QUALIFICATION.md). Raw benchmark receipts live in
the ignored workspace cache, not in Git; see [docs/EVIDENCE.md](docs/EVIDENCE.md).

## Repository layout

```text
src/engine/                 Core engine: schema, lexing, events, tree, sessions,
                            recovery, projection, frontend/grammar runtime
src/engine/frontends/       Built-in procedural JS/TS/Python frontends and
                            opt-in generated JS/Python/Go frontends
src/engine/grammar/         Grammar tooling, LR/GLR tables, generated tables,
                            semantics, and archived research APIs
src/analysis/, src/unified.rs
                            Analysis feature stack
src/frontends/, src/component/, src/lexer/, src/outline.rs
                            Legacy range-only outline stack (default `outline`)
grammars/                   Declarative subset/stress grammars and package manifests
tests/, examples/, tools/   Contract, qualification, probe, and generator tools
experiments/                Frozen standalone experiments kept for reproduction
docs/archive/               Immutable historical reports and handoffs
```

## Verification and known limits

The M3 source passed `tools/check.sh` (389 passed, 0 failed, 4 ignored across
76 suite invocations; grammar qualification 7/7; package hygiene OK), full
`cargo test --features grammar-dev -- --test-threads=1` (288 passed, 0 failed,
21 ignored), `cargo check --no-default-features`, and default/grammar-dev
`deslop-please` checks. The M4 working tree passed `tools/check.sh` (389 passed,
0 failed, 4 ignored; grammar qualification 7/7; package hygiene OK), full
`cargo test --features grammar-dev -- --test-threads=1` (297 passed, 0 failed,
25 ignored across 45 suite groups), `cargo check --no-default-features`,
default/grammar-dev `deslop-please`, and the manual ignored Go `go/parser`,
Python AST/stdlib, and Tree-sitter JS/Python observable oracle probes. Matched
M3→M4 consolidated-probe evidence records identical table digests and
parse/recovery/incremental/memory invariants with local allocation reductions;
the closeout report records deterministic allocation/retention corrections,
rejected experiments, deferred directions, and the inconclusive latency
limitations. Post-M4 hardening passed the same `tools/check.sh` matrix (389
passed, 0 failed, 4 ignored; grammar qualification 7/7), full
`cargo test --features grammar-dev -- --test-threads=1` (301 passed, 0 failed,
25 ignored across 45 integration targets plus library tests), no-default check,
and default/grammar-dev `deslop-please` (`ok: true`, 0 diagnostics); it added
four validation/provenance tests and no performance claim. Formal F2/F3
stable-host gates remain open. The raw logs, reports, and final source
checkpoints are recorded in [docs/EVIDENCE.md](docs/EVIDENCE.md). Re-run the appropriate matrix after
source changes; documentation-only changes do not rerun runtime suites.

Known limits are deliberate and tracked in [docs/ROADMAP.md](docs/ROADMAP.md):
bounded generated-language coverage, no public plugin ABI or multi-agent package
isolation, no unified stateful engine across every product stack, and
performance evidence that is host-conditioned rather than a hardware release
gate.
