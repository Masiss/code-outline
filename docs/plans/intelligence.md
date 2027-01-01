# Intelligence plan

## Objective

Meet PRODUCT L2–L4 reliability and the approved L5a lifecycle boundary across
supported languages and consumers.

## Current state

**Implementation exists; formal independent evidence is incomplete.** Source
contains declaration lowering, shared facts, bounded workspace and relationship
indexes, lexical binding candidates, cross-file candidate tracking and live
checks. Tests cover runtime and consumer paths, but those facts do not establish
the independent per-tier and per-language sample sizes required by M32 Gate C.
Gate C remains NOT MEASURED as a formal gate. Gate D is a partial 7/11-language
pilot and is NOT PASS as a formal gate. L5a default ON remains owner-approved
for development and qualification; it is not automatically Qualified.

Evidence: [M32 Gate C–D](../M32-GATE-MATRIX.md), [Wave 2 vertical roles](../research/WAVE2-VERTICAL-ROLES-20261228.md), [Wave 3 member ownership and L4](../research/WAVE3-MEMBER-OWNERSHIP-AND-TYPED-L4-20261228.md), and the [Wave 8 frozen contract](../research/WAVE8-QUALIFICATION-CONTRACT-20261228.md).

The current resolution boundary remains lexical/import-candidate based. It does
not provide a full module graph (including complete re-export/star-import
handling), implicit Go interface satisfaction, path-sensitive full-CFG
narrowing, general type inference/variance or compiler-grade macro semantics.
These limits are part of the current scope assessment; an unresolved candidate
must remain uncertain rather than being promoted to semantic proof.

## Remaining work

| Work item | State | Evidence / completion condition |
|---|---|---|
| L2 structural roles and declaration facts | Partial | The current exposed B unreviewed seed preflight matches C, TypeScript and Vue 150/150 positive; C++ 144/150 and JavaScript 148/150. Negative rejection is 150/150 for C and Vue, 148/150 for TypeScript, 149/150 for C++, and 150/150 for JavaScript. These are truncated seed metrics with `formal_status = NOT_MEASURED`, not qualified precision/recall. The six uncovered C++ seeds are local declarations inside Catch2 `GIVEN`/`SECTION` test-macro bodies; the two JavaScript seeds are named UMD wrapper function expressions in lodash distribution files. Their label scope needs review before they justify parser changes. All independent per-tier/language contracts remain open. |
| L3 scope and binding | Partial | Meet frozen precision/recall and false-alert contracts with independent labels; preserve ambiguity and uncertainty. |
| L4 resolution and impact | Partial | Meet per-language resolution, relationship and affected-location contracts; retain lexical-candidate semantics where proof is unavailable. |
| Producer/consumer consistency | Ongoing | Verify runtime, workspace, relationship, query and Pi consumers use evidence for the same source revision and expose coverage. `DeclarationFacts` now reports cumulative fact-stage work counters, and mixed-document declaration facts reuse same-request embedded region parses using engine-owned `SourceIdentity`. |
| L5a live-check qualification | Open | Complete independent 11-language contract, ON/OFF control, repair-fix and resource-overhead dimensions before a qualified claim. |

## Dependencies

Gate C/D labelers and evaluators must be independent from parser output and
match the frozen Wave 8 contract. Parser facts may improve iteratively on the
development corpus; reserve data remains untouched until tooling and preflight
are clean.

## Completion evidence

Report each tier, language, workload and negative/ambiguous class independently.
Include exact source and corpus identities, coverage, freshness, precision,
recall and false-alert results. L5a status is never inferred from runtime
availability or a seeded test suite.
