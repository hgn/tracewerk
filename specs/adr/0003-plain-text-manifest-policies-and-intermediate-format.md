---
id: ADR-0003
status: accepted
date: 2026-12-10
supersedes: null
---

# ADR-0003: Plain-Text Manifest, Policy Files, and Intermediate Format

## Context
Tracewerk must support parallel Git branches without merge conflicts, avoid binary or SQL databases, delegate user authorship and change history to Git, and decouple future external adapters (ReqIF, Jira, DOORS, Artifactory CI gatherers) from the analysis core.

## Decision
1. **Global manifest (`tracewerk.toml`):** Plain-text UTF-8 TOML at the workspace root holding global settings (`coverage_threshold`, `gate_mode`, `default_parent_coverage`, `policies_dir`) and `[[sources]]` entries (`name`, `kind`, `root`, `include`, `exclude`).
2. **Per-requirement policy files (`.tracewerk/policies/<HEX16>.toml`):** One plain-text TOML file per requirement storing optional `title`, `note`, `status` (`active`, `deprecated`, `waived`), `rationale` (mandatory for `deprecated` and `waived`), `coverage` (`all` or `any`), and flat string `attributes`. Per-requirement fields in Markdown/YAML sources merge with policy files; conflicts between source and policy for the same field fail with `exit 2`.
3. **Open intermediate format (`schema_version = 1`):** Canonical sorted plain-text JSON containing `requirements`, `links`, and `test_results`. Built-in adapters emit this schema, and `tracewerk check` / `tracewerk impact` accept one or more `--intermediate` files directly without running built-in source adapters.
4. **No built-in auth or change log:** Authorship and edit history rely exclusively on Git.

## Rejected Alternatives
- Embedded SQLite database: binary diffs break Git review and branch merges.
- Single monolithic policy list inside `tracewerk.toml`: concurrent branches adding policies collide at the end of the list.
- Internal Rust trait only (no serialized intermediate format): blocks external CI pipelines from feeding remote ALM/Artifactory data.

## Consequences
- Two branches adding distinct requirement files, policy files, and trace tokens merge with zero textual conflicts in Tracewerk-owned files.
- `tracewerk id --init-policy` creates a new policy file only if absent (`exit 2` if already present) and never modifies user source files.
