# Development handoff

## Checkpoint

- Date: 2027-01-01; branch: `research/system-wide-core`; source baseline:
  `763ad3c` (`fix: use option as_deref_mut for localized parser state`).
- Local commits since `b8a9785`: `a89d33a` (fact-stage work counters and
  same-request mixed region reuse), `0f39da1` (localized recovered
  reconstruction plus lexer/component recovery hardening), `7dc4d41`
  (component localized-region raw token boundary mapping), `2dcc001`
  (generated JS/Python localized recovery), `ad24d53` (region-boundary overrun
  retry through suffix), `5d2ee45` (retain old lex document for subdivided
  trees), `763ad3c` (Clippy reborrow fix) and plan/ADR records `8983cce`,
  `4687ffb` and `70e4f41`.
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
- Component template trees subdivide raw template-content tokens into
  additional green leaves, so localized reconstruction now maps root-child byte
  boundaries to raw lexer token indices when the old lex document remains
  available and every raw token has positive width; the existing leaf-count
  path remains for in-place lexing and zero-width raw tokens. This reduces the
  exposed development preflight `recovered_state_conservative` fallbacks to
  Vue 2 and Svelte 1 (from 120/108), while preserving fresh-tree/diagnostic
  parity. Generated JavaScript and Python also opt into region-owned localized
  diagnostics, matching the other generated frontends. When a recovered edit
  re-parses an item across the old region end, the driver retries through end of
  document and retains prefix reuse; trees that subdivide raw tokens (component
  templates, JSX/TSX) force out-of-place lexing so the old document remains
  available for boundary mapping. Latest exposed development fallback counts
  are JavaScript 4, TypeScript 21, Python 13, Svelte 1, Vue 2, C 4, C++ 7
  recovered plus 15 resource-limit rollbacks, Rust 0; Java/C#/Go 0.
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

- Canonical `tools/check.sh` on `763ad3c` exited 0 (run `r13`): rustfmt,
  architecture rules, all seven Clippy profiles, default/analysis/application/
  application-serde suites, grammar-dev frontend/declaration conformance,
  application+grammar-dev Core/vertical-role conformance, release grammar
  qualification (7/7) and package-list hygiene passed. Log:
  `.cache/core01-gate-20270101-r13.log`, SHA-256
  `a3ff19419995c80d6fc11dc7755b01eb59f4b417dac43aa2e5e6cc9d993c7de6`.
  Earlier `r11` on `2dcc001`, `r10` on `7dc4d41` and `r9` on `0f39da1`
  passed with receipts in `.cache/core01-gate-20270101-r9.log` through `r11`.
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
  ARCHITECTURE §3.3. Remaining exposed development fallbacks include JS/TS
  error-fix inserts with document-validation findings, Python error-fix
  removals, and C++ recovered edits; C++ also has 15 rolled-back
  `max_glr_branches` resource-limit results the probe currently labels
  unclassified (the C++ Catch2 amalgamated source exceeds the default GLR
  branch limit even on fresh parse).
- Resolve or explicitly retain parser recovery/coverage residuals under the
  frozen denominator; exposed C++ Catch2 macro-body and JavaScript UMD function
  expression seed misses need label-scope review before parser changes. Do not
  consume or modify the formal reserve.
- Resolve qualification pin/missing-reference blockers before any formal reserve
  use.
- Package metadata still requires process-lifetime storage while
  `Frontend::spec()` returns `&'static LanguageSpec`; package artifact lifetime
  reclamation is partial. Keep Pi 0.2 work separate from Core 0.1 readiness.
