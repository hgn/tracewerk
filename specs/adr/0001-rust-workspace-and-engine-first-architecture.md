---
id: ADR-0001
status: accepted
date: 2026-12-10
supersedes: null
---

# ADR-0001: Rust Workspace and Engine-First Architecture

## Context
Tracewerk must run offline as a single native executable, scan 10,000 requirements and 5,000 files in under 3 seconds in parallel, and support a cross-platform single-binary desktop GUI in Baseline 2 without duplicating analysis logic.

## Decision
Build Tracewerk in Rust (Edition 2024, MSRV 1.85) under `product/` using an engine-first Cargo workspace:
- `product/crates/tracewerk-core`: pure library owning ID generation, scanning, source adapters, intermediate JSON, graph validation, coverage, impact, and JSON/Markdown rendering with zero terminal I/O dependencies.
- `product/crates/tracewerk-cli`: thin CLI binary (`tracewerk`) using `clap` that delegates all domain operations to `tracewerk-core`.
- Baseline 2 will add `product/crates/tracewerk-gui` using `egui`/`eframe` on `wgpu` as a thin client over `tracewerk-core`, shipping as a single native binary for Linux and Windows.

Use a small vetted dependency set (`clap`, `serde`, `serde_json`, `toml`, `serde_yml`, `quick-xml`, `rayon`, `globset`, `walkdir`, `getrandom`, `thiserror`) with zero database or network crates.

## Rejected Alternatives
- Python CLI with PyInstaller: slower parallel scanning on 15,000+ artifacts, harder single-binary packaging, and poor fit for a native GPU-accelerated GUI.
- Electron or webview desktop UI: large runtime footprint and weak fit for lightweight single-binary delivery.
- Monolithic single binary crate mixing CLI I/O and domain logic: prevents headless reuse by Baseline 2 GUI and weakens library test seams.

## Consequences
- `leitwerk fitness` enforces zero `std::io::stdout`/`stderr` or `println!`/`eprintln!` calls inside `tracewerk-core`.
- Parallel scanning via `rayon` must sort all collected records canonically before validation and output to guarantee bit-identical determinism.
- Release verification in Baseline 1 targets Linux `x86_64`; portable path handling keeps Windows single-binary builds straightforward.
