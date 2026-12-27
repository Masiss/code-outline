# Luna independent code-outline audits — consolidated evidence handoff

**Status:** non-normative research evidence; not a qualification verdict, product requirement, or mandatory implementation plan.

**Provenance:** consolidated from the five Luna code-outline audit reports supplied by the owner in the ChatGPT conversation (static review, parser probes, system-level probes, source-audit v1.0 run, source-audit v2.1.0 run). This is a faithful synthesis with reported repro inputs, outputs, and source pointers, **not a byte-for-byte archive of the original five reports**. Original `/tmp` probe crates, raw logs, ledgers, and benchmark receipts were not supplied as files here. Local paths below are historical references, not assertions that the files exist in the receiving environment. The findings are reported by Luna; this handoff has not independently rerun them. Reconstruct minimal probes where necessary. Do not assume any finding still reproduces at `dacc3c4` or newer source.

## 0. Audit inventory and evidence interpretation

| Run | Snapshot | Method | Result |
|---|---|---|---|
| L1 | `7afb426f3d1804b2052428dc67e4b24f3e801cb9` | Independent static architecture review | Architectural observations and hypotheses; no new tests |
| L2 | same | Independent executable parser/API probes | Incremental/fresh mismatches and pre-parsed source binding |
| L3 | same | Independent system-level probes | Cross-capability coverage inconsistency and partial batch publication |
| L4 | same | Independent audit with source-audit v1.0 | Rejected index revision can produce false Pi blocking; symlink TOCTOU risk |
| L5 | `2c3522528a189da34fd986380eb6fb2f810c160d` | Independent audit with source-audit v2.1.0 | Trivia reuse defect; range budget defect; source binding and batch ambiguity reproduced again |

A reported reproducible behavior is not automatically a defect if its contract or valid-call preconditions are ambiguous. An end-to-end effect inferred from source is not an executed end-to-end probe. Historical source locations refer to the specified snapshot. Reconcile contracts and verify current implementation independently. No merge, gate change, historical verdict change, or milestone closure follows from this document.

## 1. L1 — independent architecture review (static)

Snapshot: `7afb426f3d1804b2052428dc67e4b24f3e801cb9`. Detached checkout reported; canonical PRODUCT, DESIGN, ARCHITECTURE, AGENTS and dated architecture audit read, then source paths traced. `zvec-grep` was unavailable due to symlink rejection; `rg` and direct source reads used. No new build/test; historical receipts not independently rerun. Approximately 134k source lines, including ~117k generated table lines; not a line-by-line audit.

### Architecture verdict and observations

- Principles mostly suitable; implementation is not yet a small unified foundation meeting the 11-language product goal. Legacy `parse_outline` handles declarations for all 11; default Core full syntax only JS/TS/Python; other application backends were `OutlineOnly`, with additional generated frontends behind `grammar-dev`. See `src/engine/registry.rs:70`, `src/application/runtime.rs:455`, DESIGN.md:130 (historical locations).
- M32 frozen valid corpus had >=99% coverage but recovery comparison with Tree-sitter not measured, cross-file pilot 64/96 (Java 0/32), comparative gates and F/G still open. Historical 47.69 ms p95 M31 was superseded by noisy-host 52.05 ms final M32 record; not proof of persistent slowdown. See `docs/M32-GATE-MATRIX.md`, `docs/M32-FINAL-VERIFICATION-a5cb006.md`, `docs/M30-REPORT.md`.
- **L1-O1: duplicate parser work**: helper creates old/new legacy outline parse for structural delta and relationship extraction, then calls runtime `apply_edit_with_parsed`; Core JS/TS/Python path ignores parsed override at backend open and uses its own session. Outputs differ, so duplication is not automatically waste; investigate shared execution with optional outputs. `integrations/pi-helper/src/service.rs:930`, `src/application/runtime.rs:455`.
- **L1-O2: selective outputs not yet actual execution contract**: one-shot frontend materializes `Vec<LosslessToken>` and returns mandatory `CoreTree`; `ParsePlan::{FullSyntax,Surface,Outline}` projections need not eliminate full-source tokenization or tree creation. Multi-sink recognition (tree, declarations, facts, diagnostics) proposed as a hypothesis, not prescribed solution. `src/engine/frontend.rs:283,721,735`, `src/engine/parse_plan.rs:7`.
- **L1-O3: redundant symbol storage allocation**: `build_symbols` creates `WideDeclaration` vector then rebuilds `Tiny`/`Compact` and discards wide vector. Measure allocation and HWM; direct layout selection is a candidate. `src/application/workspace/index/symbolize.rs:5`; historical 50k helper HWM 122.42 MiB near 128 MiB limit. Source observation, not measured improvement.
- **L1-O4: GLR representation and grammar-specific resource policy**: fork clones state stack and used-production set; global max branches raised 16 -> 64 for Go, recorded worst-case branch-work increase up to 4x. JS canonical LR(1) model 6147 states exceeded compact 12-bit capacity; generated tables ~117k lines. Consider grammar/context specialization, alternative algorithms, shared parsing state only where measured. `src/engine/grammar/runtime/glr.rs:7,79`, M32 final verification:37, architecture audit:48.
- **L1-O5: mixed-language coverage ambiguity**: style region descriptor exists but style grammar unsupported; document `Complete` not equivalent to all embedded regions being complete. M32 wording and DESIGN.md coverage descriptions need careful interpretation. `src/engine/frontends/component/parser.rs:39`, `src/engine/mixed.rs:21`, DESIGN.md:100.
- **L1-O6: source identity threat model**: `RelationshipSnapshot` uses length + FNV-1a 64-bit. Fingerprint does not prove byte identity for adversarial input. Define threat model and identity contract; no collision exploit demonstrated. `src/application/relationship/types.rs:407`.
- **L1-O7: shared runtime/provider/package boundaries**: helper owns a runtime and two indexes per process; Neovim/shared daemon absent in this snapshot. Share compatible immutable artifacts and workspace metadata but isolate client source views/revisions; avoid speculative runtime ABI or daemon architecture. Registry static frontend API is not evidence of package distribution/loading. `src/engine/registry.rs:17`, `integrations/pi-helper/src/service.rs:303`, DESIGN.md:226.

