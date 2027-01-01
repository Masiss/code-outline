# Project Memory — code-outline

This is only a concise durable pointer for coding agents, not a source of truth.

- Product goals/scope/gates: `PRODUCT.md`
- Behavior/interfaces/UX: `DESIGN.md`
- Architecture/modules/contracts: `ARCHITECTURE.md`
- Execution rules/commands/qualification: `AGENTS.md`
- Current PRODUCT 0.1 audit: `docs/PRODUCT-0.1-GAP-MATRIX.md`
- M30 baseline: `docs/M30-SCOPE.md` (frozen contracts) → `docs/M30-REPORT.md`
  (results); raw receipts `.cache/m30/receipts/` (ignored)
- Historical qualification ledger: `docs/QUALIFICATION.md`
- Evidence register: `docs/EVIDENCE.md`
- Decisions/experiments/backlog: `docs/DECISIONS.md`, `docs/EXPERIMENTS.md`, `docs/ROADMAP.md`
- Frozen historical reports: `docs/archive/README.md`

Durable invariants:

1. Preserve immutable-tree, schema, request/plan, budget/accounting,
   lossless/source-map, projection, fallback and revision contracts.
2. Canonical scalar LR/GLR/CoreTree path is correctness truth; compact/fused
   tables are fallback-guarded accelerations; `grammar::research` and
   `SemanticTree` spike are not production surfaces.
3. Feature defaults do not change without explicit owner scope/evidence;
   default `outline` stays Serde-free and no `unsafe` in library source.
4. Performance/resource claims require matched host-captured evidence with
   stated metric/process boundary; ignored/manual tests and noisy probes are not
   qualification.
5. Historical records/archives are preserved; new evidence is appended and
   linked, never rewritten to match current source.


## M30 checkpoint (2026-12-25)

- Baseline source `849cfe4`/`93c3de1`, docs `80bf037`; M30 added docs/records
  only, no implementation remediation. Owner decisions applied: stale-edit
  blocking retained as conflicting-source-edit protection (semantic
  intelligence advisory); L5a default ON under qualification; resource targets
  50k ≤128 MiB and 5 MiB general edit p95 ≤50 ms unchanged.
- M30 baseline established: L1 148-file coverage table (lossless/schema/yield
  148/148 but Complete coverage far below 99%); L2–L4 functional suites pass,
  formal independent quality gates NOT MEASURED; L5a seeded 30/30 TP, 0/30
  clean FP, corpus 0 certain/76 uncertain, freshness works, formal
  qualification NOT MEASURED; parser latency JS/Py/Go full+inc ratios ≤1.00
  current batch but coverage FAIL and other 8 languages/memory/query/recovery
  NOT MEASURED; resource 50k helper HWM 140.66 MiB FAIL (app index 130.58 MiB
  >128), 5 MiB helper general edit >300 s timeout root-caused to
  relationship_snapshot 52 s / check_file 60 s (core/app edit p95 23.4/23.2 ms
  pass; trivia-only helper p95 42.6 ms pass); adaptive cancellation absent;
  Pi helper 42+3 and extension 17 pass; no shared runtime/Neovim; Pi product
  gate NOT MEASURED.
- Next: remediation proposals in M30-REPORT §9 (P0 large-file relationship/
  check scaling; P0 50k declaration storage/helper overhead; P1 frontend
  coverage; P1 independent L5a qualification corpus; P1 parser comparative
  remaining languages/memory/query/recovery; P2 CLI/config/extensibility/
  cancellation; P3 shared runtime/Pi gate/Neovim).

- 2026-12-28: Wave 8 ([research/WAVE8-CORRECTNESS-REMEDIATION-20261228.md](docs/research/WAVE8-CORRECTNESS-REMEDIATION-20261228.md),
  contract [research/WAVE8-QUALIFICATION-CONTRACT-20261228.md](docs/research/WAVE8-QUALIFICATION-CONTRACT-20261228.md)):
  independent review counterexamples locked as regressions; unsound reuse fast
  paths removed, line certificates bound to lexical evidence, identifier rename
  falls back to full extraction, after-revision delta names/budgets/provenance
  fixed, generated brace-language missing-operand validation added. Historical
  Gate G PASS preserved but not current evidence (current canonical check exit
  0; development 5 MiB helper p95 29.30 ms); methodology frozen before formal
  holdout; formal B/C/D/E/F NOT MEASURED, M32 OPEN.
  Wave 8 file-level B holdout manifests materialized from frozen sources:
  valid `8fa8b91064a689ab78d77dd61c7db00836267234b97019efd1879b6e9ea3cf26` (120/language, 4 projects each), malformed `e1b518fd792f6462c766ff0b78869d031e98adba8a20fbb5385806edb53fcde2`
  (60/language, 10/group, 660/660 oracle-confirmed invalid), incremental
  `7d2b022afdea763bfecccb4312a77e89e55cca35a02652f8b0134a68252e26c5` (120x5 edits/language); formal B/C/D/E runs still NOT MEASURED.
