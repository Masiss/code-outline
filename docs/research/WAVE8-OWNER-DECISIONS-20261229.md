# Wave 8 — Owner decision packet for formal Core 0.1 qualification (2026-12-29)

**Type:** dated decision-request record (non-normative). Normative sources remain
[PRODUCT.md](../../PRODUCT.md), [DESIGN.md](../../DESIGN.md),
[ARCHITECTURE.md](../../ARCHITECTURE.md), [AGENTS.md](../../AGENTS.md).
This record prepares owner/contract decisions; it does not change a gate,
threshold, oracle pin or the independent reserve.

## 1. Current evidence boundary

- Development/regression evidence only: `tools/check.sh` exits 0; 29 review
  regressions pass; exposed frozen B preflight valid clean is C 119/120,
  C++/C#/Go/Svelte 119/120 and other six languages 120/120; lossless/schema
  120/120; malformed 660/660; incremental 600/600 per language.
- Formal B/C/D/E/F/G remain **NOT MEASURED / OPEN**. No independent reserve
  manifest has been materialized or consumed in this session.
- Gate B label harness `tools/qualification/gate_b_labels.py` freezes
  deterministic construct inventory + recovery labels from frozen manifests,
  source bytes and pinned oracle diagnostics without reading DS output. Exposed
  run output was written only under ignored `.cache/`; no reserve files touched.
- Intact-declaration labels are now extracted independently with pinned
  Tree-sitter grammars (`tools/qualification/tree_sitter_declarations.py`,
  grammar hashes verified against `ORACLE-PINS.json`); owner acceptance of the
  extractor/matching rule and reserve split remains pending (see §4).

## 2. C oracle-abstain source decision (Gate B)

Frozen exposed valid C entry `c/libpng/contrib/visupng/VisualPng.c` is an
oracle-abstain fixture (`clang` cannot configure Windows/project headers). The
source itself contains malformed C around lines 729-733 (`MessageBox (...;`
without closing call/arguments), so it is not made Complete by parser changes.
Option A (recommended, no gate change): retain it in the 120-file denominator as
an unresolved oracle-abstain source; formal qualification reports C coverage and
does not silently drop it. Exposed C is already 119/120 = 99.2% (>=99%) without
this file. Option B: owner authorizes a project-configured independent C/C++
oracle (include paths/compile flags) under a frozen contract update; then the
invalid source remains invalid and the selection rule must be re-frozen before
any formal run. Option C: owner approves a contract amendment to exclude
oracle-invalid sources from the valid denominator; this changes the frozen
methodology and requires an explicit recorded decision.

Also note: C/C++ valid selection currently records clang abstention when
project include configuration is missing. The owner should decide whether a
project-configured oracle is required for formal C/C++ Gate B or whether the
current abstain policy is retained for formal reporting. No oracle pin has been
changed locally.

## 3. Gate F package format decision (mandatory PRODUCT §6.3 boundary)

Contract §7 requires limited out-of-tree package evidence: a versioned,
changeable data-package format, two independently built packages (one generated
and one policy-specific), plus query behavior, discovery/validation, error
handling and accepting updated package data in the same engine binary.
Current blockers: `build_package_artifacts` is crate-private, `Engine`/runtime
route built-in frontends through the global registry, and no runtime package
loader/distribution format exists. Owner must choose:
- Option A (recommended for Core 0.1 evidence): authorize a bounded versioned
  data-package loader contract for generated package artifacts (schema/version
  validation, deterministic rejection, fault isolation) and an explicit
  package root/discovery API; no arbitrary-code ABI required.
- Option B: keep packages build-time/in-tree and record Gate F as OPEN/limited
  scope explicitly, without claiming package-extensibility PASS.

## 4. Gate B/C label and independent extractor decisions

The new label harness freezes:
- valid per-file construct inventory from an independent deterministic
  comment/string-stripped feature scanner (not DS output);
- malformed valid counterparts, exact contiguous mutation diff, normalized
  byte error location, intact prefix/suffix regions and pinned oracle
  diagnostics;
- `intact_declaration_labels.status = FROZEN` with per-malformed-file intact
  declarations mapped from the valid counterpart via byte diff and extracted by
  pinned Tree-sitter grammars (independent of DS output; extractor pin records
  implementation hash, grammar hashes and ORACLE-PINS hash).

Owner decisions needed before formal Gate B/C:
1. Accept the frozen Tree-sitter declaration extractor as the independent
   declaration oracle family and confirm normalization/1-1 matching rules
   (kind/name/span/owner). A different extractor requires a contract update.
2. Freeze recovery localization tolerance (mutation point vs synchronization
   range) and judge rubric.
3. Freeze Gate C positive/negative case acquisition and labeling procedure
   (≥100 positive and ≥100 distinct negative/ambiguous per tier per language,
   minimum 6,600 tier-case labels) and clean-edit set.
4. Authorize/materialize an independent reserve split and its use timing. The
   reserve is still untouched and absent; exposed labels remain regression data
   only, and the harness must not be pointed at a reserve until owner approval.

## 5. Gate D/E/G decisions still required

- Gate D: freeze claimed language × check pairs, mandatory abstain cases,
  independent error/clean mutation sources, repair verification set and
  ON/OFF resource measurement contract.
- Gate E: freeze comparator grammar/query pins, corpus strata/large workloads,
  recovery rubric and host/measurement acceptance policy.
- Gate G: final integrated SHA, canonical/full-serial scope, host-load policy
  and final resource remeasurement (historical PASS is not current evidence).

## 6. Rust tuple-struct positional-field representation decision (L2)

Rust tuple structs (`struct Point(i32, i32);`) have positional fields without
source-backed identifier names. `DeclarationFact` currently represents `name`
only as a source `Span`; legacy outline `Declaration` likewise represents names
by ranges. Emitting synthetic `"0"`/`"1"` names would therefore require a
representation decision that affects neutral facts, outline artifacts and
application DTOs rather than a language-local lowering patch. Options:
- Option A: add an explicit optional positional/synthetic name field to
  `DeclarationFact` (and propagate to DTOs, keeping legacy outline behavior
  documented), so tuple-struct positional fields can become L2 facts plus
  full/summary/relationship parity tests.
- Option B: keep positional fields as non-declaration syntax/query facts and
  explicitly record them outside L2 declaration facts (current behavior; no
  synthetic spans/source-slice invariants violated).

Recommendation for this checkpoint: retain Option B until owner chooses the
neutral fact shape; no tuple-struct names were synthesized from type tokens or
empty spans.
