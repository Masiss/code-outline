# M4 Working Tree — Language Packages and Third-Language Go Subset (2026-12-20)

Status: dated qualification report for the post-M3 M4 working tree. M3
(`cd13f40d7be22c52e44bc34a3bd9be775abeaef5`, tag
`m3-stabilized-framework`) remains the last release baseline. No M4 tag, commit,
publish, or production-default change was made.

## 1. Scope and outcome

This milestone increment moved language-owned representation out of duplicated
per-frontend generated glue into declarative language packages and proved the
shared package/document/session/projection path with a third real language
subset.

Implemented outcomes:

- **Declarative language packages.** `grammars/{js,python,go}_subset.gr` carries
  inline production annotations (`%node`, `%transparent`,
  `%transparent_or`); `grammars/{js,python,go}_subset.pkg` carries schema
  extensions, terminal token-kind/literal bindings and fallbacks, recovery
  policy, flattened wrapper kinds, and package identity.
- **Static package artifacts.** `grammar/parse/` parses annotated grammars,
  `grammar/codegen/package/` resolves manifests, `grammar/codegen/emit.rs`
  emits tables plus package metadata, and `grammar/semantics/build.rs`
  constructs and validates one immutable `GeneratedArtifacts` bundle per
  frontend. `grammar/runtime/package.rs` owns runtime package data and is
  re-exported as `grammar::package`.
- **Shared generated plumbing.** `frontends/generated.rs` provides shared token
  mapping; generated frontends share `parse_generated_document_with`,
  validated-entry reuse, checkpoint/session hooks, and projection cut
  ownership. Duplicated JS/Python `production_binding.rs` and
  `wrapper_kinds.rs` files were removed in favor of emitted package metadata.
- **Third language: Go subset.** Added `src/engine/frontends/go/` with a
  lossless automatic-semicolon-insertion lexer and incremental lex states,
  item boundary/cut scanner, projection cuts, session checkpoints, schema, and
  generated frontend `go-generated`. The subset covers package/import
  declarations, const/var/type declarations, structs/interfaces, functions and
  pointer-receiver methods, slices/maps/struct composite literals, and common
  control flow. Unsupported Go constructs remain lossless and explicitly
  non-Complete/diagnostic.
- **Go ambiguity resolution.** Composite literals use an explicit bounded-GLR
  conflict on `primary` (`IDENT` vs `IDENT LBRACE ...`) because Go's parenless
  control headers put a block-shift lookahead on `{` after expressions, which
  shadows contextual `LBRACE -> LBRACE_OBJECT` fallback. Clean fixtures still
  export one accepted tree; the declared conflict is not hidden.
- **Independent Go oracle.** Added `tests/go_oracle_qualification.rs` using the
  standard `go/parser` to compare top-level declaration kinds, names, and byte
  offsets for `go_supported.go`; it is ignored by default because it requires
  the Go toolchain and was run manually (PASS).

No runtime performance or memory claim is made for this increment; no matched
benchmark campaign was run. Network/plugin isolation/ABI boundaries were not
implemented.

## 2. Generated artifact facts

From `cargo run --features grammar-dev --example grammar_codegen`:

| Model | States | Terminals | Nonterminals | Productions | Dense bytes | Conflicts | Table digest |
|---|---:|---:|---:|---:|---:|---:|---|
| `js_subset_lalr` | 370 | 81 | 67 | 191 | 220186 | 1 (GLR) | `11449779575725415316` |
| `python_subset_lalr` | 357 | 90 | 84 | 217 | 249774 | 0 | `2641152455180021124` |
| `go_subset_lalr` | 381 | 66 | 54 | 171 | 183906 | 1 (GLR) | `14384118917562811353` |

`checked_in_generated_tables_are_fresh_and_roundtrip` verifies the checked-in
`generated_tables.rs` matches regenerated JS/Python/Go package outputs.

## 3. Verification

All results below are from the final source tree before documentation edits.

| Command/check | Result |
|---|---|
| `tools/check.sh` | PASS, exit 0 — 389 passed, 0 failed, 4 ignored across default/analysis test invocations; grammar-dev qualification 7/7; package hygiene OK |
| `cargo test --features grammar-dev -- --test-threads=1` | PASS, exit 0 — 295 passed, 0 failed, 22 ignored across 43 suite groups |
| `cargo check --no-default-features` | PASS, exit 0 |
| `cargo test --features grammar-dev --test go_oracle_qualification -- --ignored --test-threads=1` | PASS, exit 0 — 1 passed (requires `go` toolchain; ignored in default suite) |
| `deslop-please --allow .deslop-allow --lang rust --json` | PASS (`ok: true`, 0 diagnostics) |
| `deslop-please --allow .deslop-allow --lang rust --features grammar-dev --json` | PASS (`ok: true`, 0 diagnostics) |
| `cargo test --features grammar-dev --test architecture_rules -- --test-threads=1` | PASS — 5/5, including 600/800-line and directory-width constraints |

Go-specific tests added/updated:

- `tests/go_generated_frontend.rs` (6 tests): lossless Full/Surface/Outline
  projection contracts, generated document fast path vs canonical item path,
  incremental session parity and checkpoint resume, incremental lexer
  convergence, malformed-recovery reachability of later declarations, explicit
  gap fixture.
- `tests/real_world_frontend_coverage.rs`: Go supported/gap fixtures included
  in complete/projection contracts, incremental fresh-parse parity, gap fixture,
  and declaration inventory.
- `tests/go_oracle_qualification.rs`: independent `go/parser` declaration
  oracle.
- `tests/core_grammar_qualification.rs`: Go package freshness and round-trip
  included in the generated-table freshness test.
- Registry expectations updated for `go-generated` under `grammar-dev`.

## 4. Limits and non-claims

- Go is a bounded opt-in `grammar-dev` subset, not full Go; generics,
  variadics/multi-result signatures, labels/goto, and full expression/type
  forms are explicit gaps.
- No public plugin ABI, external package loading, or multi-agent package
  isolation was added. Language packages remain in-tree manifests compiled into
  static artifacts.
- No generated frontend was promoted to production defaults; procedural
  JS/TS/Python frontends and default feature gates remain unchanged.
- No performance benchmark or stable-host gate was closed in this increment.
- Ignored manual probes/oracles are not part of default pass counts; the Go
  oracle result was produced by an explicit run.

## 5. Reproduction

```sh
cargo run --features grammar-dev --example grammar_codegen
tools/check.sh
cargo check --no-default-features
cargo test --features grammar-dev -- --test-threads=1
cargo test --features grammar-dev --test go_oracle_qualification -- --ignored --test-threads=1
deslop-please --allow .deslop-allow --lang rust --json
deslop-please --allow .deslop-allow --lang rust --features grammar-dev --json
```
