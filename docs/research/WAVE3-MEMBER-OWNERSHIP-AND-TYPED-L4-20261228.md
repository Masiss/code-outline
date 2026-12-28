# Wave 3 — Member Ownership, Typed Cross-File Members and Incremental Parity (2026-12-28)

**Type:** dated development/validation record (non-normative). Normative
sources: [PRODUCT.md](../../PRODUCT.md), [DESIGN.md](../../DESIGN.md),
[ARCHITECTURE.md](../../ARCHITECTURE.md), [AGENTS.md](../../AGENTS.md).
No product gate, capability lifecycle status, historical verdict or milestone
changes. **M32 remains OPEN.**

**Baseline:** Wave 2 commit `f179d6a` on `research/system-wide-core`.

## 1. Scope and changes

This batch closed the remaining L2 member/field facts recorded as gaps in
Waves 1–2, propagated typed-member ownership through L3/L4 resolution and
cross-file impact, and fixed an L1 incremental/fresh-equivalence defect found
while re-running the frozen Gate B corpus.

### 1.1 L2 declaration ownership and fields

- **Rust**: `SchemaDeclarationRules::member_facts` allows a language-owned
  lowering to emit facts from flattened member bodies in source order.
  `rust/declarations.rs` now emits struct fields, enum variants and named
  variant fields (with ranges/signatures and parent links), and its
  `finalize_facts` links methods inside `impl` blocks to the declared target
  type (trait/inherent impls) using a source lexer scan over `impl` headers and
  brace ranges. Trait methods remain owned by the trait.
- **C/C++/Java/C# enums and records**: shared `decl_tokens` helpers emit
  top-level enum constants and positional record components from the existing
  flattened token bodies; C/C++ enum constants stop before semicolons; Java
  stops constants before a top-level `;` and its generated grammar now
  structurally separates `enum_constants` from `members` so enum fields/methods
  after `;` lower through the normal member walk. C# record positional
  components become value facts under the record. Java record components are
  emitted from the record header.
- **Python**: module-level and direct class-body assignments become `Value`
  facts (class attributes are fields with the class parent); function-local
  assignments remain L3 bindings, not L2 declarations.
- **Generated tables**: `grammars/java_subset.gr` was updated and all
  checked-in tables were regenerated via `examples/grammar_codegen`; generated
  table freshness/roundtrip qualification remains in the canonical gate.

### 1.2 L3/L4 typed-member ownership and cross-file impact

- **Binding type extraction** now skips pointer/reference/generic prefix tokens
  for Rust/Python/TS colon annotations, C/C++/Java/C# backward type scanning
  handles pointer/ref separators, and Go handles pointer/slice/qualified types
  (`*Server`, `[]Server`, `pkg.Server` -> `Server`).
- **Typed receiver resolution** resolves a unique receiver type in the same
  package/directory for Java/C#/Go, through explicit imports for Rust/Java/C#
  and through C/C++ include directives. `resolve_typed_receiver` and
  `resolve_type_reference` share the conservative visible/included type
  lookup; a same-directory peer is added to workspace resolution scope for
  Java/C#/Go. Unknown or non-unique types remain unresolved.
- **Typed-member cross-file impact**: unresolved qualified member usages whose
  receiver binding has a known type are indexed by member name. On a producer
  change, `workspace/impact.rs` matches changed member facts to the receiver
  type when the producer is visible via same package/directory, explicit
  import, or C/C++ include, emitting `ImportedCandidate` with the member change
  kind. Producer owner lookup follows direct parent links so Go receiver
  methods and Rust `impl` methods work despite external source ranges.
- **M32 Gate C pilot**: the previously failing Java qualified cross-file method
  case (`a.f0(1)` after `A.f0` signature change) now reaches 96/96
  cross-file affected recall; all pilot metrics remain 100% precision/recall,
  0% clean false alerts, 0 stale targets, 0 failures
  (`.cache/wave3/gate-c-pilot-after-java-fix.json`, sha256
  `678fda0b78af0096cc952b7fe3a6131f5b2fec8b21647653dda9a7744d9d88ec`).

