# Wave 2 — Vertical Role Validation and Targeted Ownership Fixes (2026-12-28)

**Type:** dated development/validation record (non-normative). Normative
sources: [PRODUCT.md](../../PRODUCT.md), [DESIGN.md](../../DESIGN.md),
[ARCHITECTURE.md](../../ARCHITECTURE.md), [AGENTS.md](../../AGENTS.md).
No product gate, capability lifecycle status, historical verdict or milestone
changes. **M32 remains OPEN.**

**Baseline:** Wave 1 commit `139361a` on `research/system-wide-core`.

## 1. Question and finite scope

Validate whether language-owned declaration facts (L2) survive vertical use
through the Core artifact into L3 scopes/bindings/usages and L4
imports/exports/cross-file relationships, and compare that path with the legacy
`parse_outline` artifact for the same source/language. The goal was to find
syntax-role losses or unnecessary re-recognition in application layers and fix
only evidence-backed issues, not to add a universal IR or expand L2 uniformly.

Selected finite vertical slices:

- Procedural/component frontends: JS/TS, Python, Vue/Svelte script delegation.
- Shared schema-field lowering: Go and Rust.
- Token-header lowering: C, C++, Java, C#.
- Evidence path: `engine::facts::declaration_facts_from_tree` → Core runtime
  artifact → `relationship_snapshot` → `RelationshipWorkspace` cross-file
  update; plus diagnostics-summary lowering for cross-item ownership.

## 2. Evidence findings

Committed vertical tests live in `tests/wave2_vertical_roles.rs` (11 tests) and
assert complete role expectations rather than aggregate counts:

1. **Core artifact parity for all 11 primary frontends.** Materializing the
   runtime outline artifact from the Core path matches the full-tree facts
   name/range/signature/parent for every primary frontend, and runtime
   declaration DTOs keep `Candidate` evidence.
2. **TypeScript generic-constrained parameters (L3).** Core artifact records
   `run` with `param_count=2` and parameter `repo`; the `repo` usage inside the
   body has `LocalBinding` evidence and resolves to `run`. The legacy outline
   path truncates the generic header and loses the parameter binding.
3. **Vue/Svelte script role preservation (L3).** Document lowering delegates to
   the JS/TS Core script facts with document offsets; `run` keeps two
   parameters and the `repo` usage is resolved in the enclosing script
   declaration, whereas the legacy outline path lacks the parameter binding.
4. **TypeScript L4 import/export impact.** Core artifacts preserve import
   local/imported names, exported declaration role, and `RelationshipWorkspace`
   reports the cross-file call candidate (`UsageForm::Call`,
   `ImportedCandidate`, `Renamed`) after an exporting declaration rename.
5. **Go member/range ownership (L2→L4).** Trimmed declaration ranges now align
   with syntax ownership (`...}` rather than trailing newline), and Go receiver
   methods resolve their declared receiver type (`Start` parent `Server`,
   member/exported roles). The resulting relationship snapshot matches legacy
   role fields (declarations, usages, bindings, imports, exports) exactly on the
   supported Go fixture; scope ranges no longer drift by the trailing newline.
6. **Java/C/C++ token-header roles (L2→L4).** Java, C and C++ Core artifacts
   preserve class/struct/namespace parents, member flags, visibility/signatures,
   imports and parameter bindings through the relationship snapshot. C++
   namespaces retain their qualified fact name (`demo::inventory`) rather than
   the legacy short namespace name.
7. **C# file-scoped namespace ownership (L2).** Language-owned cross-item
   finalization attaches top-level type facts to a file-scoped namespace module;
   the summary lowering path preserves the same parent relation.
8. **Rust representation quality (L2→L4).** Core Rust facts no longer leak
   generic/type/field tokens (`K`, `V`, `HashMap`, `usize`, `values`, `limit`)
   as declarations; expected items and `load` signature/parameter/bindings/
   usages remain available to relationships.

## 3. Implementation changes (evidence-backed)

1. **Language-owned cross-item fact finalization.** Added an optional
   `DeclarationLowering::finalize_facts` hook over the complete flattened fact
   list; schema lowering delegates to its language rules. Default is a no-op.
   - `go/declarations.rs` links receiver methods to declared receiver types
     (including pointer/generic receiver headers) and trims trailing
     layout whitespace from declaration ranges via the shared
     `trim_range_end` helper.
   - `csharp/declarations.rs` attaches top-level declarations after a
     file-scoped namespace semicolon to that module fact; block-scoped
     namespaces remain tree-parented.
   - `engine/facts.rs` and diagnostics summary build/edit paths invoke
     finalization on the full fact list; incremental summary merge conservatively
     preserves cross-item parents only when they still point into unchanged
     prefix or correctly shifted suffix facts, otherwise falling back.
