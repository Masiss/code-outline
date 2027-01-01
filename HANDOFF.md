# Development handoff

## Checkpoint

- Date: 2027-01-01; branch: `research/system-wide-core`; source baseline:
  `8a1ff46` (`fix: restrict localized root-wrapper flattening to generated
  validation`).
- Local commits since `b8a9785`: `a89d33a` (fact-stage work counters and
  same-request mixed region reuse), `0f39da1` (localized recovered
  reconstruction plus lexer/component recovery hardening), `7dc4d41`
  (component localized-region raw token boundary mapping), `2dcc001`
  (generated JS/Python localized recovery), `ad24d53` (region-boundary overrun
  retry through suffix), `5d2ee45` (retain old lex document for subdivided
  trees), `763ad3c` (Clippy reborrow fix), `8b9e363` (JS/TS region-owned
  validation findings), `599a5ba` (recovered Python zero-width token
  alignment), `6a77a85` (JS/TS safe prefix-boundary trimming), `dd53fd7`
  (clean component prefix reuse boundaries), `d1f3f1a` (carried region-external
  lexer recovery diagnostics), `1ac51ad` (bounded C++ GLR pending branches and
  control headers), `e143b49` (package grammar metadata reclamation),
  `b6408b1` (generated validation-finding localization), `4d9347d` (owned
  package runtime metadata), `9596ba5` (owned language specs and
  automatic-semicolon metadata), `8a1ff46` (generated-only localized
  root-wrapper flattening) and plan/ADR records `8983cce`, `4687ffb`,
  `70e4f41`, `6bbce8c`, `b20a29b`, `4e8692d`, `a6fc33e`, `1f01a9a`, `cdb2837`,
  `66c2c3c`, `19bdec5`, `892f235`, `f935693` and `b5cc3a1`.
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
  available for boundary mapping. JavaScript/TypeScript validation findings
  (repeated-at-sign diagnostics emitted in lexed/item diagnostics) are
  region-owned and stay localized, with parser state reset when force-fresh
  applies. Recovered Python trees that add synthetic zero-width leaves while
  preserving raw zero-width tokens retain the old lex document and align
  root-child boundaries by walking leaves against raw tokens. JS/TS can trim
  leading reused items until the prefix boundary is non-dirty and
  recovered/error items remain unsafe. Region-external lexer recovery
  diagnostics are accepted into localized results only when they exactly match
  carried old diagnostics shifted with the edit; other outside diagnostics
  still fall back conservatively. Latest exposed development fallback counts
  are **0 recovered-state fallbacks across all 11 languages and no remaining
  `max_glr_branches` rollbacks**. C++ conditional-header GLR forks resolve
  dead shift branches immediately and exclude control-flow keywords from
  function headers. Generated validation findings localize with canonical
  fresh-document tree shape via validation-aware item parsing and wrapper
  flattening. Lazy package compilation now builds `GrammarMetadata` from the
  owned validated grammar for the artifact-build call rather than leaking it
  process-static; terminal lookup keys are owned. Runtime-loaded packages now
  own their `PackageData` payloads via a `PackageView` compilation view,
  their `LanguageSpec` (schema entries and identifiers use borrowed-or-owned
  `Cow` storage), terminal metadata, production tables, recovery arrays and
  automatic-semicolon boundary arrays. `Frontend::spec()` and
  `GeneratedEntryAdapter::spec()` borrow from the frontend/adapter instead of
  requiring `'static`; result/evidence language ids are `Cow`. Resolving a
  package no longer leaks extra kinds or temporary terminal specs, generated
  tables are regenerated through `grammar_codegen`, and no `Box::leak` remains
  in engine production source. Built-in registry schemas remain intentionally
  static; runtime package metadata is reclaimed with its registry. See
  [ADR-20270101](docs/adr/ADR-20270101-owned-language-spec-metadata.md).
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

- Canonical `tools/check.sh` on `8a1ff46` exited 0 (run `r26`): rustfmt,
  architecture rules, all seven Clippy profiles, default/analysis/application/
  application-serde suites, grammar-dev frontend/declaration conformance,
  application+grammar-dev Core/vertical-role conformance, release grammar
  qualification (7/7) and package-list hygiene passed. Log:
  `.cache/core01-gate-20270101-r26.log`, SHA-256
  `2cdee168ae720769a22f198ed906cfb4ee5f1b1459e8ac1b861098db4c1cfe2e`.
  Earlier `r25` on `9596ba5` passed with SHA-256
  `307757ba2e252647947905212de4ea147b17cd3f96801d7a00f7c193eb526571`, `r23`
  on `4d9347d` with
  `193a98e257258e5a62dfbd97334e8b7943e0e8f7bed58e6e44f794086768e7ad`, `r22`
  on `b6408b1` with
  `9d22a1b58cab277e058cb48ea4c188e626169c8fbfe03b91473e64cb03522e1e`, and
  `r21` on `e143b49` with
  `bb1031277145d5ee0bd6ac9aff547f0a585bc8ced3b924c8baeb601b3f04e3a6`;
  intermediate `r24` failed Clippy and was superseded by `r25`.
- Targeted metadata checks passed on `9596ba5`: `package_loader` (3 tests,
  including owned schema/policy discovery assertions), `package_validation`
  (5), `generated_frontend_coverage` (11 passed, 1 ignored),
  `generated_declaration_lowering` (4), `review_20261228_regressions` (49),
  `core_research_regressions` (19), `generated_javascript_asi`,
  `core_grammar_coretree_frontend` (9), `core_grammar_stage6_qualification`,
  `core_grammar_session_checkpoint`, and `architecture_rules` (5). Clippy
  `grammar-dev` and `application,grammar-dev` all-target profiles passed.
- The non-canonical `core_grammar_coretree_stress` suite passes on `8a1ff46`
  (8/8, including language-neutral recovery/reuse and real-JS incremental
  reuse); the prior wrapper-flattening shape mismatch was fixed in
  `localized/region.rs` by limiting flattening to validation-synthesizing
  generated frontends.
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

- Exposed development recovered-state fallbacks and C++ `max_glr_branches`
  rollbacks are now zero across all 11 languages. Remaining in-scope work:
  parser and coverage residuals, broader Core L2–L4 and
  performance/qualification evidence, and externally blocked formal
  qualification pins/references.
- Resolve or explicitly retain parser recovery/coverage residuals under the
  frozen denominator; exposed C++ Catch2 macro-body and JavaScript UMD function
  expression seed misses need label-scope review before parser changes. Do not
  consume or modify the formal reserve.
- Resolve qualification pin/missing-reference blockers before any formal reserve
  use.
- Runtime package metadata reclamation is complete; built-in registry schemas
  remain static by design. Keep Pi 0.2 work separate from Core 0.1 readiness.
