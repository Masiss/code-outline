# M23 — Scale Continuation: Large-Document Runtime, Ownership and Fast Identities

## Status and baseline

**Status: PARTIAL checkpoint — accepted verified improvements; stretch gates
remain explicit.** Baseline `758641d` (M22 PARTIAL) and all frozen M22
criteria/evidence are preserved. No language, dependency, default-limit or
coverage reduction was introduced.

Frozen continuation hypotheses (`.cache/m22-scale/CAMPAIGN-STATE.md`):

- **H1 — scale Core limits:** raise only the helper `--scale` Core parse limits
  to 4M tokens / 4M nodes / 50M steps (default limits unchanged). Accept if
  5 MiB helper edit p95 improves >=30% or RSS drops >=15%, status becomes
  Complete, and equivalence/default tests pass; else reject/revert.
- **H2 — helper ownership:** store `DocumentState.source` as `Arc<str>` and
  `parsed` as `Option<Arc<ParseResult>>`, eliminating per-sync legacy outline
  and source clones while preserving responses/coverage exactly. Accept if
  5 MiB peak/latency or repeated-edit RSS improves with exact behavior; else
  reject/revert.
- **H3 — internal fingerprints/components:** faster deterministic 64-bit word
  hash for internal source identities (helper `ContentIdentity`,
  `WorkspaceIndex` identity, compact `RelationshipIndex` file fingerprint;
  public `RelationshipSnapshot.source_fingerprint` remains FNV-1a), skip
  redundant passive relationship re-index after sync active update, and skip
  structural delta when old/new parsed `Arc` are identical. Accept if 5 MiB
  helper edit p95 improves >=10% with non-increasing RSS and stale/equivalence
  tests pass; else reject/revert.

## Profiling findings

- Baseline 5 MiB JS open with scale limit `max_tokens=2M` hit
  `ResourceExceeded(max_tokens)` at 1,999,999 tokens / 1,000,001 nodes: open
  390 ms, RSS 222 MiB; apply 297 ms, apply RSS 335 MiB, peak 428 MiB, zero
  incremental reuse. 1 MiB completed and applied in 19.7 ms with 21,638 reused
  nodes.
- Isolated H1 probe with 4M tokens/nodes/50M steps: 5 MiB status `Complete`,
  apply 114 ms (-61%), apply RSS 238 MiB (-29%), peak 349 MiB, 104,694 reused
  nodes and 5.14 MB reused bytes, zero fallbacks/diagnostics.
- Helper repeated sync profile after H1: 5 MiB sync ~199–214 ms, context
  261–273 MiB RSS, final 292–308 MiB; parsed outline/source clones and legacy
  `ParseResult` duplication remained.
- H2 profile: helper context RSS 261 MiB, sync ~179–183 ms, final 293 MiB;
  5 MiB edit p95 211.7 -> 187.5 ms, RSS 430.9 -> 393.5 MiB.
- H3 component profile (`large-components` on 5 MiB): relationship active
  23.0 -> 6.6 ms, workspace replace 12.0 -> 5.1 ms, source fingerprint copies
  eliminated; helper sync ~179 -> 143–152 ms; 5 MiB edit p95 160.8 ms,
  RSS 393.6 MiB. H3 also improved 10k edit p95 0.253 -> 0.178 ms and 1 MiB
  edit p95 38.4/36.7 ms in controlled runs.
- Remaining core apply phase profile on 5 MiB (H1+H2+H3): source 3.0 ms,
  incremental lex 53.1 ms (full prefix token/checkpoint/state copy), reuse
  collection 22.4 ms (104,694 candidates), parser 33.1 ms, tree assignment
  10.1 ms; total 121.8 ms. This is the dominant remaining 5 MiB frontier.
- 50k index component profile (H3 final): workspace index 188 MiB RSS
  (3,827,252 declarations; 24-byte packed symbols ~92 MiB, name arena,
  name-hash/index maps) and compact relationship index 57 MiB RSS; helper
  243.16 MiB. Reaching 128 MiB requires >100 MiB workspace representation
  redesign, not a bounded patch.

## Accepted results

### H1 — accepted (scale Core limits)

Helper `--scale` parse limits now 4M tokens / 4M nodes / 50M steps; default
helper/runtime limits unchanged. 5 MiB Core document becomes Complete with
zero fallbacks/diagnostics and full node/byte reuse; no coverage reduction
(in fact stale `ResourceExceeded` status is removed for the frozen 5 MiB
workload).

### H2 — accepted (Arc ownership)

`DocumentState` retains `Arc<str>` source and `Option<Arc<ParseResult>>`; helper
open/context/outline/sync share cloned arcs without full legacy parse clones.
Responses/coverage fields unchanged; helper tests 29 passed.

### H3 — accepted (fast internal identity + redundant work removal)

