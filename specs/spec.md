# Specification: Tracewerk Baseline 1 (v0.1)

## Problem and Goal
Engineering teams store requirements, architecture notes, source code, and test
reports across separate plain-text files and tools. Tracewerk provides an
offline, Git-native, non-intrusive traceability engine and headless CLI within
a single local workspace. It extracts structured requirements, typed trace
tokens, and JUnit XML outcomes into an open JSON intermediate format, validates
graph integrity, computes transitive coverage and bidirectional impact, and
renders deterministic JSON and Markdown reports at parallel speed.

## User Flows
1. **Generate Decentralized IDs and Optional Policy Stub (`REQ-0007`, `REQ-0008`):**
   A contributor runs `tracewerk id --role DEF --title "Enforce TLS"` (or
   `--init-policy`) to mint a compact 16-character uppercase hex ID offline
   without touching existing source files.
2. **Extract Sources to Intermediate JSON (`REQ-0001`..`REQ-0006`, `REQ-0009`, `REQ-0010`, `REQ-0024`):**
   A user or CI job runs `tracewerk extract` against `tracewerk.toml` to parse
   Markdown, YAML, plain-text source files, JUnit XML reports, and policy files
   into canonical `schema_version = 1` intermediate JSON.
3. **Validate Integrity, Evaluate Coverage, and Emit Reports (`REQ-0005`, `REQ-0006`, `REQ-0010`, `REQ-0012`..`REQ-0018`, `REQ-0021`, `REQ-0022`, `REQ-0024`):**
   A developer or CI pipeline runs `tracewerk check` (from `tracewerk.toml` or
   one or more `--intermediate` files) to detect all input and graph violations,
   evaluate transitive `all`/`any` coverage, and emit terminal diagnostics on
   `stderr` plus JSON and/or Markdown reports.
4. **Query Bidirectional Impact (`REQ-0006`, `REQ-0012`, `REQ-0019`, `REQ-0021`, `REQ-0024`):**
   Before changing a requirement, an engineer runs `tracewerk impact <ID>...`
   to list all transitive upstream and downstream requirements, `ARCH` links,
   `IMPL` code locations, and `VER` tests.
5. **Parallel Git Collaboration and Performance Gate (`REQ-0011`, `REQ-0020`, `REQ-0023`, `REQ-0025`):**
   Contributors add requirements, policy files, and trace tokens on parallel
   branches without merge conflicts, run the standalone Linux binary offline,
   and pass the 10,000-requirement parallel reference benchmark under 3 seconds.

## Interfaces and Data Contracts

### CLI Surface (`REQ-0008`, `REQ-0019`, `REQ-0021`)
- `tracewerk id [--count N] [--role DEF|REF|ARCH|IMPL|VER] [--title TEXT] [--note TEXT] [--init-policy] [--manifest PATH]`
  - Default `--count 1`. Prints one ID or `TW:<ROLE>:<HEX16>` (with `# <title>` when `--title` is given) per line on `stdout`.
  - `--init-policy` writes `.tracewerk/policies/<HEX16>.toml` (or `policies_dir` from manifest) only if absent; exits `2` if it exists.
- `tracewerk extract [--manifest PATH] [--out PATH]`
  - Reads `tracewerk.toml` (default `./tracewerk.toml`), writes `schema_version = 1` intermediate JSON to `stdout` or `--out`.
- `tracewerk check [--manifest PATH] [--intermediate FILE]... [--format terminal|json|markdown] [--out PATH] [--json-out PATH] [--md-out PATH]`
  - If one or more `--intermediate` files are passed, built-in source adapters do not run.
  - Diagnostics and warnings always go to `stderr`. Single-format output goes to `stdout` or `--out`. Emitting both JSON and Markdown in one call requires both `--json-out` and `--md-out` (`exit 2` if `--out` conflicts with `--json-out`/`--md-out`).
- `tracewerk impact <ID>... [--manifest PATH] [--intermediate FILE]... [--direction upstream|downstream|both] [--format terminal|json|markdown] [--out PATH]`
  - Deduplicates repeated IDs; unknown or malformed IDs exit `2`. Default `--direction both`.

### Exit Codes and Precedence (`REQ-0012`, `REQ-0013`, `REQ-0014`, `REQ-0018`, `REQ-0021`)
- `2`: Usage, configuration, manifest, policy-conflict, missing-rationale, workspace-escape, symlink-loop, invalid UTF-8, lone-CR, malformed YAML/Markdown/intermediate JSON, 0-byte/unparsable JUnit XML, or unknown impact ID. Always takes precedence over exit `1`; when any exit-2 error occurs, report all input errors on `stderr` and skip graph checks.
- `1`: Graph integrity violation (duplicate `DEF`, unresolved target, malformed trace token, refinement cycle, active/waived/code/test reference to `deprecated`, failed/errored linked JUnit testcase) or coverage below `coverage_threshold` in `strict` mode.
- `0`: Zero exit-2 and exit-1 failures (including `advisory` coverage warnings and missing/empty-suite JUnit warnings when allowed by gate mode).

