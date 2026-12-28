# Wave 8 — Frozen Qualification Contract (B/C/D/E/F/G)

**Type:** dated qualification contract record (non-normative; owns no product
gate but freezes the measurement methodology owner-approved for Core 0.1
qualification). Normative sources: [PRODUCT.md](../../PRODUCT.md),
[DESIGN.md](../../DESIGN.md), [ARCHITECTURE.md](../../ARCHITECTURE.md),
[AGENTS.md](../../AGENTS.md). Historical records, receipts and verdicts are
unchanged.

**Baseline:** `c922de9` plus independent review `REVIEW-20261228.md` (Astra) and
owner approval of D1–D7. **Status:** methodology frozen before formal holdout
acquisition/measurement. No formal result or new PASS is claimed by this file.

## 1. Owner decisions applied (D1–D7)

1. Keep all 11 primary languages and every mandatory product target. Harden a
   reproducible Core 0.1 profile for all 11; opt-in/experimental backends stay
   separate from the release profile. Do not change feature defaults before
   qualification. JS/Python generated frontends remain for regression,
   grammar/codegen and comparison only; no L2–L4 parity investment. Legacy keeps
   API/adapter/transparent capability fallback; do not delete or copy legacy
   errors.
2. Contracts B/C/D/E and mixed below are approved. DS freezes source/version/
   license manifests, dialect, build, grammar, oracle, seeds, matching rules,
   denominators, budgets, exception handling and fallback sources before
   viewing results, with hashes and audit trail. Changes to scope, thresholds,
   comparator equivalence or missing independent oracle go back to the owner.
3. Gate F evidence is limited to independent out-of-tree packages: a versioned,
   changeable data-package format; no ABI freeze, arbitrary-code plugin, daemon,
   Pi product gate, Neovim or L5b. PRODUCT §6.3 package-ecosystem obligations
   stay in force; any part not qualified for 0.1 is reported explicitly.
4. Report M32 and Core 0.1 separately. Gate D remains mandatory for M32 and L5a
   stays default ON; unqualified L5a must not be advertised as qualified. Do not
   derive M32 COMPLETE from L1–L4 readiness or exempt Gate D.
5. New owner budget governs further work; checkpoints report cumulative cost.
   No milestone opening, merge to main or release publication.
6. Historical Gate G PASS is preserved as historical evidence only. It is not
   current readiness evidence after correctness fixes until remeasured on the
   final source under its contract.
7. Order of work: turn review counterexamples into regressions; fix reuse
   certification, budget, provenance and atomic publication; freeze oracles;
   run development preflight; repair capability gaps by family; qualify F in
   parallel; run locked formal qualification; remeasure G last. Exposed holdout
   labels become regressions and are confirmed on an independent reserve split.

## 2. Common labels and reporting rules

- Labels are generated without reading DS output. Every disagreement is
  cross-checked; a random 10% sample per group is independently reviewed.
- Unresolvable cases are marked **NOT MEASURED** and retained in the
  denominator; cases are never silently dropped. Exposed labels stay as
  regressions and reserve holdout confirms fixes.
- Report per language, capability and workload with sample size `n` and
  project/file uncertainty; never use an aggregate average to mask a failed
  language, capability or sub-group. Empty denominators are not PASS.
- Freeze manifests by content hash and record source URL/commit/tag, license,
  file hash, language/dialect, size strata, construct inventory, oracle/version,
  seed and matching rule before running measurements.

## 3. Gate B and recovery part of Gate E

- **Valid corpus:** per language 120 valid files from at least 4 projects not
  used in development, maximum 30 per project, split small/medium/large with
  fixed manifest thresholds, duplicate content removed; lock the construct
  inventory before execution.
- **Malformed corpus:** 60 malformed files from 60 different files, 10 cases per
  group: delimiter, string/comment, wrong/missing token, error between two
  declarations, truncation, and language/region-specific error. Freeze valid
  counterpart, error location and intact-declaration labels. Confirm every
  mutation actually introduces a syntax error.
