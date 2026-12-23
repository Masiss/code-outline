# M14 — Application Runtime & Workspace Intelligence: frozen scope

**Status:** frozen 2026-12-23T06:07:10Z, before M14 implementation or candidate measurements. This file is immutable for the campaign. Final results belong in canonical qualification/evidence documents and the persistent campaign record.

## 1. Baseline, constraints, and source audit

- Baseline commit: `7e4dc38dd176fb85c587479ad1d2b1144fc88002` (`feat: close M13-B architectural evolution`).
- Annotated tag `m13b-architectural-evolution` points to the baseline; `main` and `origin/main` agree. The only pre-existing worktree item is untracked `docs/archive/HANDOFF-20261220.md`; preserve it.
- M13-B is **TECHNICALLY QUALIFIED — ACCEPTED WITH OWNER-APPROVED SCOPE EXCEPTION**. Preserve H4 v1 rejection, the H4 v2 limit exception, unclassified compile-only sketches, and the campaign-level budget-compliance deviation. M13-A remains complete within its bounded scope.
- M5 remains IMPLEMENTATION READY; Gate C OPEN / NOT PASS; F2/F3 OPEN. M14 is not a substitute for M5 qualification and will not run formal Tree-sitter competitive requalification.
- Hard cap remains 11 languages. No new frontend, production-default change, Pi extension, full LSP, compiler semantic engine, package release, M15/M16 work, or commit/push/tag is authorized by this scope.

### Existing capability inventory (source checked)

| Area | Existing usable capability | Limitation relevant to M14 |
|---|---|---|
| Public parse entry | `engine::api::Engine`, `ParseRequest`, `ParsePlan`, `ParseLimits`; immutable `CoreParseResult` has status, diagnostics, work counters, opaque regions and source map. | No workspace/file identity, application revision, revision validation or workspace lifecycle. Default registry has JavaScript, TypeScript and Python; the other eight engine frontends are `grammar-dev`-gated. |
| Incremental documents | `IncrementalSession` retains source, lossless lexing state, tree and parser state; `Edit` is validated; snapshots are immutable and clone Arc-backed state. | Session revision is internal and `apply_edit` does not accept a caller's expected revision. No `close` besides dropping the session. A returned core tree/snapshot can retain source/tree memory. |
| Legacy outline | `parse_outline(source, Language)` covers all 11 languages, returns compact declaration/name/signature byte ranges, scope links and unclosed-delimiter diagnostics without a CST. Vue/Svelte use the component outline path. | No honest `ParseStatus`, no complete coverage claim, no detailed unsupported-region inventory, and no semantic resolution. Its declarations are candidate evidence only. |
| Core syntax facts/query | `extract_syntax_facts`, typed `SyntaxQuery`, compiled text queries, projection, source-range contracts and bounded `QueryLimits` already exist. | Generic syntax-fact name extraction is not a cross-language semantic resolver. A parse marked Complete is not proof of full-language or semantic correctness. |
| Analysis | Optional `analysis` layer offers Outline/References/Operations/ControlFlow/Full profiles and Direct/EventStream/SelectiveIr representations. `analysis::analyze` supports JavaScript and TypeScript; `unified::analyze` reuses legacy outline for other languages. | Resolution is bounded/local and does not establish cross-file module, type, overload, macro or compiler semantics. `SourceIdentity` uses length plus non-cryptographic FNV-1a-64; it is not a revision token. |
| Mixed documents | `parse_mixed` routes Vue/Svelte regions through existing frontends; selected-range maps are the authority for embedded captures. | Embedded diagnostics remain in the embedded result's coordinates and must be explicitly translated. Template/style and unknown regions are not semantically validated. Default build lacks Vue/Svelte engine registrations. |
| Workspace and lifecycle | None found in `src/`: no `DocumentId`, `SourceRevision`, workspace root/index, file discovery, cache owner or app-facing DTO. | Must add a small request-driven application layer without copying GreenTrees into a second index or claiming filesystem completeness. |

### Architectural choice frozen

Add opt-in `application` and `application-serde` features; neither changes default features or makes Serde a default dependency. The application layer is single-writer and synchronous, with explicit caller-supplied files and revisions. It has no filesystem crawler, watcher, database, background worker, eviction service or Pi-specific code.

