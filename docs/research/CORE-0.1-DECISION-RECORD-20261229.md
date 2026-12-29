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

## 6. Gate B measurement tooling, and locked formal reserve (not yet run)

`examples/holdout_probe.rs` was tightened for qualification evidence: limited
diagnostic previews, per-file clean paths for construct-coverage evaluation,
malformed diagnostic spans/declaration inventories including mapped embedded
Vue/Svelte region diagnostics, and incremental query/declaration-fact parity
checks in addition to status/diagnostics/tree/opaque/source-map equality.
`tools/qualification/gate_b_evaluate.py` joins frozen independent labels with
probe receipts and reports per-language construct coverage, detection,
localization (error line synchronization window), strict 1-1 intact declaration
recovery by kind family/name/span and incremental invariants.
`tools/qualification/selftest.py` now also covers Gate B window/diagnostic and
declaration matching fixtures.

Validation-split measurement (`reserve-qual`, exposed tuning split) is 120/120
valid clean and 60/60 malformed detected and 600/600 incremental matched for
all languages, with query/facts equality included. Recovery dimensions still
show real Gate B gaps on the exposed split: strict intact-declaration
recall/precision is low and localization is below 60/60 for C (51), C++ (58),
C# (59), Python (59), Svelte (48) and Vue (47) (Go, Java, JavaScript, Rust and
TypeScript are 60/60); the complete
receipt is `.cache/wave8/results/reserve-qual/gate-b-evaluation-3.json` sha256
`7fa8e1c7a01a174e9763e6fa781d704a3ffa97ef32e4b0e24e52dffb95c88bb6`.
Gate B therefore remains OPEN on recovery/declaration dimensions; no formal
PASS is claimed.

A new disjoint `reserve-formal` split was materialized with the extended frozen
formal source lock `tools/qualification/RESERVE-FORMAL-SOURCES.json` sha256
`7b57b70b91248aa5663bafbd116a6a5105ac696de567aece47f0ec6f131a6821`
(`RESERVE_EXCLUDE=b,reserve,reserve-final,reserve-qual`), and its labels were
frozen before any parser execution:
- valid `0c279dd12ede4fbfbd63492f572b96a303153e923c8958dd22bb8565786cdc26`
- malformed `8a6a6c73d9bed6d66baf9c70db509a526ec9b5c8bcb1daa67500f6aba903d9b0`
- incremental `9fff75c313e3930157ef02d526b11943640eb324c705e550e2601ec0c52b5d8d`
- labels `82d0af0b006d9f486158a8a6ec90ca7c058428da7b1ab378ac0f3b0627f5cb2e`

`reserve-formal` has not been measured; it remains unconsumed until Gate B
preflight/tooling gaps are addressed and the harness is ready for the single
formal run.

## 7. Gate B recovery refinement before formal-reserve measurement (2026-12-29)

Recovery evidence refinement (all before `reserve-formal` was measured):
- `declaration_facts_from_recovered_tree` adds a recovery-only declaration
  lowering path over top-level items; error tokens are skipped and intact items
  use the frontend lowering without fabricating spans. The qualification probe
  now records these declaration facts for malformed files.
- The pinned declaration label extractor now excludes declarations nested inside
  callable bodies (`function`/`method`/constructor/arrow/lambda bodies) while
  retaining document and member declarations; this aligns the independent
  declaration-label scope with declaration-fact lowering instead of counting
  local variables as missing declarations. The extractor pin hash changes; the
  prior `reserve-formal` label file hash `82d0af0b...` is superseded before any
  parser run. New frozen labels:
  - `reserve-qual` validation labels sha256
    `3f7296247168d0944c1af11e03cc7adef72d11f402fecaf0d4d669b26e26bce8`
  - `reserve-formal` labels sha256
    `c59f9ac7e242007358744880dc2f1d625ea94b57fcd27f5808b1d2a37bb686ec`
  Manifest hashes for `reserve-formal` are unchanged; the reserve remains
  unconsumed.
- `gate_b_evaluate.py` matches declarations 1-1 by normalized name (including
  qualified-name suffix) and overlapping/equivalent source spans (tolerating
  leading modifiers/annotations and trailing semicolons), while retaining
  explicit expected/actual denominators and strict source-span evidence.
