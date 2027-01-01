# Development handoff

## Checkpoint

- Date: 2027-01-01; branch: `research/system-wide-core`; source baseline:
  `581ea42b14ffd78471b209a47faee9020d7f1b63`.
- Core 0.1 remains in progress with no overall qualification. The formal Wave 8
  reserve remains untouched and `formal_status` is `NOT_MEASURED`.
- The user explicitly authorized a local commit of all current tracked and
  untracked changes, including protected-document contents and `GOAL.md`.
  The consolidated scope is committed locally, including protected-document
  contents that were not edited during this checkpoint and the 146 MiB
  `.zvec-grep` index. The current branch also contains the qualification-tooling
  follow-up described below. No push or merge was performed.

## Development state

- `parse_mixed` shares the request's remaining step, token, node,
  inspected-byte, recovery and diagnostic budgets across the document and
  embedded regions. Later supported regions are marked
  `parse_resource_limit_exceeded` after a resource limit and are not parsed.
- `DeclarationLowering` receives the caller's `ParseBudget`. Component script
  lowering uses remaining limits and merges nested JS/TS parse work;
  `IncrementalSession::declaration_facts` seeds the budget with current parse
  work. Fact-stage counters are still not returned, and owned `parse_mixed`
  region results are not reused by the facts path.
- Recovered JavaScript edits now use document-wide parsing because that
  frontend does not own diagnostics by localized region. Go keeps localized
  recovered edits under its explicit region-diagnostic ownership contract.
  Incremental lexing recognizes matching EOF state even when no token tail is
  reusable; the in-place and out-of-place implementations agree.
- JavaScript/TypeScript object methods and inline type members, nested control
  declarations and `for` initializers lower structural facts. C and C++ retain
  alternate preprocessor payloads in the lossless declaration stream. The
  generated C++ corpus currently exposes an unresolved split-function case:
  `libopenmpt-example-cxx.cpp` has mutually exclusive `wmain`/`main` headers
  sharing one body, and the generated subset emits `MissingToken` at EOF.
- `CoreTree::changed_ranges` uses updated-tree byte coordinates. Incremental
  probes compare changed ranges and token inventories alongside fresh-tree
  parity dimensions. TypeScript regression checks preserve every legacy
  declaration and require structural `ok`/`value` members from inline object
  types.
- The package loader bounds discovery and owns compiled frontends and parse
  tables; schema metadata remains process-lifetime because `Frontend::spec()`
  returns a static spec. Only JavaScript, TypeScript and Python route to Core
  without `grammar-dev`; the other eight remain `OutlineOnly` under
  ARCHITECTURE §2.1.
- Qualification adapters verify pinned command and file hashes and invoke
  through the verified candidate path so symlink wrappers keep their requested
  tool name. The synthetic qualification self-test now passes its Rust oracle
  smoke using a runtime-hash-checked rustfmt. The formal pin preflight remains
  blocked by clang, dotnet, rustc and rustfmt hash drift plus absent pinned C#
  compiler/reference files. No formal reserve materialization or run is allowed
  from this state.

## Verification

- Development receipt:
  `.cache/qualification/core-0.1-dev/20270101-1012-current-gate-cpp-branch-regression/receipt.json`,
  SHA-256 `43b927fcd1b0d99d5a1019fa936384d08c024953b87593553458aa45b16ff177`.
- Staged-scope receipt:
  `.cache/qualification/core-0.1-dev/20270101-1018-restaged-current-scope/receipt.json`,
  SHA-256 `09b73b1b1f6316810cb7779e3e4dd33422d854c8165d9b439c42c40b19c8bb31`.
- Qualification-tooling receipt:
  `.cache/qualification/core-0.1-dev/20270101-1033-synthetic-oracle-selftest-shim/receipt.json`,
  SHA-256 `25356cd569f03322987c62a856172c0776249972a0060b8e6c6d545bb09c4d81`.
- `core_diagnostic_session`: 11 passed; `core_incremental_lex`: 15 passed;
  `core_incremental_inplace`: 3 passed; grammar-dev `go_generated_frontend`:
  9 passed.
- Canonical `tools/check.sh` log:
  `.cache/core01-gate-20270101-r4.log`, SHA-256
  `7f2ba8585ad42d42d4f5060dd3d1254afb06737b0f979190e45a34fead2053b1`.
  Rustfmt, architecture rules (5/5), all seven Clippy profiles, default,
  analysis, application, application-serde, and the Go grammar-dev suite
  passed. The gate then failed in
  `language_grammar_expansion::frozen_generated_corpora_parse_completely_losslessly`
  on C++ `libopenmpt-example-cxx.cpp`, byte 5727. Remaining grammar-dev
  conformance, application+grammar-dev conformance, release grammar
  qualification and package-list checks were not reached. No repository-wide
  PASS is established.
- The full pin preflight remains blocked; formal reserve access was false and
  its status remains `NOT_MEASURED`.
- Qualification self-tests pass with the local runtime-hash shim test; the
  exact pinned environment still fails closed on four command hashes and two
  missing C# files. The frozen pin manifest and formal contract are unchanged.
- `git diff --cached --check` reports trailing whitespace from generated
  RocksDB `OPTIONS-*` files inside `.zvec-grep`; the staged diff check excluding
  that generated index passed. The final local commit includes the watcher
  refresh that arrived during staging because the user explicitly requested
  every current untracked file.

## Remaining work

- Resolve the C++ branch-shared function-body representation while preserving
  alternate branch declarations and the frozen corpus denominator. Do not
  change the accepted branch-retention decision or weaken completeness tests.
- Re-run the full canonical gate after that root fix; investigate subsequent
  tiers only from a stable source tree.
- Same-request `parse_mixed` result reuse and reporting fact-stage work remain
  open; keep this request-scoped and avoid a global cache.
- Resolve the qualification tooling pin/missing-reference blockers before any
  formal reserve use. Keep the reserve untouched.