### Architectural alternatives (research, not requirements)

Compare procedural, generated LR/LALR/GLR, and language-specific hybrid strategies on equivalent syntax/facts/diagnostics contracts; consider Pratt/PEG or shared generalized parsing state only where appropriate. Keep shared source/revision, spans, cancellation, resource accounting, evidence and query primitives; language-specific behavior belongs in language packages. Selective materialization, working-set-centric detailed state, compact global metadata, capability-specific provider fallback, and file-level summary/dependency experiments should be judged on integrated cost and correctness. No new mandatory generic dependency engine. Suggested experiments: profile integrated 5 MiB/50k pipeline, multi-output comparison across JS/TS/Python/Go, recovery/ambiguity/build-cost comparison, multi-client working-set/churn, reject unsuccessful representations. Static review did not prove any alternative superior.

## 2. L2 — parser differential and source-binding probes

Snapshot: `7afb426f3d1804b2052428dc67e4b24f3e801cb9`. Probe crate `/tmp/code-outline-counterexample-probes`, build outside snapshot. Online Cargo failed; cached dependencies via `--offline` worked. Probe suite 11/11 PASS means tests confirmed observations/counterexamples, NOT parser qualification. Existing `core_engine` 17/17 and `application_runtime` 8/8 PASS. No full checks run.

### L2-F01 — Core incremental/fresh diagnostic and status divergence

**Reported REPRODUCED defect**; exact root cause not isolated. Fresh and incremental same source, frontend and plan must agree on observable outputs under applicable parity contract.

1. TypeScript source (unchanged): `function f():n{{}c=)}`. Open session and apply no-op edit at byte 14, `[14,14) -> ""`. Fresh `Recovered` with `UnexpectedToken` span `[19,20)`. Incremental `Complete`, no diagnostics. Counters: 5 tokens reused, 2 nodes reused, no full fallback.
2. Shorter TypeScript case: `function f(x{:`; no-op edit at byte 12. Both `Recovered`, incremental loses `UnexpectedToken` at `[13,14)`.
3. JavaScript source `function f(x{*r1`; replace byte range `[15,16)` with newline. Fresh `function f(x{*r\n` has `UnexpectedToken` `[13,14)`; incremental loses it, tree/status equal. Here `\n` denotes an actual newline.

Reported source: `src/engine/session.rs:395` reuse/localized decision; `src/engine/session/localized.rs:448` diagnostic carry. Historical harness `src/lib.rs:125` in probe crate.

