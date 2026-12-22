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
  (YAML dependency superseded by ADR-0007; crate name `tracewerk-cli` superseded by
  ADR-0017 from the crates.io slice on)
- [ADR-0007: YAML Parser and MSRV][adr-0007]
- [ADR-0008: Desktop Pilot Architecture][adr-0008]
  (GUI choices of ADR-0006 decision 2 and ADR-0001 superseded;
  decision 4 superseded by ADR-0009)
- [ADR-0009: Desktop Font Roles and OS Fallback][adr-0009]
  (supersedes only ADR-0008 decision 4)
- [ADR-0010: Toolchain and Toolkit Policy Until Beta][adr-0010]
  (supersedes only the Rust minimum of ADR-0007 and ADR-0008 decision 3)
- [ADR-0011: Session-Only Drafts and Clipboard Transfer][adr-0011]
  (proposed; supersedes no ADR)
- [ADR-0012: Dashboard, Task Navigation, and Keyboard Map][adr-0012]
  (proposed; supersedes no ADR)
- [ADR-0013: Adaptive Layout, Resolutions, and Contrast][adr-0013]
  (proposed; decision 4 superseded by ADR-0015)

- [ADR-0014: Headless workspace queries](0014-headless-workspace-queries.md)
- [ADR-0015: Content-Fitted Side Panes][adr-0015]
  (supersedes only ADR-0013 decision 4)
- [ADR-0016: Origin System Key and Origin Icon Policy][adr-0016]
  (proposed; adds the optional origin key to ADR-0004 decision 3, supersedes no ADR)
- [ADR-0017: Public Distribution Channels and Package Names][adr-0017]
  (proposed; supersedes only the crate name `tracewerk-cli` in ADR-0006 decision 1)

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
[adr-0011]: 0011-clipboard-drafts.md
[adr-0012]: 0012-task-navigation.md
[adr-0013]: 0013-adaptive-layout.md
[adr-0015]: 0015-content-fitted-side-panes.md
[adr-0016]: 0016-origin-system-and-origin-icons.md
[adr-0017]: 0017-public-distribution-channels.md
