# ADR-20270101 — Preserve C/C++ declaration facts in alternate preprocessor branches

- Status: Accepted
- Date: 2027-01-01
- Authority: implementation decision within the existing grammar-dev C/C++
  declaration-subset scope; no product gate or frontend promotion changes

## Context

The shared C/C++ declaration lexer consumed `#else` and `#elif` together with
the rest of the alternate branch through `#endif`. A clean source such as
`#if X / int enabled; / #else / int disabled; / #endif` therefore retained the
first declaration and lost the second from the Core tree and L2 facts. In the
exposed Wave 8 development B seed, the current C preflight matched 136/150
positive declaration seeds before this fix. The C subset still does not
evaluate macros or expose conditional-branch syntax nodes.

## Decision

C and C++ declaration lexers keep alternate-branch payloads in the ordinary
lossless declaration stream. Directives remain trivia, and validation keeps
standalone `@` tokens inside every conditional branch exempt from C/C++
unexpected-token diagnostics. C# retains its existing alternate-branch skip:
its subset supports declarations whose single body is split between
preprocessor branches, which cannot be represented by concatenating both
bodies in the current grammar.

## Alternatives considered

- Keep skipping alternate branches: preserves the old projection but drops
  independently declared symbols and methods from the source facts.
- Keep every branch for every declaration lexer: C# branches can contribute
  two bodies to one declaration and invalidate the bounded parser's item
  structure.
- Evaluate preprocessor conditions: requires a macro environment and compiler
  semantics outside the current Core contract.

## Consequences and evidence

C/C++ source facts may contain declarations from mutually exclusive branches;
they are syntax candidates and do not identify the active compilation branch.
The schema continues to mark C preprocessor conditionals outside its modeled
syntax subset, and the generated frontends remain opt-in.

On the exposed B development manifest, C positive L2 seed recall changed from
136/150 to 150/150; negative rejection remained 150/150. C++ remained 144/150
positive and 149/150 negative. The evaluator reports `NOT_MEASURED`; labels are
unreviewed seed labels and this is not formal qualification. The frozen
`reserve-formal` split was not read or modified. See the current
[Gate C development receipt](../../.cache/qualification/core-0.1-dev/20270101-0708-c-preprocessor-branches/gate-c-evaluation.json),
SHA-256 `d2fe69ed6712f488b111d5358e8f154212836aa0de9642400e50c9c6f2a2f114`.
