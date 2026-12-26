# M32 Gate D — Independent L5a Pilot Qualification (2026-12-26)

**Status:** **PILOT COMPLETE — Gate D NOT PASS / NOT MEASURED as formal gate.**
This record freezes a fresh parameterized pilot corpus and reports measured
precision/recall/freshness/evidence behavior. It does not claim Gate D closure
because the pilot covers 7 of 11 product languages, has no OFF control, offers
no automatic repair fixes, and does not measure matched resource overhead.

## Corpus and method

- 13 independently authored semantic task templates across C, C++, C#, Java,
  Python, Rust and TypeScript; 8 parameterized variants per template = **104 bad
  and 104 clean control cases** (208 sources), generated deterministically by
  the probe `.cache/m32/l5a-probe/src/main.rs` (sha256
  `42a9f4fb77372008d9a138406b11e086af0486bc16451b79968a60859f8a631b`).
- Oracle labels are fixed per template: expected `CheckKind` + expected symbol
  name per variant; clean controls must produce zero certain findings.
- Each case runs ON implementation checks through `RelationshipWorkspace` with
  default limits; freshness updates the same workspace from bad v1 to clean v2;
  evidence checks verify finding ranges/related references are in-bounds and
  correctly paired within the same source.
- Raw receipt: `.cache/m32/receipts/gate-d-l5a-out.json` (sha256
  `d04e3f66c479501773fe4f5db567c4acd802881f07f195f928913ebe11ff2af0`).

## Measured results

| Metric | Target | Pilot result |
|---|---:|---|
| Cases | independent frozen | 104 bad + 104 clean (7 languages) |
| Confirmed precision | ≥99% | **100.0%** (104 TP / 104 predictions; 0 extra certain) |
| Detection recall | ≥90% | **100.0%** (104 / 104 bad cases hit) |
| Clean-edit false-alert rate | ≤1% | **0.0%** (0 / 104 clean cases) |
| Evidence correctness | 100% | **100.0%** (104 / 104 checked findings structurally valid) |
| Freshness (bad→clean withdraw) | correctness/freshness | **104 / 104 before + 104 / 104 after** |
| Verified repair validity | 100% | **NOT MEASURED** — 0 automatic fixes offered in this pilot |
| ON/OFF comparison | required | **NOT MEASURED** — no OFF control in current API |
| Resource overhead | required | **NOT MEASURED** — single ON timing (69 ms total local probe), no matched OFF |

## Defect exposed and fixed during pilot

The first pilot run measured precision 92.86% because 8 C cases produced an
additional certain `WrongReturnType` after the injected incompatible assignment
(`x = "s"`) poisoned the variable value type used by the subsequent `return x`.
The declaration contract (int) must remain authoritative for statically typed
bindings; `application/checks/rules_types.rs` now accepts a latest assignment
flow only when it is compatible with the declared type. Re-run: precision 100%,
extra certain predictions 0, evidence 104/104.

## Remaining Gate D gaps

1. Corpus does not cover JavaScript, Go, Vue or Svelte (and Go/JS semantic
   templates were not independently adjudicated).
2. ON/OFF implementation control is absent; only ON behavior is measured.
3. No automatic `fix` payload was produced in this corpus, so verified repair
   validity is unmeasured; a repair-bearing corpus is required.
4. Resource overhead (CPU/memory/latency ON vs OFF) is not measured.
5. The corpus is a fresh parameterized pilot, not an externally authored
   multi-project independent benchmark; formal Gate D needs preserved corpus
   files and adjudication per error category.

**Verdict:** pilot evidence supports current L5a precision/recall/clean-alert/
freshness/evidence quality on its scope, but Gate D mandatory qualification
remains **NOT MEASURED / NOT PASS** until the remaining requirements are met.