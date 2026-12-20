# Core Hardening and Autonomous Extension Readiness Audit (2026-12-20)

Status: post-M4 technical maturity audit and bounded hardening increment. No
new milestone tag, production-default change, public plugin ABI, or M5
implementation is included; F2/F3 formal stable-host qualification remains
OPEN.

## 1. Conclusion

**CORE READY FOR AUTONOMOUS EXTENSION** within the repository's trusted
in-tree development model. This is not a claim of sandboxing, isolation, or an
untrusted plugin boundary; no such mechanism exists or was added. Agents may
evolve core when a language/feature requirement justifies it; the hardening
changes below fix concrete metadata-validation and verification blind spots
without locking the architecture or adding governance machinery.

## 2. Core boundaries and extension surfaces (technical classification)

The canonical semantic core is not protected by access-control machinery; it
is the set of contracts whose changes require broader verification/review
because of blast radius:

- **Canonical semantic core (C — high-review/authorization):** immutable
  `GreenNode`/`CoreTree` structural representation and schema invariants,
  lossless lex/token/span contracts, LR/GLR table/conflict and semantic
  reduction machinery, request/plan/budget accounting, recovery, projection
  rewrite contracts, checkpoint evidence/continuation/retention algorithms,
  and trusted validation boundaries.
- **Verification and architectural infrastructure (C):** `tests/architecture_rules.rs`,
  oracle/qualification suites, canonical contracts, feature defaults, and
  production frontends (procedural JS/TS/Python). Weakening tests, oracles,
  rules, or gates to obtain PASS is never acceptable; adding tests or making
  contracts stricter is encouraged when evidence demands it.
- **In-tree generated language integration (B — conditionally autonomous):**
  adding/registering a new opt-in generated language or changing shared
  generated plumbing touches `e1_models.rs`, `examples/grammar_codegen.rs`,
  `grammar/generated_tables.rs`, `frontends/mod.rs`, `registry.rs`, and shared
  codegen/adapter boundaries. Agents can perform this under full verification
  and review of the shared contract/default impact; no technical lock blocks
  core evolution.
- **Language-specific extension surfaces (A — autonomous-ready within full
  verification):** `grammars/*.{gr,pkg}` grammar and package declarations,
  language lexer/boundary/projection/schema modules under
  `src/engine/frontends/<lang>/`, language fixtures under
  `tests/fixtures/real_world/`, generated frontend tests, and documentation
  updates. Changes must keep manifest/table freshness, lossless/schema/
  projection/recovery/incremental parity, resource bounds, and architecture
  checks green. A new *registered* language crosses into B at the shared
  registration/feature-gate boundary.

## 3. Hardening changes driven by audit evidence

1. **Package schema IDs now enforce canonical schema reserved ranges at
   resolution time.** `resolve_package` rejects `extra-node 0` and extra token
   ids below `FIRST_CUSTOM_TOKEN`, matching `validate_spec` rather than
   allowing a package to generate a schema that later fails registry
   validation. `build_package_artifacts` also validates the assembled generated
   `LanguageSpec` once at artifact construction.
2. **Incoherent recovery policy is rejected during code generation.** A package
   declaring recovery insertion without sync terminals, or sync/report/general
   options without an insertion terminal, now returns a codegen error instead
   of producing an artifact that silently ignores options or panics later in
   `with_recovery_policy`.
3. **Adversarial extension tests added:** `tests/package_validation.rs` covers
   reserved schema IDs, incoherent recovery policies, unknown entry/flattened
   references, duplicate terminal declarations, and unknown recovery options.
4. **Checkpoint provenance adversarial test added:** cross-frontend resume must
   return `checkpoint_provenance_mismatch` before executing parser actions,
   complementing existing prefix/tamper/translation-invariance tests.
5. **Developer extension documentation tightened** with manifest syntax/order,
   validation rules, and shared registration touchpoints; no core-locking
   policies, CODEOWNERS, access controls, or sandboxing were added.

## 4. Validation paths and trust model audit

- **Invalid grammar/package metadata:** parser/resolver errors for unknown
  declarations/flags/terminals/nodes/fields; duplicate ids/names/fallbacks;
  missing annotations; reserved ids; recovery coherence; special-vs-text
  conflicts; `TerminalMap` duplicate literal/default/fallback checks; binding
  and `validate_spec` checks at artifact construction. Residual risk: a
  syntactically/schema-valid but semantically mislabeled grammar/package can
  still produce a wrong-but-schema-valid tree; fixtures/oracles and structural
  tests are the required independent check.
- **Incorrect production annotations/token mappings:** codegen resolves
  node/field names and RHS field counts; binding validates node/field/start/
  recovery/trivia contracts; unwrapped unmapped syntax tokens use package
  fallback or explicit recovery; wrong-but-valid semantic mappings remain a
  language-author testing responsibility.
- **Invalid structural descriptors / schema specs:** `validate_spec`,
  `validate_schema`, lossless validation, and generated package validation
  enforce declared IDs, field ownership, token/tree coverage, and reserved
  ranges. No untrusted descriptor ABI exists.
- **Checkpoint reuse/provenance:** provenance digest/language/schema/table
  checks, prefix raw+terminal evidence, translation invariance, tamper
  rejection, fresh-parity continuation, and resource-bounded retention
  accounting; added cross-frontend provenance test. Trusted in-tree checkpoints
  are immutable values with private fields.
