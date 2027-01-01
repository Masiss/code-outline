# Development handoff

## Checkpoint

- Date: 2027-01-01; branch: `research/system-wide-core`; source baseline:
  `b8a9785125516ed228363c4a9a0046ad75c18a07`.
- Local commits in this checkpoint: `d00330d` (C++ conditional headers sharing
  one function body) and `b8a9785` (Pi source-integrity revalidation). Baseline
  before these was `873d93e`.
- Core 0.1 remains in progress with no overall qualification. The formal Wave 8
  reserve remains untouched and `formal_status` is `NOT_MEASURED`. No push or
  merge was performed.
- The working tree contains only watcher-generated `.zvec-grep` index
  modifications/deletions; they are unrelated and left uncommitted. Protected
  documents were not changed in these commits.

## Development state

- The C++ generated subset models mutually exclusive conditionals whose headers
  share one function body (for example libopenmpt `wmain`/`main`) with a
  recursive `function_header LBRACE function_definition` alternative and
  `group_tokens` GLR deferral. Opening braces stay lossless tokens, no source
  bytes are synthesized or duplicated, and C++ declaration lowering descends
  through nested branch definitions so each alternate header emits its own
  fact. See [ADR-20270101](docs/adr/ADR-20270101-cpp-conditional-function-bodies.md).
- Pi source-integrity blocking now follows accepted D2. The helper keeps a
  bounded revision-to-source-identity history for open documents and indexed
  files; `verify` and `verify_index` revalidate disk identity on revision
  mismatch and succeed when it matches the tracked revision identity. Only a
  confirmed source change (`stale_revision`/`stale_candidate`) or deletion
  (`not_found`) returns a blocking error. The extension block list therefore
  applies only to confirmed conflicts; helper and extension regressions cover
  reverted-source revalidation, genuine change and deletion.
- `parse_mixed` shares the request's remaining step, token, node,
  inspected-byte, recovery and diagnostic budgets across the document and
  embedded regions. Later supported regions are marked
  `parse_resource_limit_exceeded` after a resource limit and are not parsed.
- `DeclarationLowering` receives the caller's `ParseBudget`. Component script
  lowering uses remaining limits and merges nested JS/TS parse work;
  `IncrementalSession::declaration_facts` seeds the budget with current parse
  work. Fact-stage counters are still not returned, and owned `parse_mixed`
  region results are not reused by the facts path.
- Recovered JavaScript edits use document-wide parsing because that frontend
  does not own diagnostics by localized region. Go keeps localized recovered
  edits under its explicit region-diagnostic ownership contract. Incremental
  lexing recognizes matching EOF state even when no token tail is reusable; the
  in-place and out-of-place implementations agree.
- JavaScript/TypeScript object methods and inline type members, nested control
  declarations and `for` initializers lower structural facts. C and C++ retain
  alternate preprocessor payloads in the lossless declaration stream.
- `CoreTree::changed_ranges` uses updated-tree byte coordinates. Incremental
  probes compare changed ranges and token inventories alongside fresh-tree
  parity dimensions. The package loader bounds discovery and owns compiled
  frontends and parse tables; schema metadata remains process-lifetime because
  `Frontend::spec()` returns a static spec. Only JavaScript, TypeScript and
  Python route to Core without `grammar-dev`; the other eight remain
  `OutlineOnly` under ARCHITECTURE §2.1.
- Qualification adapters verify pinned command and file hashes and invoke
  through the verified candidate path. The synthetic self-test passes its Rust
  oracle smoke using a runtime-hash-checked rustfmt. Formal pin preflight
  remains blocked by clang, dotnet, rustc and rustfmt hash drift plus absent
  pinned C# compiler/reference files. No formal reserve materialization or run
  is allowed from this state.

## Verification

- Canonical `tools/check.sh` on source `d00330d` exited 0 (run `r5`): rustfmt,
  architecture rules, all seven Clippy profiles, default/analysis/application/
  application-serde suites, grammar-dev frontend/declaration conformance,
  application+grammar-dev Core/vertical-role conformance, release grammar
  qualification (7/7) and package-list hygiene all passed. The frozen generated
  C++ corpus including `libopenmpt-example-cxx.cpp` passes. Log:
  `.cache/core01-gate-20270101-r5.log`, SHA-256
  `4d7b6bc3a9f6bfbbb8aa83d9fdd6e2ab96d9655fd9c80d938762b7f458c999b3`.
- Pi source-integrity change `b8a9785` is outside the canonical crate graph:
  `cargo test --manifest-path integrations/pi-helper/Cargo.toml` passed 51
  protocol tests and 3 process tests (log
  `.cache/pi-helper-test-20270101-final.log`, SHA-256
  `a0f967f21d1fd19ee6b216c8b271126195e7ecc8a530df878fc2f075e0d251ca`);
  helper `cargo clippy --all-targets -- -D warnings` passed (log
  `.cache/pi-helper-clippy-20270101-final.log`, SHA-256
  `ce86c789cf38d257433114a43e4e9745ae3bd026d2e2ddb2a33492cfc72fe328`);
  `node --test integrations/pi/extension.test.ts` passed 17/17 (log
  `.cache/pi-extension-test-20270101-final.log`, SHA-256
  `8264b8e8b3afe206a7fa1c3c81dc1a7ed41ed392c4754b978efe1da7759f767d`).
- The full pin preflight remains blocked; formal reserve access was false and
  its status remains `NOT_MEASURED`. No qualification self-test or evaluator
  contract was weakened.

## Remaining work

- Same-request `parse_mixed` region-result reuse for declaration facts and
  fact-stage work-counter reporting remain open; keep them request-scoped and
  avoid a global cache.
- Resolve or explicitly retain parser recovery/coverage residuals under the
  frozen denominator; exposed C++ recall and Gate B/C/D/E/F/G formal evidence
  remain open. Do not consume or modify the formal reserve.
- Resolve qualification pin/missing-reference blockers before any formal reserve
  use.
- Keep Pi 0.2 release-gate work separate from Core 0.1 readiness; D2 blocking
  behavior is implemented, but the independent Pi product gate is not
  established.
