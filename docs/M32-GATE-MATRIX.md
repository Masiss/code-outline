# M32 Gate Matrix

**Status:** **ACTIVE / RESUMABLE** — M32 remediation underway; active budget tracked in [ACTIVE-EXECUTION-LEDGER.md](M32-ACTIVE-EXECUTION-LEDGER.md) (owner correction: active execution hours, old wall-clock deadline canceled). Scope/contracts: [M32-SCOPE.md](M32-SCOPE.md). Raw receipts live under `.cache/m32/` (ignored). No M32 qualification claim is made from M31 work.

## Gate B — Grammar completeness (mandatory)

| Metric | Mandatory | Stretch | Current verdict / evidence |
|---|---:|---:|---|
| Grammar coverage per language (11 languages) | ≥99% | 100% | **PASS (valid frozen corpus)** — .cache/m32/receipts/gate-b-all3.json (2,940 valid files across 13 frontend entries): C 108/108, C++ 135/135, C# 111/112 (99.1%, 1 recovered top-level Program.cs), Go 108/108, Java 105/105, Python 108/108 (legacy+generated), Rust 108/108, JavaScript 108/108 (legacy+generated), TypeScript 108/108, Vue 108/108, Svelte 108/108 Complete without opaque. All eleven languages meet ≥99%; stretch 100% not met (C#). |
| Mixed-language coverage | ≥99% | 100% | **PASS (valid frozen corpus)** — Vue 108/108 and Svelte 108/108 complete without opaque template/style regions; template markup is parsed into nested component elements and embedded script/style bodies remain explicit region descriptors. |
| Lossless reconstruction | 100% | 100% | **PASS (frozen Gate B corpus)** — valid lossless 100% on all 13 frontend entries; malformed lossless 60/60 per language/frontend including Vue 60/60 after component lexer EOF bounds fix. |
| Schema validity | 100% | 100% | **PASS (frozen Gate B corpus)** — valid schema 100% all frontends; malformed schema 60/60 all languages/frontends including Vue 60/60. |
| Incremental/fresh equivalence | 100% | 100% | **PASS (frozen Gate B edits)** — all 108/108 incremental sequences (135 C++, 105 Java) and all edits (324/324; 405/405 C++) match fresh parse status/diagnostics/opaque/tree and pass lossless/schema; TypeScript now 108/108, 324/324; legacy/generated JS 108/108, 324/324. |
| Error recovery | ≥Tree-sitter | exceed baseline | **NOT MEASURED / OPEN** — malformed frozen corpus (60 cases/language) has lossless/schema and recovery statuses (e.g. Vue 60/60, Svelte 60/60, Java 60/60 recovered; other frontends report complete/recovered mixes), but pinned Tree-sitter paired comparator/evidence is not frozen or run. |

Gate B remains **OPEN/NOT COMPLETE**: every measured metric passes except error recovery, which is **NOT MEASURED**; no Gate B PASS claim is made until the Tree-sitter comparator is run.

## Gate C — Intelligence L2–L4 (mandatory)

| Metric | Mandatory | Stretch | Current verdict / evidence |
|---|---:|---:|---|
| Structural precision / recall | ≥99% / ≥99% | ≥99.9% / 100% | **NOT MEASURED** — independent ≥100 positive + 100 negative/ambiguous labeled cases per tier/language absent. |
| Scope/binding precision / recall | ≥99% / ≥90% | ≥99.9% / ≥98% | **NOT MEASURED** |
| Symbol resolution precision / recall | ≥99% / ≥90% | ≥99.9% / ≥98% | **PILOT 100% / 100%** on 3 languages (96 cases); formal gate NOT MEASURED |
| Relationship precision / recall | ≥90% / ≥95% | ≥98% / ≥99% | **PILOT 100% / 100%** on single-file call links (3 languages, 96 cases); formal gate NOT MEASURED |
| Affected-location recall | ≥95% | ≥99% | **PILOT same-file 100% (96/96); cross-file 66.7% (TS 32/32, Python 32/32, Java 0/32)** — open gap, formal gate NOT MEASURED |
| Clean-edit false-alert rate | ≤1% | ≤0.1% | **PILOT 0%** (0/96 comment edits); formal gate NOT MEASURED |
| False-confirmed resolution / stale results | 0 / 0 | 0 / 0 | **PILOT stale targets 0/96**; false-confirmed count NOT MEASURED |

## Gate D — L5a qualification (mandatory)