- **Stale/incompatible generated artifacts:** exact generated-module freshness
  comparison and table/grammar digest/provenance checks; mismatched fused tables
  fall back to canonical execution; `compatible_with`/`ValidatedEntry` enforce
  table/binding/spec alignment.
- **Invalid projection ranges / malformed source:** boundary scanners clamp/
  validate ranges; collapse/rewrite preserve synthetic spans, widths, lossless
  coverage; malformed/unicode deterministic fuzz suites cover JS/Python/Go and
  recovery limits.
- **Ambiguity/recovery stress and resource budgets:** explicit GLR conflict
  reporting/branch caps, recovery attempt bounds, depth/node/step limits, and
  stress/fuzz suites; existing M4 evidence covers JS/Python/Go and generic
  frontends.
- **Trusted in-tree vs untrusted plugin:** all current generated packages are
  statically checked-in and constructed at init; custom `Frontend` trait
  implementations default to non-guaranteed tree invariants and receive driver
  validation, but there is no process isolation, code sandbox, capability
  restriction, ABI stability, or hostile-package protection. Do not claim
  untrusted-plugin safety.

## 5. Verification infrastructure assessment

| Technique | Current evidence | Assessment / action |
|---|---|---|
| Deterministic fuzzing/adversarial input | `core_fuzz_qualification.rs`, `core_incremental_lex.rs` deterministic fuzz, malformed/unicode corpora, new package validation tests | Strong, reproducible; retain; randomized external prop-fuzzing not added (ROI/dependency). |
| Differential testing | generated vs procedural, fresh vs session/document/item, canonical vs fused, Go `go/parser`, Python AST/stdlib, Tree-sitter manual probe | Strong across declared contracts; oracles remain manual/ignored as documented. |
| Property/metamorphic | translation-invariant checkpoints, lossless/schema/token inventory, layout/CRLF/nested tests, projection cut/width preservation | Present as deterministic property-style assertions; no external property crate added. |
| Mutation testing | No dedicated mutation-runner in repo/CI; contract assertions compare structural dumps/status/lossless/schema/freshness | Audit performed manually on validation paths and closed concrete negative-test gaps; full mutation campaign deferred as non-ROI for current tooling. |
| Adversarial extension fixtures | New package-invalid tests + checkpoint provenance/tamper/prefix tests + GLR/budget/fuzz/recovery tests | Closed concrete gaps found in audit; keep expanding when new validation branches are added. |
| Resource stress/bounds | `core_grammar_coretree_stress.rs`, fuzz limit tests, GLR branch cap, budget/halt-reason tests, retention bounds | Strong; continue with each new extension path. |
| Architecture dependency/size checks | `tests/architecture_rules.rs` (line budget, engine/frontend dependency direction, no unsafe, generated header), `tools/check.sh` | Strong automated guardrail; architecture remains evolvable by justified edits. |
| Generated freshness/compatibility | Exact emitted-module freshness roundtrip, table/grammar digest checks, provenance/fused mismatch tests | Strong; catches stale generated metadata and incompatible artifacts. |

## 6. Autonomous workflow validation and risks

Existing JS/Python/Go implementations demonstrate the same package/manifest/
generated-artifact/session/projection workflow across three languages, with
supported/gap fixtures and independent Go/Python/Tree-sitter validation. The
new tests make invalid package metadata fail deterministically at codegen/
artifact boundaries and add checkpoint provenance coverage. Residual risks:
trusted in-tree only (no isolation/plugin ABI), bounded subset coverage,
semantic annotation correctness requiring language tests/oracles, no full
mutation campaign, shared-host latency inconclusive/F2-F3 OPEN, and deferred
M4 directions (sequence snapshot sharing, artifact init static ownership,
descriptor reuse, nested adapter unification). None is a concrete blocker to
autonomous in-tree extension under the required verification matrix.

## 7. Final verification

All commands were run on the post-hardening changes before commit (2026-12-20;
raw logs under `.cache/code-parser-20261215/core-hardening-20261220/`):

| Command | Result |
|---|---|
| `tools/check.sh` | PASS, exit 0 — default/analysis `389 passed / 0 failed / 4 ignored`; grammar qualification `7/7`; rustfmt, architecture rules, Clippy default/analysis/grammar-dev `-D warnings`, package-list hygiene OK |
| `cargo test --features grammar-dev -- --test-threads=1` | PASS, exit 0 — `301 passed / 0 failed / 25 ignored` across 45 integration targets plus library tests (46 suite groups), including new `package_validation` tests and checkpoint provenance test |
| `cargo check --no-default-features` | PASS, exit 0 |
| `deslop-please --allow .deslop-allow --lang rust --json` | PASS, exit 0 — `ok: true`, 0 diagnostics |
| `deslop-please --allow .deslop-allow --lang rust --features grammar-dev --json` | PASS, exit 0 — `ok: true`, 0 diagnostics |

The hardening changes are committed as a separate post-M4 increment without a
new milestone tag; no default-feature change, production-frontend promotion,
F2/F3 qualification claim, latency benchmark, or speedup claim is included.
Historical M4 archive reports remain untouched; living docs point to this audit
and record the four-test change in the full grammar-dev count.
