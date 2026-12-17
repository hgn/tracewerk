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
- Keep source files small (phase develop: target 2000 lines, cap 2500; phase maintain: cap 600).
  Split parsers, graph rules, and renderers into cohesive modules.

## Compact Verification Commands
- Run targeted checks first to save tokens:
  - `cargo test --manifest-path implementation/Cargo.toml --workspace -q`
  - `cargo clippy --manifest-path implementation/Cargo.toml --workspace --all-targets -- -D warnings`
- Formatting is not a review topic. Leitwerk runs `cargo fmt` on the host after every
  implementer run, and CI rejects unformatted code. Keep rustfmt style (100 columns).
- Review changes against `ADR-0001`, `ADR-0002`, and `ADR-0004` before handoff.

## Build Output and Disk Use
- Keep debug builds small. The workspace manifest sets the debug info level (#264); never raise it in a ticket.
- Each top-level file in a crate's `tests/` links the full dependency graph again. When a crate has
  `tests/main.rs`, add new integration tests as a module there, never as a new top-level file.
- Leave no generated files behind: no logs, screenshots, coverage or benchmark output in the work
  tree. Create temporary files with `tempfile` so they are removed when dropped.
- Build output stays in `CARGO_TARGET_DIR` (`.cache/cargo-target` in Leitwerk runs) or
  `implementation/target/`. Never commit it or copy it elsewhere.
