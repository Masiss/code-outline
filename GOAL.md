Advance code-outline toward a genuinely production-quality Core 0.1, following the approved product requirements, architectural contracts, roadmap and development plans.

Begin by reading PRODUCT.md, ARCHITECTURE.md, DESIGN.md, AGENTS.md, ROADMAP.md, HANDOFF.md and the active development plans. Reconcile them with the actual repository state.

This is autonomous software development, not another documentation stabilization, review campaign or collection of isolated optimizations.

Investigate the system, identify the most consequential remaining problems and resolve them at their root. Choose development priorities based on actual source, evidence, dependencies and system-wide impact.

Prioritize durable improvements to correctness, capability completeness, implementation quality, consolidation, performance and resource efficiency.

Treat maintainability, simplicity, cohesion, state ownership, composability, testability and reviewability as real engineering concerns. Do not accumulate accidental complexity merely to improve a benchmark or pass a fixture. Prefer removing unnecessary machinery over introducing additional layers, branches, caches or special cases.

You have technical autonomy within the approved contracts. Investigate alternatives, make evidence-backed decisions, evolve implementations and reconsider approaches when results justify it.

Use development plans to track progress toward roadmap outcomes, not to prescribe every implementation step. Create specific plans only when useful.

## Boundaries

- PRODUCT.md, ARCHITECTURE.md, DESIGN.md and AGENTS.md are read-only. Do not amend them or weaken their requirements.
- Preserve existing unrelated working-tree changes.
- Do not weaken tests, guardrails, qualification contracts, oracles, denominators or acceptance criteria.
- Resolve known verification tooling and regression coverage gaps before relying on their results.
- Preserve the untouched formal qualification reserve unless all applicable preconditions are satisfied and its use is authorized.
- Do not open new milestones, expand product scope, merge, push or release.
- Do not introduce a new engineering framework or documentation system.

## Development cycle

Continuously investigate, implement, verify and consolidate.

At meaningful checkpoints:

- Review the actual diff and system-wide consequences.
- Execute the appropriate verification tier.
- Record architectural decisions in ADRs when warranted.
- Preserve reproducible evidence using immutable receipt identities.
- Update the relevant development plans.
- Update the single HANDOFF.md.
- Create a meaningful local commit when permitted.

Do not stop after one successful fix or checkpoint. Continue with the next highest-value problem within the approved scope.

Do not repeatedly run expensive unchanged checks or pursue diminishing micro-optimizations. Respect build resource discipline and prioritize total engineering value, including development, verification, runtime and maintenance costs.

## Completion and stopping conditions

Work autonomously across multiple meaningful development checkpoints.

Continue until Core 0.1 is genuinely ready under its approved requirements, the available execution budget is exhausted, or a real blocker prevents further useful work.

If one workstream is blocked, continue another useful independent workstream rather than repeatedly attempting the same blocked operation.

Never manufacture completion by redefining the goal or its acceptance criteria.

Before stopping, leave the repository in a coherent, resumable state with accurate plans, verification evidence and HANDOFF.

Report actual accomplishments, unresolved problems, remaining risks, measured results and unverified claims.

Make substantial, durable progress on the product. Do not optimize for the number of commits, lines changed, tests added or milestones closed.
