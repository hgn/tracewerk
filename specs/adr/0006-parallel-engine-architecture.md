---
id: ADR-0006
status: accepted
date: 2026-12-11
supersedes: ADR-0001
---

# ADR-0006: Parallel Engine Architecture

## Context
`HLR-0007` makes performance a primary design goal for Baseline 1. Tracewerk
must use all available CPU cores by default and produce the same output
bytes at every worker count. `REQ-0036` measures speedup on the reference
workspace.

## Decision
1. Keep the engine-first Cargo workspace in `implementation/` as set by
   `ADR-0005`. Use Rust Edition 2024 with MSRV 1.85. `tracewerk-core` owns ID
   generation, scanning, source adapters, intermediate files, graph validation,
   coverage, impact, and JSON and Markdown rendering. Keep terminal I/O in
   `tracewerk-cli`, a thin `clap` client of the core library.
2. Keep the vetted dependencies `clap`, `serde`, `serde_json`, `toml`,
   `serde_yml`, `quick-xml`, `rayon`, `globset`, `walkdir`, `getrandom`, and
   `thiserror`, with zero database or network crates. In Baseline 2, add
   `tracewerk-gui` as a thin client of `tracewerk-core`. Use `egui` and `eframe`
   on `wgpu` to ship a single native GUI binary for each of Linux and Windows.
3. Extract each file with a pure function. It takes only the file bytes and
   source adapter configuration and returns records. It uses no shared mutable
   state. Associate records with their workspace-relative paths outside that
   function.
4. Use a data-parallel map with `rayon` over a thread pool. Use the caller's
   worker count to size the pool. An absent count or zero selects all CPU cores
   available to the process. The CLI always passes the all-core setting
   (`REQ-0037`).
5. Merge the records and sort them in canonical order before validation and
   output. Run graph validation, coverage, and report generation on the merged
   records. The thread count never changes the output bytes.
6. Use the per-file extraction boundary for a future verified cache. Its key
   will contain the file content hash, source adapter configuration, and
   Tracewerk version. Baseline 1 excludes caching.

## Rejected Alternatives
- **Absolute time gate in CI.** Run time depends on the hardware and can vary
  between CI runs on the same input.
- **Cache files by modification time in Baseline 1.** A file can change without
  a change to its modification time, which can return stale records.

## Consequences
- `leitwerk fitness` checks that `tracewerk-core` contains zero terminal I/O.
  The subprocess and network rules in `ADR-0004` apply under `implementation/`
  as set by `ADR-0005`.
- Unit tests compare outputs at 1, 2, and the default worker count (`REQ-0037`).
  The benchmark checks the median speedup and report bytes (`REQ-0036`).
- Baseline 1 release verification targets the single native Linux `x86_64`
  executable. Portable path handling supports future Windows builds.