**PARTIAL PILOT — NOT PASS / NOT MEASURED as formal gate.** Fresh parameterized pilot (104 bad + 104 clean; C, C++, C#, Java, Python, Rust, TypeScript) measured precision 100% (104 TP / 104 predictions), recall 100%, clean false-alert 0%, evidence 104/104 structurally valid, freshness 104/104, after fixing incompatible-assignment type poisoning in rules_types.rs. Remaining unmet: only 7/11 languages, ON/OFF OFF control unavailable, 0 repair fixes offered, matched resource overhead unmeasured, corpus not externally authored/multi-project. See [M32-GATE-D-PILOT.md](M32-GATE-D-PILOT.md) and receipt `.cache/m32/receipts/gate-d-l5a-out.json`. L5a default ON remains owner-approved; L5b pending.

## Gate E — Tree-sitter competitiveness (mandatory)

**NOT MEASURED** — pinned comparator, 3 paired batches, matched coverage/computation, same environment, sufficient samples, and all languages are not current. Historical M30 JS/Python/Go ratios are preserved in M30/M32 records and are not reused as current integrated-source evidence.

## Gate F — Core consolidation (mandatory)

**OPEN / IN PROGRESS** — dated audit record written to [M32-GATE-F-AUDIT.md](M32-GATE-F-AUDIT.md): 13 registry entries mapped to 11 languages/shared ownership; shared template parser, generated-document validation hook, cursor capability, JS module splits and coverage map recorded. The Go token-soup debt is resolved for the generated frontend: structured Go grammar now uses canonical LR(1) tables with contextual block/composite brace terminals, typed declarations/statements/expressions, and missing Go lexer tokens (`<-`, `select`, `goto`, `~`, compound assignments); frozen Go corpus is 108/108 complete without opaque regions (receipt `.cache/m32/receipts/go-canonical-final-gate-b.json`). Residual blockers: legacy/generated JS/TS and Python remain dual implementations with intentional parity boundaries; style embedding remains unqualified region descriptor; full grammar-dev regression remains open. No Gate F PASS claim.

## Gate G — Integrated regression (mandatory)

**OPEN — NOT PASS.** Current-source canonical `tools/check.sh` exit 0 (`.cache/m32/receipts/check-go-canonical-2.log`, 2026-12-26T11:54:03Z; rustfmt, architecture, clippy matrix, default/analysis/application/mixed/serde suites, grammar qualification 7/7 including generated-table freshness/roundtrip, package hygiene). Go targeted suites pass after structured-grammar restoration: `go_generated_frontend` 6/6, `real_world_frontend_coverage` 14/14; frozen Go Gate B corpus 108/108 Complete, lossless/schema 108/108, incremental 324/324 edits (`.cache/m32/receipts/go-canonical-final-gate-b.json`). `core_grammar_qualification` full run took 924.84 s. Full serial `cargo test --features grammar-dev -- --test-threads=1` and full application/helper/extension resource remeasurement were **NOT rerun** after this late structured-Go/canonical-table change; earlier receipts remain historical. Resource remeasurement on prior source had helper 5 MiB general edit p95 53.47 ms > 50 ms under noisy host; resource receipts are under `.cache/m32/receipts/gate-g-resource/`. Gate G remains OPEN until full grammar-dev and final resource measurements are rerun on this source.

## Checkpoint log

- 2026-12-26: M31 remediation closed mandatory gates; M32 matrix initialized from frozen scope. M32 remediation frontier order: freeze Gate B corpora/manifests and Gate C/D independent labeled oracles first (measure before editing), then target largest measured gap; keep aggregate from masking per-language/capability failures. No M32 gate PASS yet.
- 2026-12-26: JS generated frontend reaches 108/108 Complete with 0 incremental failures (receipt `.cache/m32/receipts/gate-b-js8.json`); remaining Gate B coverage blockers are TS, legacy JS partial/opaque, and Vue/Svelte template/style opaque regions. Active ledger checkpoint at 4 h 8 m 25 s used through 05:44:05Z.
- 2026-12-26: Regression recovered: Python grammar obsolete GLR alternatives split into dedicated GLR rules, coverage fixture extended, and `map_python_tokens` now maps `SEMI`/`ELLIPSIS`; targeted `core_grammar_qualification` coverage test passes. Active ledger created (3 h 31 m 14 s used through 05:06:53Z).
- 2026-12-26: Gate B frozen corpus measurement checkpoint (receipt `.cache/m32/receipts/gate-b-final.json`). C/C++ reached 100% Complete with 0 incremental iffallures after grammar/scanner fixes; six languages now 100% Complete (C, C++, Go, Java, Python, Rust), C# 99.1%. Remaining blockers: JS legacy/generated recovery/opaque coverage, TS partial/recovery + 6 incremental failures, Vue/Svelte opaque template/style. `tools/check.sh` currently exits 1 at the preexisting Python grammar-coverage qualification test (`core_grammar_qualification`; unexercised Python productions and obsolete GLR declarations remain); clippy/architecture/default/application/grammar suites before that point passed. Global 10h budget was exceeded before further M32 remediation; Gate C–G remain NOT MEASURED/OPEN.

- 2026-12-26: Gate B coverage remediation completed for valid frozen corpus (receipt .cache/m32/receipts/gate-b-all3.json): legacy JS template/rest/tagged-template surface support and generated JS grammar expanded to 108/108; TypeScript parser supports typed/async arrows, generic methods, cast type expressions, declarations inside blocks/namespaces, new.target, and anonymous export-default functions to 108/108; Vue/Svelte template markup parser produces nested lossless component elements with 108/108 complete and 0 opaque; component lexer EOF bounds panic fixed, malformed Vue 60/60 lossless/schema. All lossless/schema/incremental Gate B metrics pass; error recovery remains NOT MEASURED. Grammar qualification coverage test passes after JS corpus/terminal-map expansion; canonical LR(1) pathological test run was terminated once after 10 minutes for excessive debug build time and remains to be rerun in the final gate. Active ledger: 4 h 59 m 30 s used through 06:35:10Z.

- 2026-12-26: Gate F audit checkpoint written (docs/M32-GATE-F-AUDIT.md) with shared-ownership map and residual debt; Go malformed trailing-operator guard added to shared generated document hook and m5/m11/core targeted tests pass. Gate F remains OPEN.

- 2026-12-26: Gate D independent L5a pilot recorded (docs/M32-GATE-D-PILOT.md): 104 bad + 104 clean across 7 languages; first run exposed precision 92.86% from C assignment type poisoning (8 cascaded WrongReturnType); fixed declared-type authority in rules_types.rs, rerun precision/recall 100%, clean FP 0%, evidence 104/104, freshness 104/104. Gate D remains NOT PASS due 7/11 coverage, no OFF control, no repair fixes, and resource overhead unmeasured.

- 2026-12-26: Gate C synthetic relationship pilot recorded (docs/M32-GATE-C-PILOT.md): symbol resolution 100%/100%, single-file relationship 100%/100%, same-file affected 96/96, clean false-alert 0/96, stale 0/96; cross-file affected 64/96 (Java 0/32 qualified method calls misses; TS/Python 32/32). Gate C remains NOT PASS/formal NOT MEASURED.

- 2026-12-26: Gate D pilot recorded (docs/M32-GATE-D-PILOT.md); C assignment type-poisoning false positive fixed in rules_types.rs (declared type authoritative), rerun precision/recall 100%, clean FP 0%, freshness 104/104, evidence 104/104. Remaining gaps: 7/11 languages, no OFF control, no repair fixes, resource overhead unmeasured.
- 2026-12-26: Gate C pilot recorded (docs/M32-GATE-C-PILOT.md): 96 cases each TS/Java/Python; symbol/relationship/same-file affected 100%, clean FP 0%, stale 0; cross-file affected 64/96 (Java 0/32). Formal structural/scope and per-language corpus not measured.
- 2026-12-26: Gate F audit + late findings recorded (docs/M32-GATE-F-AUDIT.md); fused dispatch now supports per-production IDs for expanded grammars, canonical LR1 model table (6147 states) explicitly falls back above 12-bit capacity, Go fast/item validation parity fixed. Gate F open: Go token-soup coverage loses structured nodes (2 real_world failures).
- 2026-12-26: Gate G interim evidence: canonical tools/check.sh exit 0 final source; full serial application/helper/extension/package tests pass; full serial grammar-dev has 2 known Go structured-node failures; resource remeasurement helper-5m p95 53.47ms >50 noisy host, others pass. Gate G OPEN.

- 2026-12-26T11:54:03Z: Structured Go generated frontend restored from token-soup: canonical LR(1) Go table (5,075 states; contextual `LBRACE_BLOCK`/`LBRACE_COMPOSITE` terminals; lexer adds `<-`, `select`, `goto`, `~`, compound assignments; contextual `make`/`new`; full declarations/statements/expressions), bounded GLR default raised 16→64, and recovered GLR branches no longer compete with a clean accepted branch. Frozen Go corpus 108/108 Complete (lossless/schema 108/108, incremental 324/324 edits; `.cache/m32/receipts/go-canonical-final-gate-b.json`); `go_generated_frontend` 6/6 and `real_world_frontend_coverage` 14/14 pass; canonical `tools/check.sh` exit 0 (`.cache/m32/receipts/check-go-canonical-2.log`). Full serial grammar-dev/resource remeasurement remain open. Active verified total 9 h 38 m 8 s; max budget remaining ~21 m 52 s.
