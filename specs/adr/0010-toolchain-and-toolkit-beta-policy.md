---
id: ADR-0010
status: accepted
date: 2026-12-12
supersedes: ADR-0007, ADR-0008
---

# ADR-0010: Toolchain and Toolkit Policy Until Beta

## Context
`ADR-0007` fixes the Rust minimum at 1.85. `ADR-0008` decision 3 fixes
`gpui-kit` 0.13.0 with `gpui-pre` `=0.3.16`. The human changed the policy:
until beta, follow the latest released versions.

## Decision
1. Supersede only the Rust minimum of `ADR-0007` and decision 3 of `ADR-0008`
   (fixed toolkit versions and their change process). All other decisions of
   both ADRs stay in force. `ADR-0009` stays in force.
2. From development through beta, use the latest released Rust stable.
3. Use the latest published `gpui-kit` that works with its matching
   `gpui-pre`. Add no other GUI toolkit.
4. Check for newer versions at each development update. Record the exact
   verified pair in the `tracewerk-gui` manifest and in `Cargo.lock`.
5. An ordinary update needs no new ADR.
6. Builds stay reproducible offline with the locked dependencies. The
   application makes no network access.
7. Stabilization branches start only after beta, by explicit human decision.
   No date starts them automatically.

## Rejected Alternatives
- **Keep fixed versions.** Updates would need a new ADR each time.
- **Stabilize on a date.** The human wants an explicit decision.

## Consequences
- `REQ-0048` checks the exact pair in manifest and lock file, not fixed numbers.
- Each update must pass the full checks before the pair changes.