The document runtime may retain one bounded session/source/tree per open document. Returned application snapshots are compact DTOs and do not retain a tree. The workspace index retains only declaration names/ranges/scope links and revision metadata; it never owns source files, parse trees or incremental sessions. Context text is cut from caller-supplied source only after revision and source-identity checks. All 11 languages use legacy outline candidates in the workspace index; JS/TS/Python may use the default incremental engine for open documents. Other document languages use explicit outline-only/full-reparse fallback. This is deliberate, not a claim of equal parser depth.

Deeper semantic qualification is limited to existing JS/TS analysis. Only its existing same-file `Resolution::Resolved` results may be surfaced as resolved local facts; `Unresolved`/`Syntactic`, imports and exports do not establish a cross-file target or undefined-variable error. Python and Rust remain explicit unsupported for this semantic service; no parallel resolver is to be built.

## 2. Frozen work packages and accounting

Maximum: 8 substantive work packages; no more than 5 active candidates; at most 2 experiments per speculative hypothesis. A work package delivers a frozen contract and tests. An implementation experiment is a candidate intervention testing an uncertain hypothesis; accepted, rejected, compile-failed and test-failed variants all count. A compile-only source/grammar sketch counts as an experiment. A diagnostic probe is read-only and cannot contain a candidate variant. No reclassification after results.

Five work packages are frozen (5/8 maximum):

1. **WP1 — Document runtime and compact snapshots:** open/edit/replace/snapshot/query/close, typed document IDs and caller-checked revisions, bounded session/source retention, stable 11-language outline fallback, no-tree DTOs.
2. **WP2 — Explicit workspace index:** normalized in-root logical paths, extension detection plus explicit language override, atomic add/update/remove, per-file revisions, exact-name candidate lookup and compact context retrieval with stale checks.
3. **WP3 — Edit feedback:** source-aware diagnostic delta, declaration/signature/container structural delta, and embedded diagnostic mapping through existing source maps. No diagnostic is described as a compiler error.
4. **WP4 — Bounded semantic adapter:** reuse existing `analysis::analyze` for JS/TS only, expose result provenance/revision and explicit unsupported/unresolved states; optional DTO serialization only.
5. **WP5 — Qualification and canonical documentation:** run the frozen corpus, new application tests, resource measurements, existing portfolio verification, and reconcile application/qualification/evidence/roadmap docs.

At freeze: **0 implementation experiments** and **0 M14 candidate variants**. There is no need to consume experiment budget. A new representation/algorithm alternative or exploratory compile sketch must be recorded in `.cache/m14-20261223/CAMPAIGN-STATE.md` before it is tried. If a WP is blocked, close or explicitly defer it; do not open a sixth candidate unless one of the five is closed.

## 3. Frozen workload and corpus identity

The mandatory real-world workspace workload is the complete existing M6/M7/M9/M11 fixture corpus, excluding license files/directories. The test must assert the exact file and language counts below so the denominator cannot drift:

| Corpus | Language counts | Files |
|---|---|---:|
| M6 | Go 20, JavaScript 20, Python 20 | 60 |
| M7 | C# 4, Rust 12, TypeScript 12 | 28 |
| M9 | C 12, C++ 12, Java 12 | 36 |
| M11 | Svelte 12, Vue 12 | 24 |
| **Total** | **11 languages** | **148** |

The 148 selected source files total **2,374,855 bytes**; largest is `tests/fixtures/m6/corpus/go/runtime-server-testing/server.go` at **140,485 bytes**. The frozen manifest identities are:

- `tests/fixtures/m6/corpus/SHA256SUMS`: `582e4b705e14a6900838b91bd99a1658ac701b974155c3c31c28a6b7c7c48d0b`
- `tests/fixtures/m7/SHA256SUMS`: `2094ab6477e10255e5ee95040e929e0aa4c8938585cd8a245d5ce6b86f16701e`
- `tests/fixtures/m9/corpus/SHA256SUMS`: `e280364174c965f409b0fed1cf1a98ada7a3836e95dc44ea9a1be41a72647dc6`
- `tests/fixtures/m11/corpus/SHA256SUMS`: `7f553f3056a75ea55a9e749d9a4bd778d5a3e55e61577b066b8f47387105a80c`