2. **Duplicated lowering machinery removed.** Shared `declaration_fact` (kind,
   spans, parent, shared scope-opening rule) and shared `declarator_names` now
   live in `shared/decl_tokens.rs`; C/C++/Java/C# local copies were removed.
   Trailing-range trimming is also shared.
3. **Documentation/tests updated for the corrected Go range.** Wave 1 expected
   Go facts now assert `Start` has parent `Server`; Go fixture source omits the
   trailing newline in the declaration-range expectation. Canonical
   `tools/check.sh` and `AGENTS.md` include the new vertical-role suite.

No universal IR, new language-independent semantic layer, product contract or
gate change was introduced.

## 4. Remaining role losses / representation differences (not silently fixed)

- **Rust impl ownership still not represented.** `impl ... Lookup for Store`
  methods (`get`) have no parent/member fact because `impl_item` is not a
  declaration fact and no receiver/type link is finalized. Legacy emits a
  synthetic impl class (`Store<K, V>`) and member role. Rust struct fields and
  enum variants remain absent from facts (grammar groups their bodies as
  tokens). Treating impl as a real type/role owner requires a representation
  decision, not a heuristic patch.
- **C/C++/Java/C# enum members and Java record components are absent from L2
  facts.** Legacy outline includes them; Core token-header lowering currently
  classifies type/function/value declarations only. They therefore do not reach
  L3/L4 as members yet.
- **Some container/name representation differences are intentional or open.**
  C struct/union fields are now Core facts (`integral`, `real`, etc.) where
  legacy omitted them; C enum constants are missing; C++ qualified namespace
  names (`demo::inventory` vs legacy `demo`) and field-name extraction details
  differ; Java/C# modifiers/attributes remain trivia widened into fact ranges
  rather than parsed member syntax.
- **Diagnostics-only incremental edits for generated frontends.** Only the
  procedural JS/TS/Python frontends implement in-place incremental lexing;
  generated frontends still fall back to full parse on edits. Initial summary
  lowering now preserves cross-item Go/C# ownership, but generated incremental
  summary edits are not claimed.
- **Application heuristics remain for some roles.** Visibility/export/member
  flags, callable signatures, imports and binding classification are still
  derived by the relationship layer from raw source/spans; Core now owns the
  syntax facts needed for them, but not every derived semantic role has moved
  into language facts. This is acceptable for the current contract and remains
  a consolidation candidate only where evidence shows re-recognition errors.
- **Formal qualification unchanged.** No frozen independent corpus/oracle was
  added; PRODUCT L1–L4 formal qualification remains unqualified/NOT MEASURED,
  and M32 stays OPEN.

## 5. Recommendation for horizontal rollout

Proceed with the existing contract-first direction, but **do not promote
generated-frontend Core runtime/declaration paths to default product behavior
yet** without owner direction and formal qualification. The vertical slices
show the shared L1→L4 path is viable and that language-owned lowering fixes
concrete role losses, while the remaining gaps are mostly specific
representation decisions (Rust impl/fields, C/C++/Java/C# enum/record members).
Recommended next finite work if horizontal rollout continues: resolve those
representation gaps per language as needed by L3/L4 evidence, reuse embedded
Vue/Svelte script parse results, and only then consider extending incremental
summary lexing/edits to generated frontends.

## 6. Verification

- `cargo test --features application,grammar-dev --test wave2_vertical_roles -- --test-threads=1`:
  11 passed.
- `cargo test --features grammar-dev --test wave1_l2_conformance`: 10 passed.
- `cargo test --features application,grammar-dev --test wave1_core_runtime`: 1 passed.
- Canonical `tools/check.sh` (updated to include `wave2_vertical_roles`):
  **exit 0** on final source; log `.cache/wave2/tools-check.log` sha256
  `f3a049bc16ebea95949b581ae4f5530c35ff1a08c40e8423ec8d7554c994f51a`.
- All 16 `application_*` integration targets under
  `application,grammar-dev`: 120 passed, 0 failed (log
  `.cache/wave2/application-all.log` sha256
  `9af4c0bd6ef2fd5468a07acc4989261d479a65d6214a50dc8fbc3c04f76d6d1b`).
