# Core 0.1 — Owner-delegated technical decisions and reserve preflight (2026-12-29)

**Type:** dated decision and verification record (non-normative). Normative
sources remain [PRODUCT.md](../../PRODUCT.md), [DESIGN.md](../../DESIGN.md),
[ARCHITECTURE.md](../../ARCHITECTURE.md), [AGENTS.md](../../AGENTS.md).

## 1. Delegation and fixed constraints

The owner delegated all pending technical decisions to DS while preserving
canonical contracts, mandatory targets, gate thresholds and independent holdout
independence. No merge to main, release publication or gate lowering is
authorized or performed.

## 2. Decisions recorded

1. **C/C++ oracle configuration:** pinned clang remains the primary syntax
   oracle. When clang abstains solely because project headers/configuration are
   unavailable, the pinned Tree-sitter C/C++ grammar must parse the file without
   syntax errors before it enters a valid reserve corpus; clang-invalid files
   are rejected. Both oracle outcomes are recorded in manifests. Exposed
   historical manifests remain unchanged.
2. **Independent declaration extractor and matching rules:** the frozen
   `tools/qualification/tree_sitter_declarations.py` extractor (pinned
   Tree-sitter runtime/grammar libraries verified against `ORACLE-PINS.json`) is
   the independent declaration-label oracle for Gate B/C label tooling. Labels
   are matched 1-1 by language, file, name and declaration span; malformed
   intact declarations are those valid-counterpart declarations wholly inside
   the intact prefix/suffix mapped through the exact byte diff. Gate B recovery
   comparison still reports all contract dimensions separately.
3. **Reserve split:** `reserve` in `.cache/wave8/holdout/` is the validation
   split used to expose and repair implementation gaps. A disjoint
   `reserve-final` split was materialized from the frozen independent projects
   and additional pinned projects in `tools/qualification/RESERVE-SOURCES.json`,
   excluding all development and exposed/validation content hashes and using the
   refined C/C++ oracle rule above. Its labels were frozen before its parser run.
   If repairs are made after viewing `reserve-final` results, a further disjoint
   reserve must confirm the repairs before a formal PASS claim.
4. **Gate F package format:** choose a bounded versioned data-package loader
   contract for generated package artifacts (schema/version validation,
   deterministic rejection, fault isolation, explicit package-root discovery),
   with no arbitrary-code ABI. Implementation remains pending this record.
5. **Rust tuple-struct positional fields:** keep them outside L2 named
   declaration facts for Core 0.1 unless neutral fact/DTO representation is
   extended to carry synthetic positional names; source `Span`-only `name`
   invariants and legacy outline ranges remain intact. Tuple-struct fields are
   represented as syntax/query structure rather than fabricated source spans.
6. **Gate C/D/E/G:** keep frozen thresholds/denominators and mandatory targets;
   L2 seed labels remain explicitly unreviewed seed until independent review and
   L3/L4 extraction are completed.

## 3. Reserve manifest locks (preflight)

`RESERVE-SOURCES.json` sha256
`43e928b9fbc846ff4c4c94ff4e5b0797a270d0cf05e61ba451ced3247e7503bb`. Validation split manifests:
- valid `5fb8932644d126cf90508d6458853c62efaaa5f87d1aefd2c8dfc48eaa886b92`
- malformed `8fac32a00ed72c3627167bd1f84e8b97df1919a046314f3f25de4ae6ef08f573`
- incremental `7a39aabdc512da04cb27802c4e5eb588df09e5ad0092f8c23886828e69b50d44`
- labels `a325311d73e26bcfd80b7a32395015300d1d758a0b1be29acd99b46f75a52a0e`

Disjoint `reserve-final` manifests (labels frozen before parser run):
- valid `2415beab0c01b9abf8f688790ace7d4c03cbc2e1111518fc63e795bc6033fedc`
- malformed `2b7e0e717c959bd45758e0843e960cfcc8761686ced0bf61b8d0f9e09868ba05`
- incremental `82965854f795dce845dccb54e311f37b58e1b717033d88aee33eb06a9a510d95`
- labels `16c9d02f558e512e8dc19f2a7f93b48502fe0a12ee69bed79e68d3c383c93d3a`

`reserve-final` preflight after parser fixes exposed remaining gaps and is not a
PASS: valid clean reach 120/120 for C, C#, Java, JavaScript, Python, Rust,
Svelte, Vue; 119/120 TypeScript; 118/120 C++; 112/120 Go. Malformed detection
is 60/60 for 8 languages, Svelte 57/60, TypeScript 59/60, Vue 59/60;
incremental is 600/600 for 8 languages, C# 598/600, Go 597/600, Rust 599/600.
See raw receipts under ignored `.cache/wave8/results/reserve-final/`. Formal
B/C/D/E/F/G remain NOT MEASURED/OPEN.

## 4. Reserve-final closure and materialization correction (2026-12-29)

After the initial reserve-final preflight exposed remaining gaps, parser/reuse
fixes were made without changing contracts or thresholds:
- Go grammar: removed `ident_list`/parameter ambiguity and the duplicate
  pointer-conversion expression branch that caused exponential GLR branches;
  retained unambiguous pointer-to-complex-type conversions, generic
  calls/composites, left-recursive argument/composite lists, contextual
  `make`/`new` selectors, and `new(expr)`; regenerated tables.