The test overlay is frozen to existing labeled fixtures `tests/fixtures/{scopes_references.ts,imports_exports.ts,calls_members.ts}` plus deterministic in-memory cases: (a) add/update/remove two explicitly registered files with an exported declaration and importing use; (b) sequentially rename a declaration, change its signature, and change its enclosing declaration; (c) insert before a pre-existing diagnostic, fix an error, and create a malformed statement; (d) an unsupported/unresolved identifier that must not become an undefined-variable claim; (e) Vue and Svelte embedded scripts with one known local declaration and an intentionally malformed script range; (f) update an unrelated file and ensure candidates in another file remain current; (g) attempt a 1,048,577-byte source and a parent-traversal path; and (h) close all open documents and drop the workspace index. Exact expected results are hand-labeled in tests, not generated from candidate output.

No files are crawled. Explicit registration is the workspace allowlist; dependency directories are not indexed unless supplied. Paths must be normalized, relative, UTF-8, and contain no parent components. The module performs no filesystem or symlink resolution; the adapter that reads files owns canonicalization and symlink/workspace-boundary policy. Oversized or rejected updates invalidate prior current facts for that path and are visible as incomplete coverage, never silently retained as current.

## 4. Frozen result and uncertainty contract

- Every document result carries `DocumentId`, application-owned monotonically increasing `DocumentRevision`, language/frontend, source byte length, and parse mode/status. Edits/replacements require the expected current revision and fail without mutation when stale.
- Workspace file revisions advance on every successful registration/update. Candidates carry file identity and revision. A candidate is stale after its file is updated/removed; an unrelated file update does not stale it.
- All legacy-outline declarations and workspace symbol hits are **Candidate** facts. Their presence is useful; their absence is not proof of nonexistence. Outline-only results do not receive synthetic Complete status.
- A structural query capture from a Complete core parse is **ConfirmedSyntax** only for that parse revision and that frontend's declared supported grammar. On recovered/partial/resource-limited/opaque input it is Candidate/uncertain. It is never a semantic claim.
- Existing JS/TS analysis is surfaced without reinterpretation. Only a `Resolution::Resolved` local binding result is confirmed within that existing same-file analysis contract. `Unresolved` and `Syntactic` remain unresolved; imports/exports do not prove module reachability. No undefined-variable warning is introduced.
- No lookup result is called “symbol absent” or “file complete” for an unregistered workspace or an incomplete/rejected registration. Return candidates plus explicit registered/incomplete coverage.
- Diagnostic delta compares kind and mapped source span through the exact edit: old diagnostics wholly before remain unmoved; diagnostics wholly after are translated by signed byte delta; intersecting diagnostics are invalidated and classified as changed/uncertain. Recovered/opaque/unsupported regions are coverage uncertainty, not agent-authored errors. Introduced/resolved/moved mean parser-reported diagnostics only.
- Structural deltas report factual candidate declaration additions/removals, signature changes and unique-name container changes. Duplicate/ambiguous matches remain uncertain. No structural change is intrinsically an error.
- Embedded diagnostics and query captures are mapped only when one source-map segment contains the full span; otherwise original span is `None` and the result is explicitly unmappable/uncertain. Opaque template/style regions are not syntax errors.

## 5. Frozen gates

All gates are mandatory for **M14 COMPLETE**. Gate thresholds are not changed after implementation begins.

### Gate A — Application lifecycle

100% of frozen runtime tests pass: open and snapshot at revision 1; valid sequential edit/replace increments revision exactly once; stale edit/replace/query is rejected before mutation; invalid edit/resource rejection leaves current revision and content unchanged; old returned DTOs remain immutable; close removes the live session and accounting; reopening receives a new identity. Exercise all 11 language modes: JS/TS/Python core session and remaining legacy-outline fallback. Core query on fallback returns explicit unsupported capability.

### Gate B — Workspace intelligence

- Accept/index all **148/148** frozen corpus files under the defined limits; language counts match the table exactly.
- Hand-labeled 11-language declaration cases: **100%** expected exact-name hits and byte-range/source-slice validity; no wrong-file or wrong-revision candidates.
- Add/update/remove, rename, duplicate names, nested scope, signature context, stale candidate, unrelated-file invalidation, path rejection and oversized rejection tests all pass. All expected candidate results are explicitly marked Candidate.
- A rejected/oversized update must remove old current candidates for that path and make workspace coverage visibly incomplete.

### Gate C — Bounded semantic correctness

