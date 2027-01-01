# ADR-20270101 — Model conditional C++ function headers sharing one body

- Status: Accepted
- Date: 2027-01-01
- Authority: implementation decision within the existing grammar-dev C/C++
  declaration-subset scope; no product gate or frontend promotion changes

## Context

Retaining alternate C/C++ preprocessor branch payloads keeps declarations from
mutually exclusive branches, but a declaration whose header is split across a
conditional branch can place several opening function headers before one
shared body (for example libopenmpt's `wmain`/`main` entry-point headers). The
generated C++ subset previously modeled one header per body, so the frozen C++
corpus reported `MissingToken` at EOF.

## Decision

The C++ subset grammar accepts a conditional header chain
`function_header LBRACE function_definition` recursively, producing nested
`function_definition` nodes whose innermost node owns the shared balanced body.
The opening brace of each branch header remains an ordinary lossless token and
no source byte is duplicated or dropped. `group_tokens` is marked GLR because
the parser must defer choosing between a normal block body and another
conditional header; existing `head_atom` GLR coverage bounds the fork.
C++ declaration lowering descends through nested branch definitions so every
alternate header contributes a declaration fact with its own name and
signature span.

## Alternatives considered

- Skip alternate C++ branches as C# does: contradicts the accepted C/C++
  branch-retention decision and drops declarations from facts.
- Emit synthesized braces or declarations: would require zero-width invented
  structure and diagnostics or lose lossless source correspondence.
- Make every C++ function body an opaque group: loses structural body parsing
  and existing statement/expression coverage.

## Consequences and evidence

Mutually exclusive branch headers remain explicit syntax candidates without
active-branch semantics; preprocessor conditionals stay outside the modeled
syntax subset. The generated C++ table gains nine bounded GLR conflicts on the
existing deferred header/body decision, and the C++ declaration-fact
regression covers branch headers sharing one body. The frozen generated corpus
test passes all 12 C++ files alongside the unchanged other language corpora.

The deferred decision is kept bounded in large namespace items: GLR conflict
forks are pushed so the work stack processes Shift before Reduce, resolving a
dead recursive-header branch before another independent function conflict
queues, while `if`/`for`/`while`/`switch`/`catch` are keyword terminals
excluded from function headers so control-flow blocks cannot match the
recursive alternative. Regenerated C++ tables remove the exposed
`max_glr_branches` rollbacks on the Catch2 amalgamated source while preserving
conditional-header lowering and corpus coverage. Canonical gate `r20` passes
on `1ac51ad`.