- Java grammar/schema: accepted top-level `module` declarations (`module-info`).
- Rust grammar: converted group/signature/semicolon token lists to left
  recursion so large function bodies do not exceed parse-depth limits.
- C++ lexer: multi-character `<`/`>` operators (`<<`, `<=`, `>=`, `<<=`, `>>=`)
  are lossless `OTHER` tokens; `namespace { ... }` bodies with shifts parse.
- C# lexer: incremental state now records preceding line-start context so
  inserting an identifier immediately before an attribute cannot reuse a stale
  `TOK_ATTRIBUTE` classification.
- JS/TS: contiguous invalid `@@` tokens produce lexical diagnostics in both
  fresh and incremental token streams (session parity); decorators before
  `import =` parse; namespace declarations diagnose missing bodies.
- Vue template validation: `v-else`/`v-else-if` require an adjacent conditional
  sibling (ignoring whitespace/comments).
- Tooling correction: manifest mutation/incremental materialization now reads
  valid files with `newline=""` so CRLF sources keep byte/character offsets
  aligned with the raw file bytes.

Final reserve-final preflight results after these fixes (not a formal PASS,
because reserve-final was exposed during tuning): valid clean 120/120 for every
language; malformed detection 60/60 for every language (660/660); incremental
600/600 edits for every language (6,600/6,600); lossless/schema 120/120 all.
Raw receipts:
- valid `aca5b487cef69b8321b95512d6979055940035d2fe88a0ed9fabfdd74bcaeb1c`
- malformed `aa2c7394010e9aee694a7e07f8b36088014bb8e02916b0359751cbc8865b4561`
- incremental `38be2dd567ab739d7ceb18996a5490d4bba817706fe45b8e8270043c925fa95a`

The newline-preserving materializer and the fixed source must still be used to
materialize a fresh disjoint qualification reserve and run formal Gate B/C/D/E/
F/G harnesses; no formal gate state changes in this record. Canonical
`tools/check.sh` exit 0 receipt `.cache/wave8/tools-check-reserve-final-closure.log`
sha256 `ab190de621dc76e0fae362ecf6879ec0d9bc01391d8599790d88cf2291737fa6`.

## 5. Reserve-qual validation split and process guidance update (2026-12-29)

After reserve-final closure, a further disjoint validation split `reserve-qual`
was materialized from the expanded `RESERVE-SOURCES.json` (sha256
`d1fb084dea4e28348fe488703f14bda4d499d15495b2be06e3851652cb3e6c7d`),
excluding development, `b`, `reserve`, and `reserve-final` content hashes.
Labels were frozen before parser execution:
- valid `f4e8a7cf2d2ae5af89b6f2ffca1560914ad2c4b1b3818297e8f1167816fc9596`
- malformed `956ea6d9be7318e82f02fa7e3e071cc21a15f6ed1bef1a0c379c27c1f475680e`
- incremental `6bbc7d32f9c533142d16b068150b73c9ef8d8cd75c0ca82d30b93155275238e1`
- labels `1fa16bbac1ffaf678650936f589490d936570da8dc757f876a6889f793a3dbfa`

Preflight exposed additional gaps, repaired without changing contracts or
thresholds: C preprocessor alternate-branch/comment scanning, Rust raw
identifier paths/macros/frontmatter trivia, TS multiline `implements` and async
generic arrow parsing, Python truncated import/`raise ... from` diagnostics, Java
annotation-default/compact-record grammar, and Go conversion/composite/new-call
ambiguity (including `new(func(...))`/pointer-to-complex types, reducing Go
grammar conflicts and GLR branch accumulation so the exposed test file completes
under default limits without raising `max_glr_branches`). After fixes and regenerated grammar tables, `reserve-qual`
passes validation (exposed tuning split, not a formal PASS): valid 120/120,
malformed 60/60, incremental 600/600 for every language; lossless/schema
120/120. Receipts:
- valid `313e3c052cb2ac26e242cb454daeaf98618a2abd344559803a2e06f4c3a59155`
- malformed `fa05a8ee84ae5df23702d08217813bc0e534d7a2d9a543ffa7bc56b77926d02f`
- incremental `3823fcdda98088d82575b741f1e6db86e336400e84d0d02be37b27aa662951f5`

Qualification tooling self-tests (`tools/qualification/selftest.py`) cover
CRLF/UTF-8 offset preservation, byte-level label diffing, and oracle valid/
invalid separation; the script passes before reserve materialization.

Canonical `tools/check.sh` (with `CARGO_BUILD_JOBS=1` to avoid parallel-link
resource failures on this host) exits 0; receipt
`.cache/wave8/tools-check-reserve-qual-closure-3.log` sha256
`5867c484d31812a30fcfdf84ff679ee7f3e04006d837f014b7c2c3bead721827`.

Because this split was viewed during repair, formal Gate B still requires a
fresh disjoint reserve run once per contract.

`AGENTS.md` was revised from the retrospective to keep guidance compact while
strengthening verification tiers, development-stress-versus-final-reserve
discipline, qualification-tooling self-tests and byte/newline preservation,
compact probe output, build/resource diagnosis, autonomy, and system-wide
root-cause reasoning. No product contract, mandatory gate, threshold, or
architectural invariant changed.