Internal source identities use deterministic 64-bit chunk/word hashing; public
relationship snapshot FNV fingerprints are unchanged. Sync skips passive
relationship re-index after active update and skips structural delta when the
parsed outline Arc is identical (preserving `coverage_uncertain` from
diagnostics). Stale candidate, fresh/incremental equivalence, local-binding,
qualified-precision, helper protocol and workspace tests pass.

### Final M23 measurements (release, shared host)

Host: load average 4.12/4.37/4.08 before, 3.83/4.26/4.06 after; MemAvailable
7,744/7,812 MiB; unrelated processes active; single final run; RSS/PSS are
per-process values.

| Workload | M22 baseline (`758641d`) | M23 final | Delta |
|---|---:|---:|---:|
| Idle helper | 3.19 MiB RSS | 3.09 MiB RSS | — |
| 10k helper register | 53.52 MiB / 3.15 s | 53.46 MiB / 3.93 s (host noise) | neutral |
| 50k helper register | 243.19 MiB / 22.5 s | 243.16 MiB / 16.86 s | RSS neutral, faster run |
| 10k normal edit p95 | 0.253 ms | 0.137 ms | -46% |
| 10k cross-file impact p95 | 2.471 ms | 1.737 ms | -30% |
| 10k×10k edit stress | 0% RSS growth | 0% growth, final 53.55 MiB | stable |
| 1k×100k edit stress | 0% growth | 0% growth, final 9.76 MiB | stable |
| 1 MiB edit p95 / RSS | 40.10 ms / 87.25 MiB | 33.60 ms / 80.90 MiB | -16% / -7% |
| 5 MiB edit p95 / RSS | 426.20 ms / 475.25 MiB | **144.34 ms / 384.28 MiB** | **-66% / -19%** |
| 5 MiB helper sync profile | ~298–338 ms | **131–150 ms** | -55% |
| 5 MiB helper context RSS | 261–273 MiB (post-H1) | 261 MiB context / 293 MiB final | stable/improved |
| 5 MiB scale registration | 335.6 ms / 31.50 MiB | 297.1 ms / 31.59 MiB | neutral |

H1/H2/H3 all pass their frozen acceptance criteria. 5 MiB edit latency is
still above the 50 ms stretch max and RSS above the M22 profile floor; 50k RSS
remains 243 MiB (above 128 MiB target, below 256 MiB max). No completion tag
is assigned; M23 remains PARTIAL.

## Rejected / deferred

- **Rejected/reverted H4 (50k compact name index):** a custom open-addressed
  two-array single-name table was implemented and qualified (workspace
  tests/accounting passed) but 50k workspace index RSS was 194,184 KB versus
  191,776 KB baseline and helper RSS 251.4 MiB versus 243.2 MiB because
  growth/reallocation high-water retention exceeded slot savings. Reverted;
  receipts `h4-index-50k.log`, `h4-scale-50k.log`, `h4-scale-1k.log`.
- **Rejected/reverted:** none of H1–H3 required revert.
- **Deferred (not implemented):** in-place append incremental lexing
  (would avoid the 53 ms prefix token/checkpoint copy on 5 MiB), O(edit)
  incremental root/reuse rebuild (avoid 22 ms collection + 33 ms parser over
  104,694 items), workspace columnar/interning redesign for 50k (needs >100
  MiB reduction; high regression risk; separate experiment), and explicit
  ES/Rust import-alias relationship facts (would require new snapshot/API
  binding evidence to avoid reintroducing M21 qualified/member false
  positives). Existing qualified/import limitation and 11-language grammar
  qualification remain unchanged.

## Candidate inventory (ranked for next loop)

1. **Large-document append lexer in place:** avoid full prefix token/state
   copy for EOF appends (~53 ms of 122 ms apply on 5 MiB); requires preserving
   fresh/incremental lex equivalence and convergence semantics across
   frontends.
2. **Incremental tree root reuse:** avoid collecting/reparsing all unchanged
   top-level items for EOF edits (~55 ms), preserving immutable tree and
   `WorkCounters` contracts.
3. **50k workspace representation:** columnar/compact symbol and name-index
   redesign to move toward 128 MiB, with full query/accounting equivalence.
4. **Import/qualified recall:** explicit module-alias binding facts with
   precision fixtures, keeping qualified/member exclusions until verified
   qualifier evidence exists.
5. **Grammar completeness:** existing frozen 11-language qualification suite
   stays green; no new regression measured.

## Receipts

`docs`/evidence receipts: `.cache/m22-scale/receipts/m23-*.log` (measurements,
host before/after, helper/component profiles), `h1-*`, `h2-*`, `h3-*`
experiment receipts, `m23-tools-check.log`/`.exit`, `final-helper-tests.log`
and `final-extension-tests.log` (rerun after this checkpoint), plus preserved
`final-*` M22 receipts. See [M22-SCALE.md](M22-SCALE.md) for frozen M22 scope
and baseline evidence.