Fixed-seed malformed-edit differential: JS 5/180 mismatches, TypeScript 26/180, Python 0/180, generated Go 0/180. After mismatch, reset session from current source to limit cascade. Seed value and raw harness not supplied. Counts describe that specific seed, not production error rates. Compare status, tree, diagnostics, opaque regions and metadata; do not treat no-op special case as a complete fix for diagnostic ownership/recovery reuse.

### L2-F02 — unbound pre-parsed source artifacts

**Reported behavior REPRODUCED; verdict CONTRACT-AMBIGUOUS** if API intends trusted-caller precondition. No ordinary valid call-path mismatch proven.

- `ApplicationRuntime::open_with_parsed`: parse C `void stale_name() {}` and supply its result with same-length source `/////fresh_name     `. Fresh parse of current source has no declaration, but runtime declarations return `fresh_name`.
- `WorkspaceIndex::upsert_parsed`: parse Rust `fn stale_name() {}` and supply source `///fresh_name` (as reported; verify exact byte lengths/fixture on reconstruction). Lookup returns `fresh_name`; context subsequently rejects with `SourceMismatch`.

Source at snapshot: `src/application/runtime.rs:85`, `src/application/workspace/index.rs:119`; historical harness `src/lib.rs:97,75`. Clarify API preconditions, validate source/language/plan/revision provenance as applicable, avoid stale artifacts from async work. Prefer one coherent boundary rather than duplicating validation machinery. Recheck L5-F02 below.

### L2-O1 — mixed-document and source-map observations

- Vue `parse_mixed` document status `Complete`, style region `result=None`, `unsupported="style_embedded_language_not_qualified"`. Region reports uncertainty; top-level status meaning must be defined before calling false completeness.
- Zero-width span at boundary of two source-map segments maps to end of preceding segment. Following segment is also plausible; no defined side convention was established, so not a demonstrated bug.
- Random malformed input: 150 inputs x 13 frontends; no observed panic and tree widths equal source lengths. This does not prove schema/status/diagnostics correctness.

Source: `src/engine/mixed.rs:43`, component parser:39.

## 3. L3 — system-level executable probes

Snapshot: `7afb426f3d1804b2052428dc67e4b24f3e801cb9`. Same historical temporary probe crate, harness `src/lib.rs:339` and `:432`. Helper protocol suite 42/42 PASS. No source edits.

### L3-F01 — cross-capability coverage inconsistency and retry short-circuit

**Reported REPRODUCED behavior; coverage/publication concern.** Use `Service::new_scaled`, 100 C files, each with 25,000 unique usage names.

- Helper workspace stats: 100/100 files indexed; search finds declaration in `file_099.c`.
- Standalone `RelationshipIndex` using same scale limits hits `RetainedBytesLimit` at `file_086.c` after 86 files; retained bytes before rejection 133,310,191 (near 128 MiB).
- Same-source `sync_paths` reports 0 updates. `sync` last file returns `relationship_delta.coverage_uncertain=true`.
- Workspace logical budget 320 MiB; relationship budget 128 MiB. On relationship update failure helper removes relationship path but returns WorkspaceIndex outcome. Subsequent `sync_index_path` early returns when workspace index says source unchanged. `register_paths` and helper stats report workspace index, not equivalent relationship count/coverage.

Source: `integrations/pi-helper/src/service.rs:334,190`, `integrations/pi-helper/src/workspace.rs:132,319`, `src/application/relationship/index/storage.rs:119`.

Do not conflate standalone 86-file observation with a direct measurement of helper relationship count. Missing capability and unchanged-source early return are established as reported. Failure to recover after capacity is freed is an inference; the capacity-release-then-retry variant was not run. Investigate capability-specific freshness/coverage and recovery rather than forcing both stores into one transaction by default.

### L3-F02 — batch error after prefix commit

**Reported REPRODUCED behavior; transaction verdict depends on contract.** `sync_paths` with `src/valid.c` (`void target() {}`) then `src/too_large.c` (one byte over scale source limit). RPC `ok=false`, `source_limit`, but subsequent search finds `target` in first file. `sync_paths_inner` loops, applies paths, then propagates error without per-path outcomes or rollback. `integrations/pi-helper/src/workspace.rs:26`.

Potential T6 conflict if all-or-nothing promised. Partial commit can be valid if explicit per-path outcomes and recovery semantics are provided. Do not impose full-workspace snapshots/rollback without contract and cost evidence. Repeated at L5-F04.

## 4. L4 — independent audit with source-audit v1.0