No new resolver is implemented. For the exact existing fixtures `scopes_references.ts`, `imports_exports.ts` and `calls_members.ts`, the revisioned application adapter must be field-for-field equal to the direct existing `analysis::analyze` result under the same `AnalysisOptions`; all existing hand-labeled tests remain passing. Thresholds: **100% adapter parity**, **100% precision and 100% recall** on the explicitly labeled local `Resolved`/unresolved cases in `tests/analysis_engine.rs` (`scopes_shadowing_and_unresolved_are_explicit`, `imports_exports_and_references_resolve`, `calls_members_and_operations_are_typed`); **0** unresolved/syntactic cases upgraded to resolved or undefined diagnostics; non-JS/TS analysis returns explicit Unsupported. This gate qualifies adapter correctness only, not broader semantic accuracy or language parity.

### Gate D — Agent edit feedback

100% of frozen feedback tests pass: byte-correct shift mapping for existing diagnostics after an insertion; introduced and resolved parser diagnostics; changed-span uncertainty; no false “new error” solely from Recovered status; declaration removal/addition, signature mutation and unique container change are reported as facts; duplicate match is uncertain; Vue/Svelte embedded diagnostic and query spans map to original source or explicitly fail mapping; opaque/unsupported regions are not emitted as syntax errors.

### Gate E — Resource/development efficiency

Enforce, not merely document, these defaults:

- At most **8** open documents and **4 MiB** total live document source; each source at most **1 MiB**.
- Application core-session parse limits: `max_source_bytes=1 MiB`, `max_steps=5,000,000`, `max_tokens=250,000`, `max_nodes=250,000`, `max_diagnostics=128`, `max_depth=128`, `max_inspected_bytes=4 MiB`, `max_recovery_attempts=10,000`, `max_glr_branches=8`.
- Workspace at most **256** explicit files, **256 bytes** per normalized path, **1 MiB** per file, **50,000** indexed declarations, **512 bytes** per indexed name, **16 MiB** estimated retained logical bytes, **32** returned candidates per query, and **256 bytes** maximum source context per declaration. Oversized names are excluded and mark file/index coverage incomplete; exceeding a workspace file/declaration/retained-byte limit rejects the update and invalidates prior facts for that path. The outline-only fallback has no step counter; its source/file/declaration limits are the enforced bound. Limits are explicit and rejected/incomplete outcomes are observable.
- Returned DTOs contain no GreenTree or source ownership. Workspace index contains no source/tree/session ownership. Closing documents and dropping the index reduces reported live counts/retained logical estimate to zero.
- On a release build with source bytes already resident, cold index of the 148-file corpus must finish in **≤5 s**; exact-name lookup p95 across 1,000 repeated lookups must be **≤10 ms**; a 1 KiB core document with 100 sequential alternating same-length literal edits must have edit p95 **≤50 ms**. Report compiler/build separately.
- A 32-candidate `application-serde` lookup response must serialize to **≤64 KiB**. Record allocated/live bytes if instrumented and process peak RSS if available; allocator accounting and logical retained-byte estimates are separate from physical RSS. RSS and allocator results are reported, not used to claim a reduction versus LSP or M13.
- Resource measurements: one cold corpus run and the stated bounded lookup/edit repetitions; capture host/process/load/memory/swap/pressure/affinity immediately before and after. No broad optimization sweep or repeated conditions unless a specific gate failure requires diagnosis.

### Gate F — Portfolio preservation

No baseline-complete regression in existing 11-language corpora, generated artifacts, full syntax/lossless/schema/recovery/source-map contracts, incremental fresh-parse parity, checkpoint provenance, package validation, features, or public legacy behavior. Verify corpus manifests and existing independent Go/Java/Vue/Svelte oracles where their env-gated tests can run. Do not claim M5/F2/F3 closure.

### Gate G — Engineering quality

Default features unchanged; `application` is opt-in and `application-serde` is opt-in. No duplicate semantic engine, no source/tree workspace duplication, no Pi-specific logic, no unsafe, no weakened existing tests, no file-size/architecture/deslop violations. Canonical docs and application contract are reconciled. Gate/process deviations are recorded honestly.

## 6. Measurement, evidence, and stop policy

