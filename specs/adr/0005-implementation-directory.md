---
id: ADR-0005
status: accepted
date: 2026-12-10
supersedes: ADR-0001
---

# ADR-0005: Implementation Directory Name

## Context
`ADR-0001` places the Rust workspace under `product/`, and `ADR-0004` names
`product/crates/tracewerk-core/src/` as the scope of the core isolation check.
Leitwerk v0.8.0 renames its managed code directory from `product/` to
`implementation/`. The word "product" suggests a commercial product, but
Tracewerk is open source, and the directory holds whatever implements the
specs. Leitwerk has no setting for the old name.

## Decision
This ADR supersedes `ADR-0001` while retaining all its other decisions, as
`ADR-0004` did for `ADR-0003`.
1. The Rust workspace lives under `implementation/`. Every path that
   `ADR-0001` and `ADR-0004` give under `product/` now reads `implementation/`
   with the same remainder, for example `implementation/crates/tracewerk-core`.
2. All other decisions in `ADR-0001` and `ADR-0004` stay unchanged.
3. Baseline `baseline-1.1` updates the same path in `specs/spec.md` and
   `specs/requirements.yaml` (`REQ-0028`, `REQ-0033`). No requirement changes
   its meaning.

## Rejected Alternatives
- **Keep `product/`:** Leitwerk would need a configurable code directory,
  which adds complexity for a name only.
- **Wait for Baseline 2:** Every Feature Slice until then would add more code
  and more open branches to move.

## Consequences
- `leitwerk fitness` rules, role card mounts, CI, the `Makefile`, and test
  helpers use `implementation/`.
- Open branches merge `main` once; Git follows the rename.