Snapshot: `7afb426f3d1804b2052428dc67e4b24f3e801cb9`. Temporary clone used because `git worktree add` failed on read-only `.git/worktrees`; source pinned and clean. Unrelated working-tree HEAD metadata observed, no newer source inspected. Helper probe `/tmp/code-outline-audit-probe/src/main.rs`, manifest adjacent, target `/tmp/code-outline-audit-target` (historical only).

### L4-F01 — rejected index revision causes false Pi Code Guard block

**Reported high severity when triggered; helper behavior REPRODUCED, extension block inferred from source (no TS extension end-to-end run).** Start `export function alpha() {}`; sync name changed to 513 `n` characters, over profile name limit 512 bytes. Runtime document commits source; workspace index rejects `name_limit` but publishes revision.

```text
control: accepted context index_revision=1, verify_index_ok=true
sync: doc_revision=2, index_outcome="rejected"("name_limit"), published_index_revision=2
post-sync: verify_document_ok=true, verify_index_ok=false, verify_index_error="stale_candidate"
repeat_same_revision: ok=false, error="stale_candidate"
```

Rejected file stores FileRevision but identity 0; `source_matches` accepts only Indexed. Helper sends index_file_revision for rejected state; extension tracks any numeric revision. `verify_index` retries index, rejection updates revision, returns stale_candidate; old extension turns any preflight failure into block=true. Source: `src/application/workspace/index.rs:384,408`, `integrations/pi-helper/src/service.rs:729,660`, `integrations/pi/extension.ts:779,757`. Existing rejected registration test `integrations/pi-helper/tests/protocol.rs:1215`; external stale test `integrations/pi/extension.test.ts:491` did not combine accepted -> rejected sync -> preflight. Distinguish source revision from candidate availability. Candidate revision only valid when accepted (one proposed minimal solution); still block genuine source integrity conflict. Re-evaluate current extension because earlier research changed error policy.

### L4-O1 — filesystem symlink check/use race

**SOURCE-CONFIRMED check/use window; race NOT REPRODUCED.** `resolve_path` checks components, returns path. `load_source` checks metadata, opens/reads, canonicalizes path after read. A concurrent writer may replace path between checks/open, then replace back before final canonicalization; reading outside root is conditional hypothesis, not executed exploit. Static symlink rejection test is insufficient to establish race safety. Source: `integrations/pi-helper/src/workspace.rs:270,224`. Consider root-relative handle-based open with appropriate no-symlink policy where threat model requires it. Verify using disposable files only; never read real secrets or production data.

### L4 verification limits

Application runtime/workspace/relationships/intelligence 37 tests PASS; helper protocol/process 45 PASS as reported; core_engine/core_language_regressions 21 PASS. `core_grammar_coretree_stress` stopped after first test passed, second unfinished. No full checks, grammar-dev suite or TypeScript extension tests (node_modules missing). Cancellation probe grammar-dev with equal-length edit found no mismatch; sampled rename probes no mismatch. Offline Cargo after initial index attempt. Semantic search cancelled. No source modifications.

## 5. L5 — independent audit with source-audit v2.1.0 on research branch

Snapshot: `2c3522528a189da34fd986380eb6fb2f810c160d`. Only source and four canonical docs used as evidence; no prior audit reports read. Historical output `/tmp/code-outline-audit-2c35225-output/{findings,probes,ledger.md}`. Two reproduced defects, two contract ambiguities.

### L5-F01 — trivia tail fast path retains stale relationship facts

**High, REPRODUCED.** Byte-only trivia predicate accepts Python `//` within line-continued expression and `//` within JavaScript template literal. Fresh extraction sees `new_name` / `call_new`, cached relationship facts retain `old_name` / `call_old`; compact index retains old names too. Helper `sync` reports success, new revision, `complete`, `observed_is_current=true`, no coverage uncertainty. Exact full fixture text not included in supplied summary; reconstruct using described contexts (do not label reconstructed fixture original). Downstream missed affected locations or retained candidates are plausible; a specific missed live check was not demonstrated.

Source: `src/application/relationship/mod.rs:85` (`trivia_only_tail_change`, `trivia_only`); `src/application/relationship/workspace/active.rs:48`; `src/application/relationship/index.rs:339`; `integrations/pi-helper/src/service.rs:839`. Historical finding `F-01-tail-reuse.md`.

Mechanism: shared application/relationship predicate checks bytes without language-owned lexical state; `//` accepted for Python and suffix may begin in a template/multiline context. Reuse updates provenance/revision without recomputing facts. Investigate semantic/reuse authority and full equivalence across paths, not simply a language exception. Related design pattern to Astra's identifier reuse defect and L2 diagnostic reuse (not established as identical root cause).