- Freeze corpus paths/hashes and test denominators above; verify all manifests before candidate tests. If a listed digest is wrong, correct only this scope's pre-implementation manifest identity before hashing/sealing, and record the correction in campaign state.
- Measure allocator bytes (if available), retained logical bytes, physical process RSS, response bytes and latency as distinct quantities. Pinning/host-state capture follows `docs/PERFORMANCE-METHODOLOGY.md`; one run per necessary condition.
- Evidence is generated by tests and a reproducible `examples/m14_probe.rs` (or equivalent test harness) with fixed input paths/options and raw ignored receipts under `.cache/m14-20261223/`. Hash committed source/docs, not receipts. Never include ignored receipts or the pre-existing HANDOFF file in a commit.
- Work-package accounting is separate from experiment accounting. Do not change frozen contracts/thresholds based on candidate results. A failed gate gets root-cause investigation within the current WP; a new speculative variant is an experiment and must be predeclared first.
- Target end 2026-12-23T08:41:28Z; hard stop 09:41:28Z; reserve the final 30 minutes and stop implementation/research by 08:11:28Z. Stop at the first of: all gates pass, hard time expires, authorized budget is exhausted, or a genuine global blocker. A local language/frontend blocker is not a global stopping condition; close/defer that capability and continue independent WPs within budget.
- Final status must be M14 COMPLETE only if every gate passes; otherwise PARTIAL/BLOCKED with exact gate evidence. No commit/push/tag without a separate final-disposition authorization.

## 7. Final M14 closeout (2026-12-23)

The acceptance criteria above remain unchanged. This section records results
against the frozen pre-implementation body whose SHA-256 is
`a1e87e92ed2f9a125626aa76f57a80958ea4aa57a9d3bca2392ae40e73f22a76`.

### Gate dispositions

| Gate | Result | Evidence |
|---|---|---|
| A — Application lifecycle | **PASS** | Runtime lifecycle/feedback tests, stale-revision rejection, immutable old DTO, resource atomicity, 11-language core-vs-outline routing, unsupported fallback query, and close/reopen identity. Final runtime target: 6/6 tests; analysis combination: 7/7. |
| B — Workspace intelligence | **PASS** | All **148/148** corpus inputs index; exact frozen language counts and 11 hand-labeled language lookups pass; add/update/rename/remove, duplicate ambiguity, stale/unrelated candidates, rejection invalidation, UTF-8 context, nested-scope depth truncation and overlong-path rejection are tested. Default workspace target: 9/9; Serde combination: 10/10. |
| C — Bounded semantic correctness | **PASS** | For `scopes_references.ts`, `imports_exports.ts` and `calls_members.ts`, the revision-tagged adapter is field-for-field equal to direct `analysis::analyze`. Existing labeled analysis tests pass; unresolved references remain unresolved, and non-JS/TS returns explicit Unsupported. This is finite adapter parity only, not general semantic precision or language parity. |
| D — Agent edit feedback | **PASS** | Existing/shifted/introduced/resolved/overlap-uncertain diagnostics, recovered uncertainty, declaration add/remove, signature/container change, and duplicate ambiguity pass. Vue and Svelte embedded diagnostic/query mapping test passes. |
| E — Resource/development efficiency | **PASS** | Final rebuilt release candidate satisfies every frozen absolute threshold. Measurements and caveat are below; runtime close and index clear return reported live/logical counts to zero in tests. A 32-candidate serialized response is **9,278 bytes** (≤64 KiB). |
| F — Portfolio preservation | **PASS** | Final-source application-enabled serial grammar-dev run: **355 passed, 0 failed, 25 ignored**; includes nested/path and candidate-metadata tampering regressions. Application runtime/workspace/mixed targets pass **16/16**; analysis adapter **7/7**; Serde workspace **10/10**. Four corpus manifests verify; Go/Java/Vue/Svelte independent oracles pass. Existing ignored manual probes remain unrun. |
| G — Engineering quality | **PASS with a recorded measurement-sequencing deviation** | Final-source `tools/check.sh` PASS after the candidate-integrity correction; `cargo check --no-default-features` PASS; `deslop` reports **0 diagnostics**; docs link/path check and `git diff --check` pass. Default remains `outline`; no unsafe, feature promotion, 12th language or weakened test. See the exact measurement note below; no threshold or comparator changed. |

### Final-candidate resource evidence

The `m14_probe` was rebuilt after the final candidate-integrity correction.
On the frozen workload, with all source bytes resident before timing, exactly
one post-correction process-sampled run recorded:

- 148 files, 2,374,855 source bytes, 5,629 declarations; estimated retained
  logical index bytes **757,972**.
- Cold index **91,639,897 ns (91.64 ms)**, versus a 5 s maximum.
- 1,000 exact lookups: p50 **1,685 ns**, p95 **1,711 ns**, versus a 10 ms
  maximum.
- 100 sequential same-length 1 KiB edits: p50 **7,326 ns**, p95 **8,669 ns**,
  versus a 50 ms maximum.
- Runtime telemetry before close: one open document / 1,024 live source bytes;
  close tests verify both counters return to zero. Workspace clear tests verify
  zero files, declarations and retained logical bytes.
- Five `/proc` samples: maximum sampled RSS / `VmHWM` **6,996 KiB**, maximum
  sampled PSS **5,112 KiB**, swap **0**. No allocator-byte instrumentation was
  present. Logical retained bytes, source live bytes, sampled PSS and process
  peak RSS are distinct measures; none implies an LSP or M13 reduction.
- `application-serde` bounded response: **9,278 bytes** for 32 candidates.

**Measurement-sequencing deviation:** Two earlier process runs are now
superseded: the first used an intermediate binary before final runtime/index
edits; the second used the then-final binary before the closeout candidate-
metadata integrity fix below. The first binary identity and its output/
host/process receipts are preserved under
`.cache/m14-20261223/measurements/preliminary/`; the second binary itself and
its corresponding receipts are preserved under `pre-closeout-fix/`. Neither is
qualifying Gate E evidence. The corrected final
source was rebuilt and received exactly one qualification run under frozen
inputs/options. There was no A/B, performance comparison, repeated condition on
the corrected final candidate, or threshold/comparator change. The physical
probe count and this sequencing deviation are disclosed; only the post-fix run
qualifies the final candidate.

### Verification and provenance

- Final-source `tools/check.sh`: PASS after the canonical-candidate integrity
  correction; covers rustfmt, architecture, strict Clippy across the declared
  combinations, default/analysis/application suites, grammar qualification and
  package hygiene.
- Final-source `cargo test --features application,grammar-dev -- --test-threads=1`:
  **355 passed / 0 failed / 25 ignored**, including the workspace nested/path
  and candidate-metadata tampering regressions. Its application runtime,
  workspace and mixed targets total **16 passed / 0 failed**; the separate
  application+analysis target passes **7/7**, and application-serde workspace
  tests pass **10/10** under `tools/check.sh`.
- `cargo check --no-default-features`: PASS on the corrected final source.
- Corpus manifests: M6, M7, M9 and M11 `sha256sum -c` PASS.
- Independent oracles: Go standard-library oracle **1/1 test** (two frozen Go
  fixtures); Java **12/12**; Vue **12/12**; Svelte **12/12**. The Go oracle is
  ignored by the ordinary harness and was explicitly run; 25 unrelated/manual
  tests remain ignored in the full suite.
- Final-source `deslop-please --features application,grammar-dev`: exit 0,
  **0 diagnostics**.
- Final release binary SHA-256: `57b3f12d7a073a603f78408e06c1b93b314f17bd74c78c8d2ca9b26a03682064`;
  full serial log SHA-256: `bfb3109aaa3647c3844fb790e26b5af5b175eb96155c88385820c5e370c2da2e`;
  final `tools/check.sh` log SHA-256:
  `214d5ef731f6fad9685b0a3f9443c045173c38bcb4b7c00e1e92b812ae9a2c5f`.
- Frozen scope body hash is stated above; this appended result section does not
  modify any gate, threshold, workload or comparator. M5 remains IMPLEMENTATION
  READY, Gate C **OPEN / NOT PASS**, F2/F3 **OPEN**. No formal M5 Gate C batch,
  LSP comparison or semantic-engine claim was made.

### Supported capability boundary

- **Document runtime:** JavaScript, TypeScript and Python use the existing
  incremental core frontend where available. C, C++, C#, Go, Java, Rust, Vue
  and Svelte route to the legacy outline backend and report `OutlineOnly`;
  structural engine queries are not synthesized for those fallback results.
- **Analysis:** JavaScript/TypeScript use the exact existing analysis engine
  behind revision-tagged pass-through. Python and other languages do not gain
  resolver/type facts from M14. Unsupported analysis is explicit.