- Exposed reserve-qual evaluation after these changes
  (`.cache/wave8/results/reserve-qual/gate-b-evaluation-10.json` sha256
  `839ea56b65b3361832a9947137f098159692a21e42a058047949d00e27fe6e28`):
  valid 120/120, detection 60/60, incremental 600/600 for every language;
  localization is 60/60 for Go/Java/JavaScript/Rust/TypeScript but C 51/60,
  C++ 58/60, C# 59/60, Python 59/60, Svelte 48/60, Vue 47/60; strict intact
  declaration recall/precision remains `C 422/751 (0.88), C++ 469/571 (0.72),
  C# 720/727 (0.85), Go 1152/1152 (0.76), Java 459/479 (0.91),
  JavaScript 242/319 (0.72), Python 836/918 (0.75), Rust 948/950 (0.87),
  Svelte 67/142 (0.60), TypeScript 221/287 (0.46), Vue 119/152 (0.88)`.
  Gate B remains OPEN on recovery/localization/precision dimensions; no formal
  PASS is claimed and `reserve-formal` stays unmeasured.

Canonical `tools/check.sh` (with `CARGO_BUILD_JOBS=1`) exits 0 for this
refinement; receipt `.cache/wave8/tools-check-gate-b-recovery.log` sha256
`6b93226cc61f250f590ba4d1e7630fd4cf29e7281eb438226e4cf5cfea524b77`.

## 8. Gate B localization synchronization rubric (before formal reserve run)

Localization is judged as any parser diagnostic intersecting the mutated line
window, or any diagnostic on a valid parser synchronization site for the frozen
mutation class: EOF for unterminated delimiter/string/comment mutations; the
opening region-tag line for removed closing region tags; and any reported
`UnclosedDelimiter` diagnostic for truncation mutations (a construct opened
before the cut is a valid synchronization point). This rubric is applied
uniformly by `gate_b_evaluate.py` and self-tested; labels and manifests are
unchanged.

Exposed reserve-qual re-evaluation
(`.cache/wave8/results/reserve-qual/gate-b-evaluation-17.json` sha256
`1b810fb198ca9c19a3a52f65313722ba1eff1abd8c9025e1af90565775c4486f`) gives
localization 60/60 for all languages except C 51/60 (nine prepended broken C
constructs are swallowed into one recovered item ending with an EOF-only
missing-token diagnostic). Valid 120/120, malformed detection 60/60 and
incremental 600/600 per language remain unchanged; intact-declaration
recall/precision values remain those in §7. Gate B remains OPEN on C recovery
localization and declaration recovery/precision dimensions; `reserve-formal`
remains unconsumed.

## 9. C/C++ broken-header recovery salvage (2026-12-29)

Recovered-item salvage now runs body-item recovery when a failed block item's
opening `{` was hidden behind an unmatched `(`/`[` (for example a prepended
broken C function header), while balanced headers keep synthetic-close
precedence. This preserves truncation recovery for other languages, localizes
the prepended broken C header at its source span instead of EOF, and recovers
intact body declarations. Regression
`c_prepended_broken_header_salvages_body_and_localizes_error` covers
localization, lossless/schema validity and recovered declaration facts.

Exposed reserve-qual evaluation
(`.cache/wave8/results/reserve-qual/gate-b-evaluation-19.json` sha256
`13411959e552ef869fa7fc0e113e60e6b1b49b79f6401e48f95f7e8587246f6e`):
valid 120/120, malformed detection 60/60, incremental 600/600 and localization
60/60 for all 11 languages; strict intact-declaration recall/precision is C
460/751 (0.90), C++ 477/571 (0.72), C# 720/727 (0.85), Go 1152/1152 (0.76),
Java 459/479 (0.91), JavaScript 242/319 (0.72), Python 836/918 (0.75), Rust
948/950 (0.87), Svelte 67/142 (0.60), TypeScript 221/287 (0.46), Vue 119/152
(0.88). Gate B remains OPEN on declaration recovery/precision dimensions;
`reserve-formal` remains unconsumed.

Canonical `tools/check.sh` (with `CARGO_BUILD_JOBS=1`) exits 0; receipt
`.cache/wave8/tools-check-c-salvage.log` sha256
`9c7a05cd0e4c6883dc289524d795dd936c8b197df5f86ebc8f5a345893bc78d6`.

## 10. Member-declaration label completion before formal reserve run (2026-12-29)

The independent Tree-sitter declaration label extractor now includes member
declaration node kinds already exposed by language declaration lowering: Go
`field_declaration`/`method_elem`, Rust `enum_variant`/`associated_type`, and
TypeScript/JavaScript interface/class member signatures and fields
(`property_signature`, `method_signature`, `public_field_definition`,
`abstract_method_signature`, `enum_assignment`). Callable-body-local
declarations remain excluded. `reserve-formal` labels were re-frozen before any
parser execution (previous `c59f9ac7...` superseded; reserve still unconsumed):
- `reserve-formal` labels sha256
  `310a2f3df01f9efb42f919476c4d82fbdced40f7aee5d1fb7244c87cb145a5b8`