### Tracewerk ID and Token Grammar (`REQ-0007`, `REQ-0009`)
- **ID:** Exactly 16 uppercase hex characters `^[0-9A-F]{16}$` (64 bits): 5 hex chars encoding whole UTC hours since `2020-01-01T00:00:00Z` + 11 hex chars from OS entropy (`getrandom`). Bytewise ASCII order equals chronological UTC hour order; same-hour pairwise collision probability is `2^-44` (`~5.68e-14`), below `3e-8` for 1,000 IDs in one hour. Clock regression before 2020-01-01 emits exit `2`.
- **Roles:** `DEF`, `REF`, `ARCH`, `IMPL`, `VER`.
- **Colon syntax (primary):** Word-bounded `TW:(DEF|REF|ARCH|IMPL|VER):([0-9A-F]{16})`. Any word-bounded `TW:[A-Za-z]+:[^\s,;)\]"']+` that does not match is a malformed trace token (`exit 1`).
- **Underscore syntax (identifier fallback):** `TW_(DEF|REF|ARCH|IMPL|VER)_([0-9A-F]{16})` bounded by non-alphanumeric characters (or underscore before `TW_`). Only the five known role prefixes trigger parsing; if followed by an invalid ID token, flag as malformed (`exit 1`). Unrelated macros such as `TW_TIMEOUT` are ignored.

### Manifest (`tracewerk.toml`) and Policy Files (`REQ-0005`, `REQ-0010`, `REQ-0018`)
```toml
coverage_threshold = 100.0   # 0.0..=100.0, default 100.0
gate_mode = "strict"         # "strict" | "advisory", default "strict"
default_parent_coverage = "all" # "all" | "any", default "all"
policies_dir = ".tracewerk/policies" # optional, relative to workspace

[[sources]]
name = "specs-md"
kind = "markdown"            # "markdown" | "yaml" | "text" | "junit" | "intermediate"
root = "docs/specs"          # relative path resolving inside workspace
include = ["**/*.md"]
exclude = ["**/target/**", "**/.git/**"]
```
- Optional policy file `<policies_dir>/<HEX16>.toml`:
```toml
title = "Enforce TLS 1.3"    # optional
note = "Verified in Linux CI" # optional
status = "active"            # "active" | "deprecated" | "waived"
rationale = ""               # mandatory non-empty for deprecated and waived
coverage = "all"             # optional "all" | "any"
[attributes]
component = "transport"      # flat string -> string map
```
- Conflicting non-empty values for the same field between a source artifact and its policy file exit `2`.

### Source Formats (`REQ-0001`, `REQ-0002`, `REQ-0003`, `REQ-0004`)
- **Markdown (`kind = "markdown"`):** Heading line matching `^#{1,6}\s+TW:DEF:([0-9A-F]{16})\s*(.*)$` starts a requirement block until the next heading of equal or higher level (or EOF). Within the block, metadata lines (`status:`, `rationale:`, `coverage:`, `note:`, `attr.<key>:`) populate requirement fields; `TW:REF:<HEX16>` links refine parent requirements; remaining text forms `description`.
- **YAML (`kind = "yaml"`):** Top-level `requirements:` list (or root sequence) of mappings with `id` (`TW:DEF:<HEX16>` or `<HEX16>`), `title`, and optional `description`, `refines` (list of `TW:REF:<HEX16>` or `<HEX16>`), `status`, `rationale`, `coverage`, `note`, `attributes`.
- **Plain text (`kind = "text"`):** Scans matched UTF-8 files line by line for valid and malformed trace tokens (`REQ-0003`, `REQ-0009`).
- **JUnit XML (`kind = "junit"`):** Supports `<testsuite>` and nested `<testsuites>`. Identity key is `(classname, name)` (empty string if `classname` omitted). Outcome: `<error>` -> `errored`, `<failure>` -> `failed`, `<skipped>` -> `skipped`, otherwise `passed`. Extracts `VER` tokens from `testcase/@name`, `<properties>/<property/@name|@value>`, and `<system-out>`.

### Open Intermediate JSON (`schema_version = 1`) (`REQ-0006`, `REQ-0024`)
Top-level JSON object with keys in deterministic order:
- `schema_version`: `1`
- `requirements`: sorted by `(id, file, line)` array of `{id, title, description, status, rationale, coverage_rule, note, attributes, file, line}`
- `links`: sorted by `(role, target_id, source_id, file, line)` array of `{role, target_id, source_id, file, line}`
- `test_results`: sorted by `(classname, name, file, line)` array of `{classname, name, outcome, target_ids, file, line}`
- `malformed_tokens`: sorted by `(file, line, raw)` array of `{raw, file, line}`
- `warnings`: sorted array of `{code, message, file}`
All `file` paths are workspace-relative with `/` separators; zero timestamps, hostnames, or absolute paths.