- **Workspace lookup:** all 11 languages index names/ranges/scope links as
  `Candidate` evidence. Duplicate names remain ambiguous; no import, binding,
  type, rename or cross-file resolution is inferred.
- **Mixed components:** Vue/Svelte get one-shot region query/diagnostic span
  mapping. Template/style regions remain opaque; embedded scripts do not gain
  incremental session reuse.

### Compact DTO/result shapes (illustrative)

With `application-serde`, a current document snapshot has the serialized shape:

```json
{"document_id":7,"revision":3,"language_id":"typescript","source_bytes":42,"backend":"incremental_core","status":"complete","diagnostics":[],"opaque_regions":[],"work":null}
```

A declaration carries its source-revision identity and evidence level, e.g.
`DeclarationView { document_id: 7, revision: 3, evidence: ConfirmedSyntax,
kind: Function, name, range: { start, end }, signature_range, ... }` for a
complete core parse. Workspace lookups instead return
`LookupResult { query, workspace_revision, candidates: [SymbolCandidate {
path, file_revision, language_id, evidence: Candidate, kind, name,
declaration_range, signature_range, ... }], truncated, coverage }`. These are
syntax/declaration candidates, not resolved symbols. `WorkspaceContext` adds a
bounded signature excerpt and enclosing scope frames. Edit feedback reports
`DiagnosticDeltaKind::{Existing, Introduced, Resolved, Shifted, Uncertain}` and
`StructuralChangeKind::{Added, Removed, SignatureChanged, ContainerChanged,
Ambiguous}`; edit-intersecting or recovered results keep uncertainty explicit.

### Accounting, architecture and M15 recommendation

Five planned vertical work packages were completed (runtime/revisions; edit
feedback; explicit workspace index; analysis/mixed-capability reuse; final
qualification/integration). **0 speculative implementation experiments** were
run; the resource probe is qualification, not an optimization A/B. Default
feature and 11-language cap are unchanged. The application layer adds no second
resolver: JS/TS analysis is passed through, other language declarations remain
candidates, and Vue/Svelte spans reuse existing mixed-source maps. The index
owns neither source nor syntax trees/sessions and does not discover files.

For a separately authorized M15, start with one Pi-session-scoped, supervised
helper process over private stdio (compact request/response messages), not a
system-wide daemon or an LSP implementation. Let the Pi adapter own filesystem
enumeration and send explicit open/change/close and index upsert/remove events;
keep one bounded `ApplicationRuntime`/`WorkspaceIndex` per project session, use
revision checks on every mutation/query, and return explicit `Candidate`,
`OutlineOnly`, coverage and truncation information. Prototype only diagnostics,
outline candidates, bounded symbol context and supported structural queries;
keep cross-file/type semantics delegated or Unsupported. Measure startup,
request latency, memory/termination and stale-event behavior before choosing a
Node native binding or another packaging model. This is a recommendation only;
M15 is not authorized by M14.

**Final status: M14 COMPLETE within the frozen bounded application-runtime and
workspace-intelligence scope, accepted by the project owner.** This is a
technical gate disposition with the measurement sequencing deviation disclosed
above, not a claim of unqualified process compliance. The owner separately
authorized a final commit/push and annotated tag `m14-workspace-intelligence`.
M15 is not opened; no release publication, LSP parity, full semantic resolution
or broader application-readiness claim is made.


### Final audit correction — candidate context integrity

The finite final-diff audit found that callers can mutate public fields on a
cloned `SymbolCandidate` DTO. Before the correction, `WorkspaceIndex::context`
validated its private file/revision/symbol identity but could return context
with caller-mutated name/evidence/range metadata. The index now reconstructs
the canonical candidate for that private reference and rejects any full-DTO
mismatch as `StaleCandidate`; the existing stale/update regression now also
mutates `name` and tries to upgrade `evidence`, and verifies rejection. This
was a concrete Gate B correctness issue, fixed within the existing WP3 contract;
no gate/threshold/workload/default changed. The frozen body hash remains
`a1e87e92ed2f9a125626aa76f57a80958ea4aa57a9d3bca2392ae40e73f22a76`. Final
full-suite, `tools/check.sh`, and rebuilt Gate E evidence after this fix are
recorded in the appended final evidence register.
