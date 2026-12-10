---
id: ADR-0004
status: accepted
date: 2026-12-10
supersedes: ADR-0003
---

# ADR-0004: Manifest Defaults, Intermediate File Schema, and Core Isolation

## Context
Baseline 1 fixes the default parent coverage rule to `all` with per-requirement `any` overrides (`HLR-0005`), requires optional diagnostic arrays in intermediate files, and prohibits subprocesses or network sockets inside `tracewerk-core` (`HLR-0007`). `ADR-0003` listed an unused `default_parent_coverage` key and omitted the core subprocess and network ban.

## Decision
This ADR supersedes `ADR-0003` while retaining its plain-text and Git-delegation principles:
1. **Manifest (`tracewerk.toml`):** Plain-text UTF-8 TOML at the workspace root holding `coverage_threshold` (default `100.0`), `gate_mode` (`"strict"` or `"advisory"`, default `"strict"`), optional `policies_dir` (default `".tracewerk/policies"`), and `[[sources]]` (`name`, `kind` in `markdown|yaml|text|junit`, `root`, `include`, `exclude`). Parent coverage rule defaults strictly to `all` with per-requirement `any` overrides.
2. **Per-requirement policy files (`<policies_dir>/<HEX16>.toml`):** One plain-text TOML file per requirement storing optional `title`, `note`, `status` (`active`, `deprecated`, `waived`), `rationale` (mandatory non-empty for `deprecated` and `waived`), `coverage` (`all` or `any`), and flat string `attributes`. Conflicting non-empty values between source and policy exit `2`.
3. **Intermediate file (`schema_version = 1`):** Canonical sorted plain-text JSON requiring `schema_version`, `requirements`, `links`, and `test_results`, with optional diagnostic arrays `malformed_tokens` and `warnings` defaulting to `[]`. Built-in source adapters emit this schema; `--intermediate` inputs bypass built-in source adapters and policy files.
4. **Core isolation:** `tracewerk-core` forbids spawning child processes (including Git) and opening network sockets. Authorship and change history are delegated to Git.

## Rejected Alternatives
- Editing `ADR-0003` in place: violates Leitwerk ADR immutability rules.
- Global `default_parent_coverage` manifest override: contradicts `HLR-0005` fixed `all` default with per-requirement `any`.

## Consequences
- `leitwerk fitness` enforces zero `std::process::Command` and `std::net::` usage under `product/crates/tracewerk-core/src/`.
- Two parallel Git branches adding distinct requirement files, policy files, and trace tokens merge without textual conflicts in Tracewerk-owned files.
- `tracewerk id --init-policy` creates new policy files only when absent (`exit 2` if present) and never modifies project source files.