- **Incremental:** per language 120 sequences × 5 edits, evenly split across
  rename/context, lexical boundary, scope-changing insert/delete, error-fix,
  UTF-8/offset, and language-specific classes (ASI/indent/regions). Every
  sequence includes undo and a subsequent edit after reuse. After every step
  compare token, tree, status, diagnostics, ranges, query/facts, source maps
  and changed ranges under the same contract; independently check losslessness
  and schema validity. All invariants are 100%; correct fallback is not counted
  as fast incremental reuse.
- **Coverage:** ≥99% per language and per mandatory mixed group, counting files
  whose assigned constructs are all covered; partial or opaque required regions
  do not count. Vue/Svelte check markup, expressions, JS/TS script, style and
  mapping separately, including failures in each region. Style qualification
  requires structured rules/selectors/declarations plus basic CSS recovery (a
  bare region descriptor is insufficient), without claiming semantic CSS or
  framework compiler completeness.
- **Oracle/recovery:** use official parsers/compilers where available,
  normalized ASTs, and expert labels for ambiguity; Tree-sitter is a comparator
  using the same labels. Report separately: detection recall, false positives
  on valid files, localization recall (mutation/insertion point or allowed
  synchronization range), intact-declaration precision/recall, and declaration
  recall after the error. Match 1–1 by kind, name, span and owner. Each
  dimension must not lose to baseline per frozen language/group; do not use
  total capture counts or divide by zero. If the comparator lacks an equivalent
  node, use an independent adapter or leave the dimension OPEN.

## 4. Gate C

- Reuse the same 120 source workspaces per language with dependencies. For each
  tier L2, L3 and L4, at least 100 positive and 100 distinct negative/ambiguous
  cases per language (minimum 6,600 tier-case labels total); one workspace may
  supply multiple tiers only with independent labels. Cover members, aliases,
  shadowing, overloads, imports/re-exports, calls, same/cross-file, rename/
  delete, stale and unsupported cases.
- Per language 100 clean edits covering comments, formatting, reorder,
  local-only and interface-preserving changes; deliberately include both impact
  and no-impact cases.
- Suggested oracle families (versions and project configs pinned): TypeScript
  compiler for JS/TS; Python `ast`/`symtable` plus import labels; `go/types`;
  `rust-analyzer` or compiler; Clang; `javac`; Roslyn; Vue/Svelte compiler plus
  script mapping. Cases a compiler resolves but that lie outside the lexical
  contract are labeled candidate/unknown in advance.
- Matching is 1–1 by file/revision, role, span, parent/signature or
  usage→target pair, edge kind and evidence. Extra/duplicate = FP; missing or
  unknown within scope = FN; wrong target = both FP and FN. Precision =
  TP/(TP+FP), recall = TP/(TP+FN). Report affected same/cross-file by location,
  clean alert per edit with any false alert, and confirmed vs candidate
  separately.
- Thresholds: L2 P/R ≥99/99%; L3 binding and resolution ≥99/90% separately; L4
  ≥90/95%; affected recall ≥95%; clean false-alert ≤1%; false-confirmed and
  stale = 0. Also apply PRODUCT §4.1: confirmed findings ≥99% and detection
  recall ≥90% when that claim is made.

## 5. Gate D (M32 mandatory)

- M32 still requires Gate D for the current L5a implementation. PRODUCT §8.3
  recognizes only qualified L5a capability, not every check on every language.
  Keep default ON. Inventory every language × check pair enabled across all 11;
  freeze claims and mandatory abstain cases. Do not drop weak checks from the
  denominator.
- For each claimed pair use 100 errors and 100 clean edits from ≥3 projects
  (may reuse Gate C workspaces). Generate variants from independent mutations;
  do not count renamed copies of one template as independent. Freeze error
  type, location, symbol, explanatory evidence, repair and non-conclusive
  cases. Include 30 repair cases per supported group and verify every fix
  emitted anywhere in the corpus. If no fix is emitted to judge, repair is NOT
  MEASURED; M32 repair criterion is not self-exempted.
