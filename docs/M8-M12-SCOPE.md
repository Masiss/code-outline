# M8–M12 bounded scale scope and closeout (2026-12-22)

Status: **COMPLETE within the frozen bounded scope recorded here** (candidate
qualified 2026-12-22 UTC; no full-language or Tree-sitter-parity claim).
Acceptance criteria below were fixed before final candidate qualification and
are preserved unchanged. This consolidated document was written after the
implementation candidate existed (the criteria were applied throughout
implementation and were not tuned to candidate results); the implementation
followed the M7 handoff and the overnight scale mandate to stay at the existing
11 languages.

## Non-negotiable boundaries

- Portfolio size stays at 11 languages: C, C++, C#, Go, Java, JavaScript,
  Python, Rust, TypeScript, Vue, Svelte.
- Default `outline` build stays free of grammar-dev code and Serde;
  `grammar-dev` remains opt-in; `analysis` implies `outline`; no feature-default
  change.
- Generated artifacts are regenerated, never hand-edited; existing production
  contracts (lossless/schema/range/source-map/projection/recovery/incremental
  parity/resource limits) are not weakened.
- No performance/optimization claim is made; M5 Gate C/F2/F3 remain OPEN/NOT
  PASS and are not waived or silently requalified.

## Frozen gates

| Phase | Frozen acceptance gate | Closeout result |
|---|---|---|
| M8 | Language-package validation rejects syntax token kinds not covered by package token mapping or fallbacks; existing packages remain fresh; shared declaration lexer deduplicates C/C++/Java logic. | PASS: package validation test covers unbound-token rejection + fallback binding; generated tables freshness and existing suites pass; C/C++/Java use shared `decl_common`. |
| M9 | C, C++, Java subset frontends pass conformance (FullSyntax/Surface/Outline Complete, 0 diagnostics, valid schema/lossless) and frozen 12-file corpora satisfy document invariants, FullSyntax Complete >= 9/12 each, recovery lossless with explicit diagnostics and reachable later declarations, incremental parity across all plans, structural member queries. | PASS: conformance all plans Complete/0 diag; frozen corpora 12/12 document Complete each; all embedded/document invariants and incremental/recovery gates pass. |
| M10 | `engine::mixed` exposes document regions, embedded parse results, source mapping and query routing; mapped embedded spans translate to original source spans; limits/errors propagate unchanged. | PASS: `parse_mixed`, `map_selected_span`, `query_embedded`, `query_document` tested across Vue/Svelte; region spans map exactly; source limits enforced; unsupported syntax is explicit. |
| M11 | Vue and Svelte document frontends parse template/script/style structure over the shared component lexer/parser; conformance components Complete/0 diag all plans with embedded script Complete and explicit unsupported template/style reporting; frozen 12-file Vue and 12-file Svelte corpora keep all document/embedded invariants, document FullSyntax Complete >= 11/12 each; malformed embedded script does not destroy independent regions; unclosed regions Recovered lossless with diagnostics; boundary/attribute/content edits converge and reroute. | PASS: conformance Complete/0 diag all plans; frozen corpora 12/12 document Complete each (Vue script 10/12 Complete, Svelte 12/12, all incomplete embedded results carry explicit diagnostics); all invariants, recovery, routing and incremental gates pass. |
| M12 | Coherent 11-language framework audit fixes concrete consolidation issues; `frontend_for_language` maps all qualified engine frontends under `grammar-dev`; architecture/clippy/default/analysis/grammar-dev/no-default checks pass; canonical docs and evidence reconciled. | PASS: registry mapping for all 11 languages under `grammar-dev` (JS/Python/TS only in default); `tools/check.sh` (399 passed/4 ignored across sections), full grammar-dev (335 passed/25 ignored), no-default check, architecture rules, clippy and deslop (0 diagnostics) pass; docs/evidence updated. |

## Corpus and oracle provenance

- M9: `tests/fixtures/m9/corpus/{c,cpp,java}/` — 12 real-world files each,
  provenance in `SOURCES.md`, hashes in `SHA256SUMS`; independent oracles in
  `tools/java_parse_oracle.java` and system C/C++/Java compilers; raw oracle
  logs under `.cache/overnight-20261222/m9-oracle/` (ignored).
- M11: `tests/fixtures/m11/corpus/{vue,svelte}/` — 12 files each (Vitepress
  1.6.4 theme components, MIT; llama.cpp UI components, MIT); provenance and
  hashes in the fixture directory; independent oracles
  `tools/vue_parse_oracle.mjs` (`@vue/compiler-sfc`) and
  `tools/svelte_parse_oracle.mjs` (TypeScript compiler API + independent
  region state machine); logs under `.cache/overnight-20261222/m11-oracle/`.

## Explicit limitations / non-claims

- Subset frontends remain subsets; FullSyntax Complete on these corpora is not
  a full-language or Tree-sitter-parity claim.
- Vue/Svelte template markup syntax and CSS style syntax are intentionally
  opaque/unsupported regions in this increment; embedded script parsing is
  routed through the existing JS/TS frontends.
- No performance benchmark, no M5 requalification, no M8 optimization and no
  M13 expansion was performed in this increment.
- Existing practical M6 corpus recovery and M5 Gate C debt are unchanged.