### Report JSON and Markdown Matrix (`REQ-0022`, `REQ-0024`)
- **Check Report JSON:** `{schema_version: 1, status: "pass"|"fail", gate_mode, coverage_threshold, summary: {total, active, waived, deprecated, covered, uncovered, coverage_percent}, requirements: [...], violations: [...], warnings: [...]}` canonically sorted.
- **Impact JSON:** `{schema_version: 1, query_ids: [...], direction, upstream: [...], downstream: [...], arch_links: [...], impl_links: [...], ver_links: [...]}` canonically sorted.
- **Markdown Matrix:** Heading `# Tracewerk Traceability Report`, summary table (counts + coverage percentage + gate status), sorted requirement matrix table (`ID`, `Title`, `Status`, `Coverage`, `ARCH`, `IMPL`, `VER (Pass/Fail/Skip/Static)`, `Note`, `Attributes`), and sorted violations/warnings sections when non-empty.

### Synthetic Reference Benchmark Dataset (`REQ-0025`)
- Generated deterministically with fixed seed `20261210` inside a temporary workspace:
  - 10,000 requirements: 2,000 parent requirements in 100 YAML files (20 per file) and 8,000 leaf requirements in 400 Markdown files (20 per file, each ~180 bytes with 1 `TW:REF:` link).
  - 4,400 plain-text source files (each ~1.5 KB, 2 `TW:IMPL:` tokens plus realistic code lines, 10 percent also carrying `TW:ARCH:`).
  - 100 JUnit XML files (80 `<testcase>` elements per file = 8,000 passing tests carrying `TW_VER_<HEX16>` in `name` or `<properties>`). Total: 10,000 requirements and 5,000 files.
- **Reference machine class:** 4-core `x86_64` Linux machine (>= 2.5 GHz, >= 8 GB RAM, local SSD, idle host).
- **Measurement protocol:** Run `tracewerk check --json-out <tmp>/report.json --md-out <tmp>/report.md` once (discarded warmup using OS page cache only), then measure 5 end-to-end wall-clock runs; median must be `< 3.0s`.

## Architecture References
- `ADR-0001`: Rust Cargo workspace (`tracewerk-core` library + `tracewerk-cli` binary), single-binary delivery, Baseline 2 `egui`/`eframe`/`wgpu` GUI readiness, and vetted crate set.
- `ADR-0002`: 16-character uppercase hex UTC-hour+entropy IDs, five link roles (`DEF`, `REF`, `ARCH`, `IMPL`, `VER`), and colon plus known-role underscore token grammar.
- `ADR-0003`: Plain-text `tracewerk.toml`, one-file-per-requirement `.tracewerk/policies/<HEX16>.toml`, open `schema_version = 1` intermediate JSON, and Git delegation for authorship and history.

## Test Seams and Verification Plan
- **Unit (`product/crates/tracewerk-core`):** `REQ-0007`, `REQ-0008`, `REQ-0009`, `REQ-0015`, `REQ-0016`, `REQ-0017`, `REQ-0020` (ID layout and uniqueness, token parser and macro non-interference, JUnit aggregation, leaf/parent/all/any/waived/deprecated coverage truth tables, headless API).
- **Component (`tests/component/`, black-box CLI over fixture workspaces):** `REQ-0001`, `REQ-0002`, `REQ-0003`, `REQ-0004`, `REQ-0005`, `REQ-0006`, `REQ-0010`, `REQ-0012`, `REQ-0013`, `REQ-0014`, `REQ-0018`, `REQ-0019`, `REQ-0021`, `REQ-0022`, `REQ-0024`.
- **Acceptance (`holdout/main`, black-box release binary):** `REQ-0011` (2-branch Git merge + collision check), `REQ-0023` (offline binary without `git` in `PATH`), `REQ-0025` (10,000-requirement / 5,000-file `< 3.0s` reference benchmark), plus end-to-end smoke of `REQ-0001`..`REQ-0024`.
- **Architectural Fitness (`leitwerk fitness`):** Enforces `ADR-0001` zero terminal I/O inside `tracewerk-core/src/`, zero `.unwrap()` in non-test Rust sources, and 600-line file cap.

## Non-Goals
- No interactive desktop GUI or web server in Baseline 1 (planned for Baseline 2 on top of `tracewerk-core`).
- No cross-repository resolution, remote fetching, or Artifactory/Git/ALM network access in Baseline 1.
- No Git CLI invocation, Git history inspection, or branch analysis at runtime in Baseline 1.
- No built-in user authentication, authorization, or change-history audit log (delegated to Git).
- No in-place modification of user source, specification, or test files.
- No external or proprietary tool connectors (ReqIF, Word, Excel, PDF, DOORS, Polarion, Jira, Simulink, CAD), non-JUnit test formats, snapshot diffing, suspect-link tracking, auto-fix, tool-level caching, binary/SQL databases, Windows/macOS release gates, non-UTF-8 encodings, localized diagnostics, or safety tool qualification kits in Baseline 1.

## Open Questions
None.