- Compare the same trace ON/OFF using a harness-only OFF control that disables
  only L5a computation while keeping L1–L4 and limits. Measure CPU, median/p95,
  HWM and retained bytes across ≥3 pairs. No new overhead cap is invented; ON
  must still meet resource gates. Test bad→clean→bad, dependency changes, stale
  identity and cancel/retry.
- Required: confirmed precision ≥99%, recall ≥90%, clean false-alert ≤1%,
  evidence correctness and repair validity 100%, stale 0. Validate repairs by
  applying to the exact revision, running the target compiler/test and adding
  no new error. Two reviewers blindly rate usefulness on 30 pairs per group for
  correct cause, location, actionability and noise; report disagreements and do
  not derive new thresholds.

## 6. Gate E (Tree-sitter competitiveness)

- Pin Tree-sitter runtime, each grammar, compiler, flags, query text and adapter
  by commit/hash. Use the 11 primary languages. Same bytes, dialect, encoding,
  embedded regions, recovery and equivalent output. Lock declaration,
  member/container, call/reference and region queries. Compare capture sets
  including role, span and text before measuring speed. Missing structure is a
  technical gap; never substitute an easier node-count query.
- Use the 120 Gate B files in 3 fixed size strata plus 1–2 MiB large workloads
  per language for memory, keeping small files to expose table costs. Each
  latency cell has ≥200 observations per batch rotating files; ≥3 paired
  batches in fresh processes with balanced AB/BA order by seed; 10 warmups per
  side and cold init reported separately. Use p50/p95 nearest-rank, per-batch
  ratios, worst batch and dispersion. Proposed acceptance: every valid batch
  ≤1.00 for full and incremental median/p95, query median/p95 and peak HWM.
  Also report delta RSS/PSS. Recovery uses Gate B. Never select the best run.
- Time from source to usable tree; incremental includes edit application
  through publish; query includes execution and materializing captures
  identically; compilation is separate. Use Gate B edits including fallback.
  Measure memory in a separate process from before load through parse/query,
  with identical retention. Record CPU affinity, governor, load, swap, PSI,
  process state, toolchain and raw samples before/after. No heavy parallel
  workloads. Exclude a batch only for pre-frozen harness/host faults, retain
  both members and rerun the whole pair.

## 7. Gate F (limited independent package evidence) and Gate G

- Build an ownership table for 11 primary, 2 alternative and legacy paths
  across lexer, recognition, recovery, projection, roles, summary, mixed and
  workspace. For every duplicated path choose share/remove/keep with evidence;
  prioritize reproduced deviations. Token-header lowering counts only if it
  passes both query and facts. `component/declarations.rs` parses script
  separately at default limits; reuse results per region/revision/plan for the
  same request while preserving accounting and mapping.
- Gate F evidence: `FrontendRegistry::register` validates static spec but
  `Engine::frontend` still uses the global registry, runtime uses a separate
  match, and `build_package_artifacts` is crate-private; `TinyFrontend` proves
  only part. Test two real out-of-tree packages based on existing languages:
  one generated and one with policy-specific behavior, plus a query package.
  Build independently, discover/validate, parse, recover, edit, query, facts,
  route through runtime, and exercise version/schema/budget errors, unused
  packages and fault isolation. The same engine binary must accept updated
  package data. If a native hook cannot be packaged, report the open scope.
  No long-term ABI or execution plugin is required for 0.1; keep PRODUCT §6.3
  package-ecosystem obligations and state unqualified parts explicitly.
- Gate G: preserve the historical trace and remeasure on the final source SHA
  after fixes. Add equivalence checks outside the timing window for every
  response, separate cold runs, and ≥200 additional edits by class and position
  to evaluate tail latency. Keep ≤16/32/64/128 MiB, p95 ≤10/20/50 ms and
  growth ≤5%. Run canonical check, full serial suites, helper and extension
  tests under their scope and disclose ignored tests. Never reuse a stale PASS.
