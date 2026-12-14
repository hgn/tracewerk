---
name: rust-idioms
description: >-
  Enforce Tracewerk Rust Edition 2024 idioms, engine-first crate boundaries,
  explicit error handling, deterministic parallel scans, and compact verification.
---

# Skill: Rust Engineering Idioms (Tracewerk)

## Crate and Architecture Discipline
- Use Rust Edition 2024 with the latest stable Rust through beta (ADR-0010).
  Check Rust and the compatible GPUI Kit pair when updating the project.
  Keep the verified versions in the manifest and lockfile. Run CI with locked dependencies.
- Put `#![forbid(unsafe_code)]` at the crate root of `tracewerk-core` and `tracewerk-cli`.
- Keep `tracewerk-core` 100 percent headless: zero `println!`, `eprintln!`, `std::io::stdout`, `std::io::stderr`, `clap`, `std::process::Command`, or `std::net` usage (`ADR-0001`, `ADR-0004`).
- Keep `tracewerk-cli` thin: parse arguments with `clap`, call `tracewerk-core`, write diagnostics to `stderr`, write outputs to `stdout` or explicit file paths, and map errors to exit codes `0`, `1`, or `2`.

## Error Handling and Determinism
- Use typed domain errors with `thiserror`; never call `.unwrap()` or `.expect()` in non-test production files (`leitwerk fitness` rejects `.unwrap()`).
- Prefer `BTreeMap` and `BTreeSet` over `HashMap` and `HashSet` whenever iteration order reaches output, serialization, or diagnostics.
- After any `rayon` parallel scan, sort every collected vector by the exact canonical sort key in `specs/spec.md` before validation or rendering so outputs are bit-identical across runs.
- Normalize `\r\n` to `\n` in extracted multi-line text and always emit workspace-relative `/` paths.
- Keep source files small (pilot: target 2000 lines, cap 2500; maintain: cap 600).
  Split parsers, graph rules, and renderers into cohesive modules.

## Compact Verification Commands
- Run targeted checks first to save tokens:
  - `cargo test --manifest-path implementation/Cargo.toml --workspace -q`
  - `cargo clippy --manifest-path implementation/Cargo.toml --workspace --all-targets -- -D warnings`
- Formatting is not a review topic. Leitwerk runs `cargo fmt` on the host after every
  implementer run, and CI rejects unformatted code. Keep rustfmt style (100 columns).
- Review changes against `ADR-0001`, `ADR-0002`, and `ADR-0004` before handoff.
