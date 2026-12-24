# M27 — System-wide Architectural Evolution & Live Intelligence

## Frozen scope and acceptance criteria (written before substantive implementation)

**Baseline:** `3d7be6d` (M26 head), all M22–M26 implementations, evidence,
defaults, ceilings and unresolved gates preserved. Baseline receipts for this
campaign are under `.cache/m27/receipts/` (baseline 50k helper, 5 MiB profile,
edit profile, language-gap probe, Pi deterministic scenarios).

### Research inventory: observed symptoms and architectural roots

Source-level investigation and representative profiling distinguished symptoms
from causes:

1. **Ordinary local edits still perform document-wide tree work (core engine).**
   `IncrementalSession::apply_edit` always toggles the general path when the
   lex document is changed. It walks all old top-level children in
   `reuse_collector`, allocates a `ReuseCandidate` + descriptor and runs the
   boundary check for every unchanged item, then `parse_lexed_module_with_state`
   iterates all top-level tokens/items and rebuilds the whole root children
   vector. Measured on the frozen 5 MiB JS file (release): same-length
   identifier edit 54–66 ms (collect ~21 ms, parse/root ~31–35 ms,
   `bytes_reparsed=104726`); insertion/deletion 104–118 ms.
2. **Length-changing lex splice rewrites the entire lex document.**
   `incremental_lex_document` allocates fresh prefix/tail `Vec`s and copies
   every token, checkpoint and state for the whole suffix although only ~10–15
   bytes were relexed. Measured lex phase 59.9 ms (insert) / 57.8 ms (delete)
   versus 2.7 ms for the same-length prefix-preserving path.
3. **The Pi helper repeats document-wide work per edit.**
   On a 5 MiB JS sync the helper calls `parse_outline` (~57 ms), builds a fresh
   relationship snapshot (~90 ms) and computes structural/relationship deltas
   over 104k declarations even when the edit touched a few bytes. Relationship
   extraction recomputes all 261k usages and the remote-name set.
4. **Language intelligence coverage stops at five languages and has lexical
   gaps.** `lexical::lexical_supported` excludes C, C++, Java, C#, Vue and
   Svelte; `RelationshipSnapshot` has no import/export facts, no module
   resolution, no parameter/local scope tracking (so parameters and locals can
   appear as candidate usages), and cross-file impact is same-name-only.
5. **Workspace memory representation is the remaining 50k stretch gap.**
   Current 50k helper: 248,984 KiB RSS / 283,254,692 logical bytes; 3,827,252
   declarations. Packed symbols are 24 B each; per-file name arenas, hash maps
   and the separate compact relationship index duplicate ownership. 10k primary
   gates already pass (53.5 MiB / 64 MiB target).
6. **Pi live intelligence lacks import/scope precision and actionable
   import-aware change impact.** Post-edit feedback is bounded and low-noise,
   but a rename in an exported module cannot distinguish a truly imported
   alias from an unrelated same-name local, and cannot report an aliased
   import site as affected.

### Frozen hypotheses

- **H1 — Localized incremental root reconstruction.** For an edit contained in
  a bounded top-level region, reuse old root prefix/suffix children directly
  (validated through reused token segments) and parse only the affected token
  region, collecting statement candidates only from the affected old subtrees.
  Fall back to the existing general path on any invariant uncertainty.
  *Acceptance:* frozen 5 MiB release identifier edit `apply_edit` ≤ 20 ms
  (from 54–66 ms, ≥2.5x); exact fresh-parse equality (tree, diagnostics,
  status, lossless, work invariants) across deterministic and randomized
  same-length/insertion/deletion/middle/deep edits; no retained-memory
  regression; existing incremental/checkpoint/qualification suites pass.

- **H2 — In-place length-changing lex splice.** Splice arbitrary edits into
  the owned `LexDocument` in place, preserving prefix storage and shifting the
  reused tail without allocating/copying the whole document; exact fallback
  when convergence invariants fail. *Acceptance:* frozen 5 MiB insertion/deletion
  lex phase ≤ 25 ms (from 53–62 ms, ≥2.5x) and end-to-end `apply_edit` ≤ 45 ms
  with H1; fresh token/checkpoint/state/diagnostic equality and randomized
  incremental-lex equivalence; no memory growth.

- **H3 — 11-language scope/binding/import relationship facts.** Add explicit
  import/export facts, language-aware lexical profiles, parameter/local/block
  binding evidence and qualified resolution across all 11 languages
  (component files scan script blocks). Workspace-level resolution maps
  explicit imports to registered files and uses them for cross-file impact;
  unsupported semantics remain explicitly marked. *Acceptance:* all 11
  languages report `lexical_usages=true` on supported snippets; a frozen
  15+ scenario edit-impact suite improves true affected-location recall versus
  baseline (import alias, import site, shadowed/local/member precision) with
  zero new false positives on unrelated/local/member cases; snapshots/deltas
  remain bounded and fresh-equivalent; 32 KB extraction/delta performance does
  not regress >20%.

- **H4 — Pi live coding intelligence.** Surface import/scope-aware change
  impact in automatic post-edit feedback and helper protocol: report imported
  alias usages and import sites with explicit evidence; suppress local/shadow
  and member false positives; keep unrelated edits silent; preserve compact
  bounded feedback, stale Code Guard and inactive-retrieval behavior.
  *Acceptance:* deterministic extension/helper scenarios across JS/TS,
  Python, Rust, Go, Java/C#/C/C++ pass; frozen native-Pi workflow suite
  (deterministic protocol harness; real-agent trials if an available model
  endpoint permits) shows improved recall/precision over baseline; feedback
  ≤400 chars and no unnecessary feedback on unrelated edits.

- **H5 — Compact workspace/relationship representation.** Adaptive compact
  declaration packing (16 B for bounded files, wide fallback), flatter name
  index, and compact relationship index ownership (interned name arena,
  single path ownership, reduced map overhead) preserving every public query,
  rejection, accounting and update contract. *Acceptance:* 50k helper RSS
  reduced ≥25% from 248,984 KiB (target ≤160 MiB, stretch 128 MiB) with
  0 rejected files and exact lookup/context/update parity; 10k RSS ≤64 MiB
  target preserved; 10k×10k edit stress growth ≤5%; 32 KB and 50k index/update
  throughput not materially regressed; remaining gap to 128 MiB reported
  honestly if not reached.

### Non-goals and preserved gates

No twelfth language, no new runtime dependency, no default feature/limit
change, no LSP/compiler/type inference/zg dependency, no weakening of
conflict/recovery/lossless/package/mixed-source contracts or historical M22–M26
qualification evidence. Every accepted change is verified with
`tools/check.sh`, helper tests, extension tests and targeted fresh-equivalence
suites; rejected experiments retain their receipts.