### 1.3 L1 incremental/fresh equivalence repair (Go)

Re-running the frozen Gate B corpus exposed a pre-existing Go incremental
regression: `GeneratedEntrySessionState` parsed session items without the Go
frontend's deterministic `GoConversionPreference` ambiguity resolver, so
`(*T)(nil)`-style items became `Partial("ambiguous_generated_parse")` in
incremental sessions while fresh stateless parses were `Complete`. The
checkpoint-session adapter now exposes an optional `ambiguity_resolver()` hook
and passes it through both fresh and resumed item parses. Go frozen Gate B
incremental parity is restored to 108/108 sequences, 324/324 edits; a focused
regression test covers a leading comment edit on a conversion item.

## 2. Evidence and verification

- `tests/wave1_l2_conformance.rs`: expected fact inventories updated and exact
  spans added for Rust fields/variants/impl parent, C/C++/Java/C# enum
  constants, Java/C# record components, Python class fields; 10 passed.
- `tests/wave2_vertical_roles.rs`: 12 passed, including new vertical test that
  enum/record/member facts reach relationship declarations with parent/member
  flags, Rust fields/variants and `impl` method ownership, and Python field
  promotion while preserving bindings/usages; Java enum body fields/methods
  after `;` are covered by its enum/record source case.
- `tests/application_relationship_scenarios.rs`: added typed receiver
  cross-file member-impact and resolution coverage for Go (package import),
  C# (same namespace/directory), C++ (include), Java (same package explicit and
  removal behavior), plus existing C/include and component script scenarios.
- `tests/go_generated_frontend.rs`: added session incremental conversion
  ambiguity regression; 7/7 passed.
- Frozen Gate B corpus (`.cache/wave3/gate-b-final.json`, sha256
  `0002d9d18077ae92a718fd2a8f283ff41d07f684fd77631f9371d093295e7fac`):
  all 13 frontend entries valid Complete-without-opaque except C# 111/112
  (99.1%, unchanged one recovered top-level file); lossless/schema 100%;
  all incremental sequences/edits 100% (Go 108/108, 324/324); malformed
  lossless/schema 60/60 per entry.
- `tests/application_research_regressions.rs` 24 passed;
  `tests/core_diagnostic_session.rs` 10 passed after updating expected Python
  value-fact comparisons.
- Canonical `tools/check.sh`: **exit 0** on final source (including Java
  grammar/table freshness qualification 7/7, architecture rules, full clippy
  matrix, all canonical suites); log `.cache/wave3/tools-check.log` sha256
  `cfa2bdc965b0871cb154a93c8ce67bd641c671f8e5a373591078ea9381ec2f76`.
- All 16 `application_*` integration targets under
  `application,grammar-dev`: **122 passed, 0 failed** (`.cache/wave3/application-all.log`
  sha256 `432b27f817a2a548815003b4c4f946b2f45f2e620505ab1c9158564916b25495`).

## 3. Remaining gaps

- Python assignment lowering is intentionally direct/bounded: assignments
  nested in top-level/class control-flow blocks, chained/multiple targets,
  destructuring and augmented assignments are not yet L2 facts (they remain L3
  bindings/assignments where applicable).
- Rust tuple-struct field positions (unnamed fields) are not facts; `self`
  member-access binding/resolution remains conservative and is not yet
  complete.
- C/C++/Java/C# aggregate/enum bodies remain flattened token lists except Java
  enum structural split; member facts for Rust/C/C++/Java/C# are lowered from
  body tokens rather than queryable schema member nodes. Structural query
  coverage should be evaluated against the frozen Gate C contract before
  deciding whether grammar-level member nodes are needed.
- Tree-sitter competitiveness (Gate E), error-recovery comparator (Gate B
  open sub-gate), formal independent Gate C/D qualification corpora and
  out-of-tree package extensibility remain **NOT MEASURED / OPEN** under the
  M32/Core 0.1 contract. No product gate is claimed PASS.
