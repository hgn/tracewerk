---
id: ADR-0017
status: proposed
date: 2026-12-21
supersedes: ADR-0006
---

# ADR-0017: Public Distribution Channels and Package Names

## Context
Tracewerk has no published version. `HLR-0013` asks for a GitHub release first
and for crates.io packages in a later slice. `ADR-0006` decision 1 names the
CLI crate `tracewerk-cli`, but users know the executable as `tracewerk`. A
version on crates.io is permanent.

## Decision
1. **First channel:** Publish each version as a GitHub release with one
   prebuilt release archive for Linux x86_64 and one SHA256 file. The first
   version is `0.1.0`.
2. **Second channel:** Publish on crates.io in a later slice. The package names
   are `tracewerk-core`, `tracewerk` and `tracewerk-gui`. `tracewerk-gui` does
   not block the other two.
3. **Crate name:** Supersede only the crate name `tracewerk-cli` in `ADR-0006`
   decision 1. The crate becomes `tracewerk`. This takes effect with the
   crates.io slice. Until then the crate keeps its name. The directory
   `implementation/crates/tracewerk-cli/` can stay. All other decisions of
   `ADR-0006` stay in force.
4. **Version:** All three packages have one common version. The tag is `v` plus
   this version. A version means the same source in both channels.
5. **Packaging:** A project packaging script under `implementation/` builds the
   release archive. The project-owned GitHub workflow calls it after the
   Leitwerk release workflow created the release.
6. **Human start:** A human starts every publication in both channels.
7. `0.1.0` is before beta. The policy of `ADR-0010` stays in force.

## Rejected Alternatives
- **crates.io first:** each user needs a Rust toolchain and the desktop build
  libraries, and a wrong version cannot be replaced.
- **Archive built in the Leitwerk release workflow:** Leitwerk manages that
  workflow for every project, so Tracewerk would wait for a Leitwerk change.
- **Publish the crate as `tracewerk-cli`:** the package name would differ from
  the executable name in `cargo install`.
- **Rename the crate now:** the GitHub release does not need it.

## Consequences
- The packaging script can be tested offline without GitHub.
- The crates.io slice renames the crate and adds its own requirements. The
  package names are not reserved before that slice.
- The `tracewerk-core` API has no stability promise during `0.x`.
