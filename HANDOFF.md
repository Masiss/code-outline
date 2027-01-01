# Development handoff

## Checkpoint

- Date: 2027-01-01; branch: `research/system-wide-core`; source baseline:
  `0f39da1ea1a6e44b601d0cb2e33a64c0f0b3b626`.
- Local commits since `b8a9785`: `a89d33a` (fact-stage work counters and
  same-request mixed region reuse) and `0f39da1` (localized recovered
  reconstruction plus lexer/component recovery hardening).
- Core 0.1 remains in progress with no overall qualification. The formal Wave 8
  reserve remains untouched and `formal_status` is `NOT_MEASURED`. No push or
  merge was performed.
- The working tree contains only watcher-generated `.zvec-grep` index
  modifications/deletions; they are unrelated and left uncommitted. Protected
  documents were not changed.

## Development state

- `DeclarationFacts` returns cumulative fact-stage work counters across tree,
  session, diagnostic and recovered-tree APIs. `MixedDocument::declaration_facts`
  reuses owned embedded region parses within the same request, keyed by source
  identity, span, language and plan; no cross-request cache was added.
  `SourceIdentity` moved into `engine::source` and is re-exported by the
  application layer.
- Recovered JavaScript/TypeScript, Python and Vue/Svelte component sessions
  localize non-overlapping edits: the driver absorbs contiguous dirty
  (`ERROR`/`RECOVERED`/`PARTIAL`/`CONTEXT_SENSITIVE`) top-level boundary items
  so cross-item lookahead diagnostics are regenerated, retains reuse of clean
  prefix/suffix items, and falls back to conservative parsing if a diagnostic
  straddles a reuse/reparse boundary. See
  [ADR-20270101](docs/adr/ADR-20270101-recovered-region-diagnostic-ownership.md).
- JavaScript lexer checkpoints encode whether the byte before a token boundary
  is `@`; component incremental lex checkpoints include marker and close-tag
  lookahead examined while producing earlier tokens. Vue/Svelte template
  validation now emits an unexpected-token diagnostic and advances past stray
  tag slashes instead of looping. Randomized lexer/session parity and targeted
  regressions cover these paths.
- Earlier state remains: C++ conditional headers sharing one body use nested
  branch `function_definition` nodes with `group_tokens` GLR deferral; Pi
  source-integrity blocking follows accepted D2; mixed parsing shares request
  budgets and skips later regions after limits; `parse_mixed` embedded regions
  are request-scoped; CoreTree changed ranges use updated-tree byte coordinates.
- Qualification adapters verify pinned command/file hashes before invocation
  and run through the verified candidate path. Formal pin preflight remains
  blocked by clang, dotnet, rustc/rustfmt hash drift and missing pinned C#
  compiler/reference files; no formal reserve materialization or run is allowed.

## Verification

- Canonical `tools/check.sh` on `0f39da1` exited 0 (run `r9`): rustfmt,
  architecture rules, all seven Clippy profiles, default/analysis/application/
  application-serde suites, grammar-dev frontend/declaration conformance,
  application+grammar-dev Core/vertical-role conformance, release grammar
  qualification (7/7) and package-list hygiene passed. Log:
  `.cache/core01-gate-20270101-r9.log`, SHA-256
  `719f991fbcc078b85353ae7d5c8d5bdad4a58348b761c95d8a3b7d1e40c95fd5`.
- Earlier receipts: `r5` for `d00330d` (SHA-256
  `4d7b6bc3a9f6bfbbb8aa83d9fdd6e2ab96d9655fd9c80d938762b7f458c999b3`), `r6`
  for `a89d33a` (SHA-256
  `f62efec05deb12cd5194cb079ff4fd2fa74278dd3b5358194880bddaa8625cdf`).
  Pi helper/extension suites and helper Clippy were verified separately for
  `b8a9785` and are outside the canonical crate graph.
- The full pin preflight remains blocked; formal reserve access was false and
  its status remains `NOT_MEASURED`. No qualification contract, oracle or
  denominator was weakened.

## Remaining work

- Continue reducing `recovered_state_conservative` fallbacks under
  ARCHITECTURE §3.3 now that localized recovered reconstruction is available
  for JS/TS/Python/components; investigate the remaining Svelte
  checkpoint-boundary mismatch separately.
- Resolve or explicitly retain parser recovery/coverage residuals under the
  frozen denominator; exposed C++ Catch2 macro-body and JavaScript UMD function
  expression seed misses need label-scope review before parser changes. Do not
  consume or modify the formal reserve.
- Resolve qualification pin/missing-reference blockers before any formal reserve
  use.
- Package metadata still requires process-lifetime storage while
  `Frontend::spec()` returns `&'static LanguageSpec`; package artifact lifetime
  reclamation is partial. Keep Pi 0.2 work separate from Core 0.1 readiness.
