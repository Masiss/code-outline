# ADR-20270101 — Localized recovered reconstruction owns region diagnostics

- Status: Accepted
- Date: 2027-01-01
- Authority: implementation decision within ARCHITECTURE §3.3 localized
  reconstruction and existing frontend contracts; no product gate or
  qualification denominator changes

## Context

`IncrementalSession` may reconstruct a bounded top-level region from the old
tree while reusing proven-unchanged prefix/suffix children. On recovered
documents, diagnostics outside the edited span previously forced a full
fallback unless `Frontend::localized_region_owns_diagnostics()` guaranteed that
reparsing a region regenerates every diagnostic whose span lies in that region.
JavaScript/TypeScript, Python and component documents need that guarantee to
localize recovered edits, but recovered top-level items can emit lookahead
diagnostics whose spans land on the next item's first token. Dropping all old
region diagnostics while reparsing only part of the region could therefore
lose a diagnostic emitted by an absorbed/adjacent dirty item.

## Decision

JavaScript/TypeScript, Python and Vue/Svelte component frontends opt into
`localized_region_owns_diagnostics()`. Before dropping region diagnostics, the
localized driver expands the reparsed region left and right across contiguous
top-level nodes flagged `ERROR`, `RECOVERED`, `PARTIAL` or `CONTEXT_SENSITIVE`
at the region boundaries, finishing on a clean node whenever possible. This
ensures dirty boundary items that may own cross-item lookahead diagnostics are
reparsed and their diagnostics regenerated, while clean prefix/suffix items
remain reusable. Any diagnostic still straddling a reuse/reparse boundary
falls back to the conservative driver. No cross-request cache or new
diagnostic ownership metadata is introduced.

When a recovered edit re-parses a top-level item that extends beyond the old
suffix boundary, the driver retries through end of document and keeps only
prefix reuse. Trees that subdivide raw tokens (component templates, JSX/TSX)
retain out-of-place lexing so root-child byte boundaries can be mapped to raw
token indices. JavaScript/TypeScript also declare validation findings
region-owned because repeated-at-sign findings are regenerated from lexed and
item diagnostics; parser state is reset whenever force-fresh applies.
Generated frontends with brace/semicolon documents synthesize whole-document
validation findings during localized reconstruction: items containing a
finding skip structural rewriting so fresh fast-document tree shape is
preserved, wrapper nodes flatten into canonical top-level children only for
those validation-synthesizing generated frontends (custom per-item frontends
retain their canonical top-item wrapper), and region-external findings must
match carried shifted diagnostics.

Lexer checkpoint correctness supports the same fresh-equivalence contract:
component lexer checkpoints include marker/tag lookahead examined while
producing earlier tokens, and JavaScript lexer state encodes whether the byte
before a token boundary is `@` because the repeated-at-sign diagnostic depends
on it. Component template validation also advances past stray tag slashes with
an explicit unexpected-token diagnostic instead of stalling.

## Alternatives considered

- Keep recovered-state fallback for these frontends: correct but forfeits
  localized reuse and fact-stage savings on ordinary recovered edits.
- Attribute diagnostics by span containment/blame metadata: requires a new
  diagnostic-to-node ownership contract across every frontend and session
  state; not justified before a concrete need.
- Reuse dirty nodes without reparsing them: cannot prove regenerated lookahead
  diagnostics when adjacent tokens change.

## Consequences and evidence

Recovered edits localize when dirty boundary nodes are absorbed and clean
outside items can be reused; otherwise the driver returns `None` and the
conservative path reproduces fresh output. Randomized edit parity tests cover
JavaScript, TypeScript, Python, Vue and Svelte over recovered and clean bases,
including a regression for cross-item lookahead diagnostics and recovered
component localization. These development tests establish behavioral parity
under the canonical gate; they do not change formal qualification status.
