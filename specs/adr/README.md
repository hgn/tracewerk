# Architecture Decision Records (ADRs)

Record every structural or technology decision as `NNNN-short-slug.md` (max 60 lines).
Never edit an accepted ADR (`status: accepted`). Create a new ADR with `supersedes: ADR-NNNN`.

## Index

- [ADR-0001: Rust Workspace and Engine-First Architecture][adr-0001]
- [ADR-0002: Trace Token Grammar and Compact Hex IDs][adr-0002]
- [ADR-0003: Plain-Text Manifest, Policy Files, and Intermediate Format][adr-0003]
- [ADR-0004: Manifest Defaults, Intermediate File Schema, and Core Isolation][adr-0004]
- [ADR-0005: Implementation Directory Name][adr-0005]
- [ADR-0006: Parallel Engine Architecture][adr-0006]
  (YAML dependency superseded by ADR-0007)
- [ADR-0007: YAML Parser and MSRV][adr-0007]
- [ADR-0008: Desktop Pilot Architecture][adr-0008]
  (GUI choices of ADR-0006 decision 2 and ADR-0001 superseded;
  decision 4 superseded by ADR-0009)
- [ADR-0009: Desktop Font Roles and OS Fallback][adr-0009]
  (supersedes only ADR-0008 decision 4)
- [ADR-0010: Toolchain and Toolkit Policy Until Beta][adr-0010]
  (supersedes only the Rust minimum of ADR-0007 and ADR-0008 decision 3)

[adr-0001]: 0001-rust-workspace-and-engine-first-architecture.md
[adr-0002]: 0002-trace-token-grammar-and-hex-ids.md
[adr-0003]: 0003-plain-text-manifest-policies-and-intermediate-format.md
[adr-0004]: 0004-manifest-defaults-and-core-isolation.md
[adr-0005]: 0005-implementation-directory.md
[adr-0006]: 0006-parallel-engine-architecture.md
[adr-0007]: 0007-yaml-parser-and-msrv.md
[adr-0008]: 0008-desktop-pilot.md
[adr-0009]: 0009-font-fallback.md
[adr-0010]: 0010-toolchain-and-toolkit-beta-policy.md