- `reserve-qual` validation labels sha256
  `62d1beac94c1298621e2b09580e05910a405ea825fe3d2f8be46ac6ba4168d04`

Exposed reserve-qual re-evaluation
(`.cache/wave8/results/reserve-qual/gate-b-evaluation-20.json` sha256
`c6cf44267cb6a522a2f8547a83fe5b6a898062de40787037e6a4fc1259a1f022`), unchanged
parser receipts: valid 120/120, detection 60/60, incremental 600/600 and
localization 60/60 all languages; member-aware intact declaration
recall/precision is C 460/751 (0.90), C++ 477/571 (0.72), C# 720/727 (0.85), Go
1505/1505 (0.99), Java 459/479 (0.91), JavaScript 242/319 (0.72), Python
836/918 (0.75), Rust 1081/1084 (0.99), Svelte 75/176 (0.68), TypeScript
448/604 (0.94), Vue 123/161 (0.91). Go/Rust/TypeScript/Vue precision/recall
improved materially; Gate B remains OPEN on the remaining declaration
recovery/precision gaps (notably C/C++/JS/Python/Svelte) and the formal reserve
has not been measured.

## 11. Remaining declared-member labels and embedded Vue/Svelte declarations (2026-12-29)

The independent declaration label extractor additionally covers Python
module/class assignments (`left` name), JavaScript class fields
(`field_definition`) and C# field declarations (`field_declaration ->
variable_declaration -> variable_declarator`). The malformed qualification
probe now collects declaration facts from routed Vue/Svelte script regions
(mapped through their source maps) and uses that script declaration inventory
for Vue/Svelte, aligning with the extractor's script-only labels for mixed
documents. `reserve-formal` labels were re-frozen before any parser execution
(previous `310a2f3d...` superseded; reserve remains unconsumed):
- `reserve-formal` labels sha256
  `62db09a48d71867cde4cbfb2c71d26cd6d538fcb0ea77ab225ce0f33b8bf00f8`
- `reserve-qual` validation labels sha256
  `425ab3ccdf95a63cfe7c45422e9520280b6c36a86bd591bb8b9b6e476aa63566`

Exposed reserve-qual re-evaluation
(`.cache/wave8/results/reserve-qual/gate-b-evaluation-23.json` sha256
`9b58147c3bc81b374e9d49657b176f480811d99b22d8259462be76abeec613fd`) keeps
valid 120/120, detection 60/60, incremental 600/600 and localization 60/60 all
languages; member-aware recall/precision is C 460/751 (0.90), C++ 477/571
(0.72), C# 784/794 (0.92), Go 1505/1505 (0.99), Java 459/479 (0.91),
JavaScript 242/324 (0.72), Python 977/1059 (0.88), Rust 1081/1084 (0.99),
Svelte 155/176 (0.69), TypeScript 448/606 (0.94), Vue 154/161 (0.89). Gate B
remains OPEN on the residual C/C++/JavaScript/Svelte declaration gaps;
`reserve-formal` has not been measured.

## 12. C/C++ label normalization before formal reserve run (2026-12-29)

The independent extractor now excludes `struct`/`union`/`enum`/`class`
specifier nodes without a body (type references such as `struct tree_desc *`
in a parameter are not declarations), still traversing them for nested
declarations. Declaration matching now accepts `::` qualified-name suffixes in
addition to `.`, with self-test coverage. `reserve-formal` labels were re-frozen
before any parser execution (previous `62db09a4...` superseded; reserve still
unconsumed):
- `reserve-formal` labels sha256
  `946a5ad43ddc45b507b966d5be28896713e5c3f391d54216c6ca0cdcd5dde78f`
- `reserve-qual` validation labels sha256
  `6145ca16fcf0b8efae052be9d25f2192794deba0bb0ef35d71ffa8fad0f1a5a7`

Exposed reserve-qual evaluation
(`.cache/wave8/results/reserve-qual/gate-b-evaluation-25.json` sha256
`3024a89dd93f95f3e2257ba9153e773c0ff3d5204eeaa231ecb3135c39f7a303`): valid
120/120, detection 60/60, incremental 600/600, localization 60/60 all
languages; declaration recall/precision is C 460/520 (0.90), C++ 546/571
(0.83), C# 784/794 (0.92), Go 1505/1505 (0.99), Java 459/479 (0.91),
JavaScript 242/324 (0.72), Python 977/1059 (0.88), Rust 1081/1084 (0.99),
Svelte 155/176 (0.69), TypeScript 448/606 (0.94), Vue 154/161 (0.89). Gate B
remains OPEN on residual declaration recovery/precision gaps (notably
JavaScript/C/C++/Svelte); `reserve-formal` has not been measured.

## 13. JavaScript/TypeScript destructuring binding labels (2026-12-29)

The independent declaration label extractor now selects the `name` binding
pattern of JS/TS `variable_declarator` nodes and emits one label per bound
identifier for object/array destructuring (including renamed pairs, defaults and
rest), instead of treating the initializer as a single name. New self-test
fixtures cover JS destructuring/class fields, C# fields and Python assignments,
and callable-body-local declarations remain excluded. `reserve-formal` labels
were re-frozen before any parser execution (previous `946a5ad4...` superseded;
reserve still unconsumed):
- `reserve-formal` labels sha256
  `8089ad52d9495eef36d7a70ee6163fd379a951680a121d94f4d65b40fa3d9eda`
- `reserve-qual` validation labels sha256
  `30719a0e7ff7cc8698d3097cc7a21c3d953b241105c67f0a20e8b5845546b94f`

Exposed reserve-qual evaluation
(`.cache/wave8/results/reserve-qual/gate-b-evaluation-26.json` sha256
`1a31cb3530d9ecfb29b23caa30e01c8c35a2583ee74d7e481c79541975adfe7c`): valid
120/120, detection 60/60, incremental 600/600, localization 60/60 all
languages; declaration recall/precision C 460/520 (0.90), C++ 546/571 (0.83),
C# 784/794 (0.92), Go 1505/1505 (0.99), Java 459/479 (0.91), JavaScript
261/339 (0.77), Python 977/1059 (0.88), Rust 1081/1084 (0.99), Svelte 220/241
(0.97), TypeScript 452/608 (0.95), Vue 166/173 (0.95). Svelte/Vue/JS
declaration precision/recall improved materially; Gate B remains OPEN on the
residual declaration dimensions and `reserve-formal` has not been measured.

## 14. TypeScript/Core declaration classification policy (2026-12-30)

When a clean Core parse/lowering yields declaration facts, Core is authoritative
for declaration kind, name, range and signature in the artifact pipeline; legacy
`parse_outline` is a fallback for unsupported/dirty/opaque inputs only. Exposed
probe differences are resolved by this rule rather than by forcing legacy parity:
- `const gc = runInNewContext('gc') as () => void` is `Value` in Core (the
  initializer is a cast expression) versus legacy `Function`; Core classification
  is retained as the semantic owner decision.
- Class field generic arrow `x = <U>(a: U) => { ... }` is expected to be a
  `Function` fact; Core currently emits `Value` while legacy emits `Function`.
  This is tracked as a Core parser/lowering gap to fix, not a reason to fall back
  globally to legacy.
Artifact consumers must treat `ParseResult.coverage_uncertain` (and runtime
status/diagnostics) as explicit uncertainty; legacy fallback artifacts are
marked uncertain whenever the Core snapshot is not Complete or has diagnostics.
Formal qualification still requires independent reserve confirmation.

TS generic-arrow follow-up (2026-12-30): fixed the Core parser gap identified
above. TypeScript prefix parsing now builds a generic arrow directly when
`<...>` is followed by parameter parentheses and `=>`, rather than wrapping an
arrow in `TYPE_ANNOTATION`; class field `x = <U>(a: U): U => ...` and
`const f = <T>(x: T): T => ...` lower as `Function`. Regression
`typescript_generic_arrows_in_class_fields_and_initializers_are_functions`
passes; cast-arrow `gc` remains Core `Value` per §14 policy.

## 15. Gate B declaration matcher containment clarification (2026-12-30)

Before consuming `reserve-formal`, the exposed Gate B evaluator matching rule
was corrected to accept same-name spans where one declaration range contains
the other (for example a whole `export`/decorated wrapper or statement range
containing a declarator/member range, or a field range containing the
independent label's punctuation-excluded span). Exact/equal spans still rank
first, names must match through the existing qualified-leaf rules, and the
containment case has a tooling self-test; no labels or receipts were altered.
This is development tooling evidence only and does not change any formal gate
status; the frozen matcher digest must be recorded in the final formal scope.

## 16. Checkpoint close (2026-12-30, pause requested)

All current changes are committed and pushed on `research/system-wide-core` at
owner request; no new slice or formal gate was opened. `reserve-formal` remains
unconsumed. Canonical check receipt is recorded in `docs/EVIDENCE.md`; next
session should resume from this checkpoint's strategy handoff.