### L5-F03 — PhysicalSource / VirtualDocument aggregate request budget exceeded

**Medium, REPRODUCED.** Two included ranges each consuming exactly 108 tokens, `max_tokens=108`: physical/virtual dispatch uses full per-range limit then aggregates, 216 tokens consumed, `ResourceExceeded`. SelectedRanges shares one parse budget and stops at 108; whole-range control completes at 108. Full fixture not supplied; reconstruct equivalent range workload. Source `src/engine/mod.rs:165` (`parse_physical_ranges`), per-range `parse(... request.limits)` then `work.merge` and aggregate checks. Historical finding `F-03-physical-range-budget.md`.

Returning ResourceExceeded after overshoot does not enforce request work bound. Evaluate budget ownership for tokens/steps/nodes and other composition paths, distinguishing additive work from maximum depth and other non-additive limits. Not a claim every budget field has been reproduced failing.

### L5-F02 — pre-parsed source binding persists

**Medium, CONTRACT-AMBIGUOUS**, behavior reproduced. ParseResult of Rust `fn oldfn() {}` paired with same-length `// hello!    `; runtime and WorkspaceIndex publish candidate `hello`, while fresh parse has no declaration. Caller may be obligated to supply corresponding artifact, but boundary does not describe/check it. Source `src/application/runtime.rs:90`, `src/application/workspace/index.rs:121`. Historical finding `F-02-parsed-source-binding.md`. Same class as L2-F02; not a separate independent root-cause count.

### L5-F04 — batch partial publication persists

**Low, CONTRACT-AMBIGUOUS**, behavior reproduced. First file indexed, second exceeds source limit; `sync_paths` returns `ok=false/source_limit`; search finds first file's candidate. `register_paths` same input returns `ok=true` with per-file outcomes. Source `integrations/pi-helper/src/workspace.rs:31`. Historical finding `F-04-batch-publication.md`. Same class as L3-F02; reconcile atomic vs partial-result contract.

### L5 verification and positive evidence

Five successful test commands, 135 tests total: relationship/runtime/live checks 28; incremental lexer 16; helper protocol/process 47; workspace 13; core engine/advanced 31. Runtime probe cancellation and token exhaustion preserve committed revision, mark observation non-current, allow next operation success. Range-budget probe covers PhysicalSource, VirtualDocument, SelectedRanges and whole-range control. 9 probe executable runs, 5 test commands, reported Cargo compile/run 40.8 seconds (NOT total audit time). Two initial builds hit disk quota, retried after cleaning audit target; online DNS failed, offline afterward. No full cargo test, tools/check.sh, Clippy, analysis, grammar-dev qualification, TS extension tests or benchmark. Generated grammar, mixed regions and full language/context matrix not deeply drilled. Temporary `.zvec-grep/` untracked sidecar from search setup provided no evidence. No source/docs edits.

## 6. Suggested current-branch research use (handoff synthesis, not Luna verdict)

Treat historical audit evidence as a set of counterexamples and design observations, not as a compulsory gate or fixed worklist. Record current snapshot and select targeted revalidation with expected oracle. Keep duplicates grouped. For each selected finding record reproduced-current / no-longer-reproduced in tested scope / contract ambiguity / not yet verified, and evidence. Do not declare a whole class eliminated merely because one historical input passes.

Recurring questions worth investigating across the system:
- Who can certify language-aware reuse, including recovery diagnostics, trivia and incremental facts? Can shared language-owned evidence eliminate duplicated heuristics?
- Who owns total request budgets across subparses, matching, traversal and other execution paths?
- How are observed source, analyzed artifacts, source identity, candidate validity and per-capability coverage bound to compatible revisions/views?
- How do independently limited stores expose partial acceptance and retry when source bytes are unchanged? What does batch publication promise to clients?
- Can computation/representation changes remove multiple failure patterns while reducing actual integrated cost? Are existing fingerprints/projections sound for all observable consumers?

Preserve T1–T10, product gates, historical verdicts and branch discipline. M32 remains OPEN unless owner deliberately changes it through established qualification. No merge or new milestone authorized by this handoff. Research may continue independently even if historical harnesses cannot be recovered; report evidence limits and reconstruct probes where valuable. Do not copy unsupported claims into canonical documentation as verified current behavior.
