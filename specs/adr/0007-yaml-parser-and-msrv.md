---
id: ADR-0007
status: accepted
date: 2026-12-12
supersedes: ADR-0006
---

# ADR-0007: YAML Parser and MSRV

## Context

The YAML source adapter needs per-node source spans to report diagnostics at the
relevant locations in YAML source files (`REQ-0002`). The operator selected the
YAML parser in clarification #52.

## Decision

Use `saphyr-parser` for the YAML source adapter. It provides the per-node source
spans needed for diagnostics. This supersedes only the YAML dependency choice
in `ADR-0006`, decision 2, lines 22-24.

The minimum supported Rust version (MSRV) remains Rust 1.85, as decided by the
operator in #51. All other `ADR-0006` decisions stay in force.

## Rejected Alternatives

- With `serde_yml`, the adapter would need to recover each node's source span
  from the YAML source file after deserialization.

## Consequences

- The YAML source adapter can use the source span of the relevant YAML node
  when it reports a diagnostic.
- The selected dependency version must build with Rust 1.85.
