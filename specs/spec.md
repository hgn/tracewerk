# Specification: Tracewerk (Baselines 1 to 4)

## Problem and Goal
Engineering teams keep requirements, architecture notes, source files, and JUnit
reports across separate plain-text files. Tracewerk provides an offline,
Git-native, non-intrusive traceability engine and headless CLI for a single
local workspace. It extracts requirements, typed trace tokens, and JUnit report
outcomes into an open intermediate file, validates graph integrity, computes
transitive coverage and bidirectional impact, and renders deterministic JSON,
Markdown, and terminal outputs. Parallel file scanning uses all available CPU
cores by default and preserves output order. Baseline 3 adds to the desktop
app session-only drafts, clipboard transfer, a dashboard, task navigation,
and an adaptive layout. It still writes nothing to the workspace. Baseline 4 adds headless workspace queries over the public core facade. Baseline 4.1 adds the New ID modal and Reload confirmation.

## User Flows
1. **Generate Decentralized Tracewerk IDs and Optional Policy File (`REQ-0007`, `REQ-0008`, `REQ-0009`):**
   A contributor runs `tracewerk id --role DEF --title "Enforce TLS"` (or
   `--init-policy`) to mint compact 16-character uppercase hex Tracewerk IDs
   offline without touching existing source files.
2. **Extract Sources to Intermediate File (`REQ-0001`..`REQ-0006`, `REQ-0010`..`REQ-0012`, `REQ-0034`, `REQ-0035`, `REQ-0159`):**
   A user or CI job runs `tracewerk extract` against `tracewerk.toml` to run
   built-in source adapters over Markdown, YAML, plain-text source roots, JUnit
   reports, and policy files, emitting a canonical `schema_version = 1`
   intermediate file.
3. **Validate Integrity, Evaluate Coverage, and Emit Reports (`REQ-0005`, `REQ-0006`, `REQ-0011`, `REQ-0012`, `REQ-0014`..`REQ-0026`, `REQ-0029`, `REQ-0030`, `REQ-0034`, `REQ-0035`):**
   A developer or CI pipeline runs `tracewerk check` (from `tracewerk.toml` or
   one or more `--intermediate` files) to report input errors or violations on
   `stderr`, evaluate transitive coverage, and emit terminal, JSON, and/or
   Markdown reports.
4. **Query Bidirectional Impact (`REQ-0006`, `REQ-0015`, `REQ-0027`, `REQ-0029`, `REQ-0031`, `REQ-0034`, `REQ-0035`):**
   Before changing a requirement, an engineer runs `tracewerk impact <ID>...`
   to list transitive upstream and downstream requirements, architecture links,
   implementation links, and verification links.
5. **Parallel Git Collaboration, Offline Binary, and Performance Scaling**
   (`REQ-0013`, `REQ-0028`, `REQ-0032`, `REQ-0033`, `REQ-0036`, `REQ-0037`)
   Contributors add requirements, policy files, and trace tokens on parallel
   branches without merge conflicts, execute the standalone Linux binary
   offline, and use all available CPU cores for file scanning by default.
   On the 10,000-requirement reference workspace, the benchmark checks for
   at least 1.5 times speedup with all cores and bit-identical JSON and
   Markdown reports with one worker thread and with all cores.

6. **Explore a Workspace on the Desktop (`REQ-0038`, `REQ-0039`, `REQ-0040`, `REQ-0041`, `REQ-0042`, `REQ-0043`, `REQ-0044`, `REQ-0045`, `REQ-0046`, `REQ-0047`, `REQ-0048`, `REQ-0049`, `REQ-0050`, `REQ-0051`, `REQ-0052`, `REQ-0053`, `REQ-0054`, `REQ-0055`, `REQ-0056`, `REQ-0057`, `REQ-0058`, `REQ-0059`, `REQ-0060`, `REQ-0061`, `REQ-0062`, `REQ-0063`, `REQ-0158`, `ADR-0009`):**
   A user starts `tracewerk-gui`, chooses `tracewerk.toml` with Open, and sees
   the dashboard. Explore requirements opens the requirement tree. Search by
   title or Tracewerk ID filters the tree.
   Selecting a requirement shows the inspector (coverage, source locations,
   test outcomes) and the neighbor graph. Clicking a parent or child in the
   graph selects it; if search hides that neighbor, the search is cleared first.
   The Specify center panel shows the refinement view: the neighbor graph plus
   context cards for parents, the first parent's ancestors (up to 6), siblings
   (up to 4), children (up to 12) and grandchildren (up to 4 per child). Each
   "+N more" card shows its hidden cards on click. A context card selects its
   requirement on click (`REQ-0158`). `REQ-0058` limits only the graph data set.
   The scrollable canvas of the refinement view uses the normal canvas surface
   with one level band per requirement depth level of the shown tree
   (proposal #302 replaces the Light tint of proposal #293). Bands follow depth
   only, not the artifact kind: L0 is the top item (HLR, REQ or a source
   document entry). The band label shows `L<n>` and the artifact kinds at that level.
   Band colors are the tokens `band-l0` to `band-l4`. Light bands L0 to L4 are
   `#f6f9fc`, `#eff4fa`, `#e8eff8`, `#e1eaf5` and `#dae5f2`. Dark bands L0 to
   L4 are `#0a1b33`, `#08182e`, `#071529`, `#061224` and `#050f1f`, so card
   fills stay on top. Levels below L4 keep the L4 color. A 1 px dashed divider
   (dash 5/4, token `band-divider`: Light `#a9b6c8`, Dark `#3a5578`) separates
   L<n> from L<n+1>. The divider is decorative: the band label text carries the
   level meaning, so the divider has no 3:1 requirement. Connectors stay solid.
   In Light, refinement graph connectors use `ink-faint` (`#6e7e93`), at least
   3.25:1 on every Light band. In Dark, they use `line-strong` (`#4f709c`), at
   least 3.25:1 on every Dark band. Band labels use `ink-muted` (Light at least
   5.35:1, Dark at least 7.07:1). The ARCH and IMPL band label may use the
   partial tone and the VER band label the covered tone (Light 5.28:1 and
   4.8:1, Dark 9.45:1 and 8.94:1).
   ARCH and IMPL evidence sit in one band below the deepest requirement level
   (token `band-evidence`: Light `#fbf4e6`, Dark `#221c0f`). VER evidence sits
   in one band below that (token `band-ver`: Light `#e8f6ef`, Dark `#082320`).
   VER links leave the leaf requirement on a right rail and go around the ARCH
   and IMPL band. Band height follows content; a level without cards gets no
   band. Keep card fills, selection, text content and the other work modes.
   Text and connectors meet `REQ-0089` against the band below them
   (`REQ-0105`, `REQ-0158`).
   A search by full Tracewerk ID finds the requirement. Back returns to the
   previous selection and its exact search text. Reload analyzes
   the workspace again. After violations (exit code 1) the tree stays usable.
   After input errors (exit code 2) the diagnostics view lists the
   diagnostics and Retry analyzes again.

7. **Generate an ID and Prepare a Requirement on the Desktop (`REQ-0064`..`REQ-0072`, `REQ-0096`..`REQ-0100`, `ADR-0011`):**
   Ctrl+N opens the blocking New ID modal. Review the current selection or choose Clear context
   (`REQ-0144`, `REQ-0145`). In New Requirement, edit the title, description, category and
   parent. Inspect a matching workspace title as you type (`REQ-0146`, `REQ-0149`).
   Link Evidence uses the selected ID. Reserve Batch generates a list (`REQ-0147`, `REQ-0148`).
   If generation fails, Retry starts again without adding a draft (`REQ-0098`).
   Choose Markdown, YAML or ID only. Review Where to paste and open the suggested editor
   location (`REQ-0150`, `REQ-0151`). Copy ID or Copy Snippet leaves the modal open.
   Ctrl+Enter copies the preview and closes the modal (`REQ-0152`). Paste and save in the
   editor, Reload and select Jump to item (`REQ-0153`). A CLI user can prepare the same
   handoff as JSON (`REQ-0154`). The GUI writes no source file. Drafts support undo and redo
   and stay stable in the session (`REQ-0097`). Esc keeps the draft for restore (`REQ-0099`).
   Only the discard of an edited draft asks for confirmation (`REQ-0100`).
8. **Revise a Description and Verify It (`REQ-0073`..`REQ-0078`, `ADR-0011`):**
   A user selects a requirement and starts Revise. The draft keeps the ID,
   links, and metadata. The impact list shows upstream, downstream, and
   ARCH, IMPL, and VER items. The user copies the definition, saves it in
   their own editor, and presses Reload (Ctrl+R). The revision shows
   `applied`, `pending`, `stale`, or `missing`. A stale, missing, ambiguous, or unsupported source blocks Copy definition; the draft stays and the user refreshes and reconciles by hand. Input errors keep all drafts.
9. **Start and Resume Daily Work from the Dashboard (`REQ-0079`..`REQ-0095`, `REQ-0101`..`REQ-0112`, `ADR-0012`, `ADR-0013`):**
   After Open, the dashboard shows health counts. A category drilldown lists
   requirements and selecting one reveals its tree row. With no workspace, it
   shows Open. The user chooses a task, uses Ctrl+N, Ctrl+F, Ctrl+R,
   Alt+Left, Tab, Enter, and Esc, sees progress for slow operations, and gets
   feedback in under 400 ms on Northline. The header keeps Dashboard, Search, New ID, and Reload at hand, each view has 1 primary action, and the graph works by keyboard. Resume restores the task context.
   The layout fits all listed sizes, from Full HD (1920x1080) through WQXGA (2560x1600) to
   3840x2160 (also checked on a real 4K display at 100%), centered within 1 px, with no clipping, and a resize keeps focus, selection, and drafts.

10. **Choose what to inspect on the dashboard**
    (`REQ-0113`, `REQ-0114`, `REQ-0115`, `REQ-0116`, `REQ-0117`, `REQ-0123`, `REQ-0124`)
    Open Settings and choose a dashboard focus. Read the first card and its count.
    Open its list or choose another card. Follow the kind label from summary to evidence.
11. **Work through a long list**
    (`REQ-0118`, `REQ-0119`, `REQ-0120`, `REQ-0121`, `REQ-0122`)
    Scroll or search the tree. Open Covered or Violations and move through one page at a time.
    For a reference violation, use Next item to fix, open the listed file in your editor, save
    the fix and press Reload. Continue from that position while references remain.

12. **Work from the redesigned desktop shell** (`REQ-0125`, `REQ-0126`, `REQ-0127`,
    `REQ-0128`, `REQ-0129`). Open the dashboard and select a mode or a priority item.
    The app logo beside File returns to the dashboard (`REQ-0155`). The window and desktop
    launcher use the application icons (`REQ-0156`).
13. **Find a requirement by subject** (`REQ-0130`, `REQ-0131`, `REQ-0132`,
    `REQ-0142`, `REQ-0143`). Browse the Northline category tree or the ungrouped
    Market Bell hierarchy. Filter the rows and open the selected requirement.
14. **Follow an obligation to its evidence** (`REQ-0133`, `REQ-0134`, `REQ-0138`).
    Expand the parent path and inspect the design, code, test, owner and revision.
15. **Fix a finding** (`REQ-0135`, `REQ-0136`, `REQ-0137`). Read the cause, open
    the editable line, save externally, rerun the test and Reload.
16. **Review a release** (`REQ-0139`, `REQ-0140`, `REQ-0141`). Open a matrix
    cell, inspect its evidence and continue to Trace or Repair. Query the same data offline.
17. **See where evidence comes from** (`REQ-0159`, `REQ-0160`, `REQ-0108`, `REQ-0134`,
    `REQ-0158`). An external tool writes an intermediate file with an `origin` per record.
    Open it in Specify or Trace. Each evidence card shows the origin icon. Hover or read the
    accessible name to get the origin system name.
18. **Install a published version** (`REQ-0161`, `REQ-0162`, `REQ-0163`, `REQ-0164`,
    `REQ-0165`). On a supported host, download the release archive and its SHA256 file from
    the GitHub release. Verify the archive with `sha256sum -c`, unpack it and read the
    licences. Install the system packages that the README lists for the desktop app. Run both
    executables without a project checkout or a Rust toolchain.

## Interfaces and Data Contracts

### CLI Surface (`REQ-0008`, `REQ-0009`, `REQ-0027`, `REQ-0029`)
- `tracewerk id [--count N] [--role DEF|REF|ARCH|IMPL|VER] [--title TEXT] [--note TEXT] [--init-policy] [--manifest PATH]`
  - Default `--count 1` (`N >= 1`; `N == 0` exits `2` with `E_CLI`).
  - Prints `N` lines to `stdout`: bare `<HEX16>` (or `TW:<ROLE>:<HEX16>` when `--role` is given), followed by ` # <title>` (if `--title` set), ` # <note>` (if only `--note` set), or ` # <title> | <note>` (if both set).
  - `--init-policy` creates one new policy file at `<policies_dir>/<HEX16>.toml` (default `.tracewerk/policies/<HEX16>.toml`, or `policies_dir` from `--manifest` if given) for each generated Tracewerk ID (`N >= 1`), populated with `title` and `note` when provided; exits `2` without overwriting if any target file already exists.
- `tracewerk extract [--manifest PATH] [--out PATH]`
  - Reads `tracewerk.toml` (default `./tracewerk.toml`), writes canonical `schema_version = 1` intermediate file JSON to `stdout` or `--out`.
- `tracewerk check [--manifest PATH] [--intermediate FILE]... [--format terminal|json|markdown] [--out PATH] [--json-out PATH] [--md-out PATH]`
  - Default `--format terminal`. When one or more `--intermediate` files are given, built-in source adapters and policy files do not run; `--manifest` is optional (if omitted, default `coverage_threshold = 100.0` and `gate_mode = "strict"` apply; if `--manifest` is explicitly passed, only global gate settings are read).
  - Diagnostics and warnings always go to `stderr`. Single-format output goes to `stdout` or `--out`. Emitting both JSON and Markdown in one call requires both `--json-out` and `--md-out`; combining `--out` with `--json-out` or `--md-out` exits `2` (`E_CLI`).
- `tracewerk impact <ID>... [--manifest PATH] [--intermediate FILE]... [--direction upstream|downstream|both] [--format terminal|json|markdown] [--out PATH]`
  - Default `--direction both`, `--format terminal`. Accepts bare 16-character uppercase hex Tracewerk IDs only (tokens such as `TW:DEF:<HEX16>` are rejected with `E_UNKNOWN_ID` and exit `2`). Deduplicates repeated IDs; unknown or malformed IDs exit `2`. Same `--intermediate` and optional `--manifest` rules as `check`.
- `tracewerk --version` prints `tracewerk <version>` to `stdout` and exits `0` (`REQ-0161`).

### New ID command (REQ-0154)

`tracewerk new-id [--manifest PATH] --format json` reads one JSON draft request from stdin.
Use `mode` (requirement, evidence or batch) and `format` (markdown, yaml or id).
Supply the applicable title, description, category, parent ID, evidence target ID and role,
or batch count. Pass previously generated draft IDs for preview edits and reserved session
IDs to exclude from generation. Omit the manifest for a standalone draft without a workspace.
On success, stdout contains one object with `ids`, `matches`, `snippet` and `paste_target`.
Each match gives its kind (exact or similar), title, ID and source location. The target gives
a workspace-relative path and one-based line, or null when no configured source fits.
Invalid requests use exit 2 and a diagnostic on stderr. The public core facade supplies all
four results. The GUI reads the same types directly.

### Baseline 4 workspace queries

ADR-0014 extends the public core facade. Each CLI query takes `--manifest PATH` and
`--format json`. It writes one object to stdout. Exit 0 means the query completed,
including when it returns findings. Usage and unreadable input use exit 2 and the existing
stderr diagnostics. The check command retains its gate exit codes. Lists use stable ID
order, locations use path then line, and repair items use the check diagnostic order.

| CLI after `tracewerk query` | Result fields |
| --- | --- |
| `categories` | `branches` with path, optional description, member count, counts by verification state, children and member IDs. An ungrouped workspace returns an empty branch list. |
| `trace ID [--depth 1\|2\|all] [--direction upstream\|downstream\|both]` | Focus ID, depth, nodes with kind, title, description, owner, last change and locations, and edges with source, target, role and token location. Include counts of neighbors outside the requested depth. Defaults are 1 and both. A REF toward a parent is upstream. Follow refinements toward children and evidence from its requirement downstream. |
| `repairs` | Items with code, raw message, requirement or target ID, group, testcase identity where applicable, cause, impact, ordered steps and locations. Keep failed, skipped, missing evidence and structural findings distinct. |
| `matrix` | Scoped row count, category and per-column totals, rows with ID, title, group, coverage state, readiness and four named cells. Each cell has state, locations and any testcase identity, outcome and message. |

For categories and matrix, `--group PATH` scopes rows to the exact path and
`--descendants` adds its subtree. Return the scoped rows and total even without grouping.
Use `--search TEXT`, `--health STATE` and `--kind KIND` for the category table.
For repairs, `--search TEXT` matches ID, title, group or file and `--group-by cause-category|source`
sets the grouping. Matrix accepts `--site NAME` (the site path segment), `--gaps-only`,
`--order id|gaps-first` and `--columns` with a comma-separated selection of
`arch,impl,ver_link,junit_run`. Matrix also accepts `--format csv` for Export Audit.
Include an ID and title on every CSV row. Double embedded quotes and quote fields that
contain a comma, quote or line break. Paged lists take one-based `--page` and `--page-size`.
Apply scope and filters before paging. Without page options return all scoped rows. Compute roll-ups over the scoped rows before paging.

Store the category in Markdown as `attr.group: scheduling:dispatch:river-terminal`
or YAML as `attributes.group`. The optional manifest table `[groups]` maps quoted
full paths to descriptions. Prefixes and undeclared paths work without a table entry.
Use the final segment as the branch label. A missing group appears as Uncategorized only
when at least one source defines a group. Keep subject grouping independent of REF.
Markdown `attr.owner` and `attr.last_change` and the corresponding YAML attributes
carry optional owner and revision labels. For linked artifacts the manifest may supply
the same fields under `[artifacts."relative/path"]` with optional title, description,
kind and review mark. Attach these fields only to evidence from that path.

Each location carries a workspace-relative file, one-based line, role and either
`editable` or `generated`. Tie a JUnit result to test code through its exact named
testcase and matching VER token in the configured test source. A JUnit report records
the testcase location in the report. Leave unknown source locations absent. Keep the
static link location separate even when the link names the same requirement. Repair
guidance explains how to inspect the failed assertion, change its source, rerun the test
and Reload. For a skip it gives the recorded reason and the action needed to run it.
For absent evidence it points to the known definition until a matching token exists.

Each matrix evidence column counts rows with at least one matching direct role. JUnit
counts direct passing results using the existing aggregation rule. Keep skipped, failed
and no testcase distinct. Readiness reports blocked for failure, deferred for skip,
the missing evidence roles for a gap, ready for complete direct evidence. Display
transitive coverage from check separately. A gap means any missing direct evidence
column or a skipped or absent run. A matrix cell refers to the same core locations as
trace and repairs. Audit citations contain the ID, column, workspace path and line.

Settings stores the editor command in user configuration outside the workspace.
Index workspace overrides there by manifest path. Substitute the absolute source path
for `{file}` and the one-based line for `{line}` in argument templates such as
`code --goto {file}:{line}`. With a bare editor command from `$EDITOR`, pass the file
as an argument and use its supported line argument when available. Copy always gives
`path:line`. Editor handoff is an explicit user action.

### Core Library Worker Count (`REQ-0037`)

The caller supplies the number of worker threads to `tracewerk-core`. An
absent input or zero selects all CPU cores available to the process. The CLI
always passes the setting for all available CPU cores. The core library
selects the worker count independently of environment variables and global
state. The worker count does not change the output bytes.

### Desktop App (`tracewerk-gui`, `ADR-0008`, `ADR-0009`, `ADR-0010`, `REQ-0038`, `REQ-0039`, `REQ-0040`, `REQ-0041`, `REQ-0042`, `REQ-0043`, `REQ-0044`, `REQ-0045`, `REQ-0046`, `REQ-0047`, `REQ-0048`, `REQ-0049`, `REQ-0050`, `REQ-0051`, `REQ-0052`, `REQ-0053`, `REQ-0054`, `REQ-0055`, `REQ-0056`, `REQ-0057`, `REQ-0058`, `REQ-0059`, `REQ-0060`, `REQ-0061`, `REQ-0062`, `REQ-0063`)
- **Scope (pilot):** Linux x86_64 only. One standalone executable,
  a thin client of `tracewerk-core` that never writes to the workspace. It holds session-only drafts (Baseline 3). latest compatible `gpui-kit` with
  its matching `gpui-pre`, pinned exactly (`ADR-0010`). Embedded Inter and JetBrains Mono fonts (`ADR-0009`):
  Inter for general UI text, JetBrains Mono for IDs, paths, and hashes. An OS
  fallback font is used only for glyphs missing from both embedded fonts. English UI.
- **Design pack:** `specs/design/` applies to in-scope features only.
  `tokens.json` is authoritative for colors, spacing, and type sizes. The UI
  shows real 16-character hex IDs and only the core states (`verification_state`
  values and the `covered` flag).
- **View model:** `tracewerk-gui` builds one headless view model from
  `tracewerk-core` results. It holds summary, violations, warnings,
  requirements (same fields as the check JSON report), diagnostics, the
  selection, and the selection history. Rendering reads only the view model.
- **Views:** requirement tree with search (title: case-insensitive substring;
  ID: case-insensitive prefix), inspector, neighbor graph (selected
  requirement plus direct parents, children, `ARCH`, `IMPL`, and `VER` link
  nodes), diagnostics view.
- **Actions:** Open (file chooser for `tracewerk.toml`), Reload, Retry, Back,
  select in tree, select in graph. Baseline 3 adds draft editing (see the draft contracts below). Selecting a graph neighbor hidden by the
  search clears the search first. Each history entry stores the selection and
  its search text, and Back restores both. Draft editing changes only the in-memory draft. No action writes or edits a workspace file.
- **States:** `loaded` (exit code 0 or 1; tree and violations shown),
  `input_error` (exit code 2; diagnostics in canonical order, no tree).
  Open, Reload, and Retry move to `loaded` or `input_error`.
- **Parity:** the view model equals the `tracewerk check` JSON report for the
  same workspace. The desktop app never writes to the workspace.

### Exit Codes, Precedence, and `stderr` Diagnostics (`REQ-0014`..`REQ-0019`, `REQ-0026`, `REQ-0029`)
- **`2` (Usage, Configuration, or Input Error; always outranks `1`):**
  Triggered by invalid CLI flags (`E_CLI`), clock outside the 20-bit UTC hour range (`2020-01-01T00:00:00Z` through year 2139, `E_CLOCK`), missing or invalid manifest when `--intermediate` is not used (`E_MANIFEST`), missing non-`junit` source root or unreadable matched source file or existing `--init-policy` target (`E_IO`), invalid UTF-8 (`E_UTF8`), lone-CR `\r` line endings (`E_LONE_CR`), malformed YAML, Markdown metadata, policy TOML, or intermediate JSON (including unsupported `schema_version != 1` or missing required keys) or 0-byte/unparsable JUnit XML (`E_PARSE`), workspace escape (`E_WORKSPACE_ESCAPE`), symlink loop (`E_SYMLINK_LOOP`), policy/source field conflict (`E_POLICY_CONFLICT`), `deprecated` or `waived` missing non-empty `rationale` (`E_MISSING_RATIONALE`), or unknown/malformed impact ID (`E_UNKNOWN_ID`). When any exit-2 error occurs, emit all input errors in canonical order to `stderr`, skip graph checks, and exit `2`.
- **`1` (Violation or Strict Coverage Failure):**
  Triggered by any violation (`E_DUPLICATE_DEF`, `E_UNRESOLVED_REF`, `E_MALFORMED_TOKEN`, `E_REFINEMENT_CYCLE`, `E_DEPRECATED_REF`, `E_TEST_FAILED`) or by `coverage_percent_exact < coverage_threshold` in `strict` gate mode. Every non-`DEF` link across all roles (`REF`, `ARCH`, `IMPL`, `VER`, including YAML `refines`, JUnit `VER` tokens, and orphan policy files whose ID has no matching `DEF` requirement) is validated for target existence (`E_UNRESOLVED_REF`) and `deprecated` target (`E_DEPRECATED_REF`, allowed only when `source_id` is itself `deprecated`).
- **`0` (Pass):**
  Zero exit-2 and exit-1 failures (including `W_COVERAGE_ADVISORY`, `W_JUNIT_EMPTY`, and `W_EMPTY_REQUIREMENTS` warnings when permitted by gate mode).
- **Canonical `stderr` diagnostic line format:**
  - `<LEVEL>: <CODE>: <FILE>:<LINE>: <MESSAGE>` (omit `:<LINE>` when file-level; omit `<FILE>: ` when global).
  - `<LEVEL>` is `ERROR` or `WARNING`. `<MESSAGE>` is non-empty English text that includes the offending Tracewerk ID (and `("<title>")` when defined) for all ID-bearing errors and violations.
  - Canonical sort key for all violations and `stderr` lines: `(level_rank, code, file, line, target_id, message)` where `ERROR` sorts before `WARNING` and absent values sort as `""` / `0`.

### Tracewerk ID and Trace Token Grammar (`REQ-0007`, `REQ-0010`)
- **Tracewerk ID:** Exactly 16 uppercase hex characters `^[0-9A-F]{16}$` (64 bits): 5 hex chars encoding whole UTC hours since `2020-01-01T00:00:00Z` plus 11 hex chars from OS entropy (`getrandom`). Bytewise ASCII order matches chronological UTC hour order; analytic same-hour pairwise collision probability is `2^-44` (`~5.68e-14`), below `3e-8` for 1,000 IDs in one hour.
- **Link roles:** `DEF`, `REF`, `ARCH`, `IMPL`, `VER`.
- **Colon syntax (primary, matches `ADR-0002`):** Word-bounded `TW:(DEF|REF|ARCH|IMPL|VER):([0-9A-F]{16})`. Any word-bounded `TW:[A-Za-z]+:\S+` that does not match is recorded as a malformed token (`E_MALFORMED_TOKEN`, `exit 1`).
- **Underscore syntax (identifier fallback):** `TW_(DEF|REF|ARCH|IMPL|VER)_([0-9A-F]{16})` bounded by non-alphanumeric characters (allowing `_` immediately before `TW_`). Only the five known role prefixes trigger parsing; if followed by an invalid or truncated ID token, record `E_MALFORMED_TOKEN` (`exit 1`). Unrelated macros such as `TW_TIMEOUT` are ignored.

### Manifest (`tracewerk.toml`) and Policy Files (`REQ-0005`, `REQ-0011`, `REQ-0012`, `REQ-0026`)
```toml
coverage_threshold = 100.0           # 0.0..=100.0, default 100.0
gate_mode = "strict"                 # "strict" | "advisory", default "strict"
policies_dir = ".tracewerk/policies" # optional, relative inside workspace

[[sources]]
name = "specs-md"
kind = "markdown"                    # "markdown" | "yaml" | "text" | "junit"
root = "docs/specs"                  # relative path resolving inside workspace
include = ["**/*.md"]
exclude = ["**/target/**", "**/.git/**"]
```
- Optional policy file `<policies_dir>/<HEX16>.toml`:
```toml
title = "Enforce TLS 1.3"
note = "Verified in Linux CI"
status = "active"                    # "active" | "deprecated" | "waived"
rationale = ""                       # mandatory non-empty for deprecated and waived
coverage = "all"                     # "all" | "any" (default "all")
[attributes]
component = "transport"              # flat string -> string map
```
- Conflicting non-empty values for the same field between a source file and its policy file exit `2` (`E_POLICY_CONFLICT`). Invalid policy TOML syntax exits `2` (`E_PARSE`); an orphan policy file whose Tracewerk ID has no matching requirement definition records `E_UNRESOLVED_REF` (`exit 1`). The `coverage` key in Markdown metadata, YAML entries, and policy files maps directly to `coverage_rule` in intermediate files and check reports.

### Source Formats and Exit-2 vs Exit-1 Boundary (`REQ-0001`..`REQ-0004`, `REQ-0014`..`REQ-0016`, `REQ-0035`)
All multi-line `description` and `note` strings normalize `\r\n` to `\n` during extraction; lone `\r` exits `2` (`E_LONE_CR`). Across every source kind, architecture links (`ARCH`), implementation links (`IMPL`), and static verification links (`VER`) record `source_id = null`. A standalone `REF` link with `source_id = null` (in a `text` file or outside a requirement block in Markdown) validates target existence (`E_UNRESOLVED_REF`, `E_DEPRECATED_REF`) and does not create a parent-child refinement edge.
- **Markdown (`kind = "markdown"`):** Heading `^#{1,6}\s+TW:DEF:([0-9A-F]{16})(?:\s+(.*))?$` starts a requirement block until the next heading of equal or higher level (or EOF). Whitespace or the end of the line must follow the 16-character ID; a heading such as `# TW:DEF:0123456789ABCDEF0 Title` is a malformed token (`E_MALFORMED_TOKEN`, `exit 1`) and defines no requirement. Metadata lines (`status:`, `rationale:`, `coverage:`, `note:`, `attr.<key>:`) populate fields; invalid `status`/`coverage` enum or duplicate metadata key in one block exits `2` (`E_PARSE`). Every line in the file is scanned for `REF` (`source_id = current requirement ID` inside a block, else `null`), `ARCH`, `IMPL`, `VER` trace tokens (`source_id = null`), and malformed tokens (`E_MALFORMED_TOKEN`, `exit 1`). Remaining body text forms `description`.
- **YAML (`kind = "yaml"`):** Top-level `requirements:` list (or root sequence) of mappings with required `id` (`TW:DEF:<HEX16>` or bare `<HEX16>`) and `title`, plus optional `description`, `refines` (list of `TW:REF:<HEX16>` or bare `<HEX16>`), `status`, `rationale`, `coverage`, `note`, and `attributes`. Invalid YAML syntax, wrong types, missing `id`/`title`, invalid `status`/`coverage`, or a bare non-`TW:` `id` not matching `^[0-9A-F]{16}$` exits `2` (`E_PARSE`). Any malformed `TW:...` token inside YAML string fields (`id`, `refines`, `description`, `note`) records `E_MALFORMED_TOKEN` (`exit 1`); valid `ARCH`, `IMPL`, and `VER` trace tokens in YAML text fields are also extracted with `source_id = null`.
- **Plain text (`kind = "text"`):** Scans matched UTF-8 source files line by line for all five link roles and malformed tokens. `TW:DEF:<HEX16>` defines a requirement with empty `title` and `description` (enrichable via policy file). All `ARCH`, `IMPL`, `VER`, and standalone `REF` links record `source_id = null`.
- **JUnit report (`kind = "junit"`):** Missing `root`, zero matched files, or valid XML with zero `<testcase>` elements emits `W_JUNIT_EMPTY` and zero passing verifications (not exit `2`). Zero-byte or unparsable XML exits `2` (`E_PARSE`). Supports `<testsuite>` and nested `<testsuites>`. Identity key is `(classname, name)` (empty string if `classname` omitted). Outcome: `<error>` -> `errored`, `<failure>` -> `failed`, `<skipped>` -> `skipped`, else `passed`. Extracts `VER` trace tokens (and malformed tokens) from `testcase/@name`, `<properties>/<property/@name|@value>`, and `<system-out>`.

### Coverage Formula, JUnit Aggregation, and `verification_state` Precedence (`REQ-0020`..`REQ-0026`)
- **JUnit testcase aggregation:** All testcase entries sharing the same identity `(classname, name)` across all JUnit reports are aggregated into one verdict: `failed` if any occurrence is `failed` or `errored`, else `skipped` if any occurrence is `skipped`, else `passed` (every occurrence passed). `verification_state` and leaf coverage evaluate strictly on these aggregated per-testcase verdicts.
- `denominator = count(active) + count(waived)` (all non-deprecated requirements, parents and leaves combined). `deprecated` requirements are excluded from `denominator`.
- `waived` requirements (with non-empty `rationale`) evaluate as `covered = true` (including when counted as refining children of a parent requirement), while any failed/errored linked testcase still emits `E_TEST_FAILED` (`exit 1`).
- Active parent requirement with `>= 1` non-deprecated refining child: covered iff every non-deprecated child is covered (`coverage = "all"`, default) or at least one non-deprecated child is covered (`coverage = "any"`). A parent requirement with zero non-deprecated refining children evaluates as a leaf requirement.
- Exact `verification_state` precedence (highest to lowest):
  1. `deprecated` (status is `deprecated`)
  2. `failed` (any linked JUnit testcase is `failed` or `errored`, even if status is `waived`)
  3. `waived` (status is `waived` and zero failed/errored linked testcases)
  4. `transitive` (active parent requirement with `>= 1` non-deprecated refining child)
  5. `verified` (active leaf requirement with `>= 1` passing JUnit testcase and zero failed/errored linked testcases)
  6. `skipped` (active leaf requirement with `0` passing and `>= 1` skipped JUnit testcases)
  7. `static_only` (active leaf requirement with `0` JUnit testcases and `>= 1` static verification link)
  8. `unverified` (active leaf requirement with zero verification links and zero JUnit testcases)
- `coverage_percent_exact = if denominator == 0 { 100.0 } else { (covered as f64 / denominator as f64) * 100.0 }`. Gate comparison uses `coverage_percent_exact >= coverage_threshold`; JSON serializes `(coverage_percent_exact * 100.0).round() / 100.0`; Markdown formats `:.2f`. If `denominator == 0`, emit `W_EMPTY_REQUIREMENTS`.
- In `advisory` gate mode when integrity passes and `coverage_percent_exact < coverage_threshold`, emit `W_COVERAGE_ADVISORY`, set report `status = "pass"`, and exit `0`.

### Open Intermediate File JSON (`schema_version = 1`) (`REQ-0006`, `REQ-0034`)
Required keys (matching `ADR-0004`): `schema_version` (`1`), `requirements`, `links`, `test_results`. Optional diagnostic keys defaulting to `[]` if omitted by external tools: `malformed_tokens`, `warnings`. When multiple `--intermediate` files are passed, each file is validated independently (`schema_version != 1` or missing required keys exit `2` with `E_PARSE`), arrays are concatenated and canonically re-sorted, and duplicate `DEF` IDs across files are reported as `E_DUPLICATE_DEF` (`exit 1`).
- `requirements[]` sorted by `(id, file, line)`: `{id, title, description, status, rationale, coverage_rule, note, attributes, file, line, origin?}` (`attributes` keys sorted ascending).
- `links[]` sorted by `(role, target_id, source_id, file, line)`: `{role, target_id, source_id, file, line, origin?}` (`source_id` is `string | null`).
- `test_results[]` sorted by `(classname, name, file, line)`: `{classname, name, outcome, target_ids, file, line, origin?}` (`target_ids` sorted ascending, deduplicated).
- `origin?` (`REQ-0159`, `ADR-0016`): optional origin system id matching `^[a-z][a-z0-9-]*$`. An absent key means `workspace`. An id without a row in the origin icon table is valid; a value that does not match the pattern exits `2` (`E_PARSE`). Built-in source adapters omit the key. Sort keys do not change and `schema_version` stays `1`.
- `malformed_tokens[]` sorted by `(file, line, raw)`: `{raw, file, line}`.
- `warnings[]` sorted by `(code, file, message)`: `{code, file, message}`.
All `file` paths are workspace-relative with `/` separators; zero timestamps, hostnames, or absolute paths.

### Report Schemas and Layouts (`REQ-0030`, `REQ-0031`, `REQ-0034`)
- **Check Report JSON:**
  `{schema_version: 1, status: "pass"|"fail", gate_mode, coverage_threshold, summary: {total, active, waived, deprecated, covered, uncovered, coverage_percent}, requirements: [...], violations: [...], warnings: [...]}`
  - `requirements[]` sorted by `id`: `{id, title, status, coverage_rule, covered, verification_state, note, attributes, file, line, origin, parent_ids, child_ids, arch_links, impl_links, ver_static_links, ver_tests}` where each link item is `{file, line, origin}` and each `ver_tests` item is `{classname, name, outcome, origin}`. `origin` is always present and holds the resolved origin system id (`workspace` when the intermediate record has no `origin`). A `ver_tests` item takes the origin of the first aggregated testcase record in `test_results[]` sort order. Markdown and terminal output do not change (`REQ-0159`).
  - `violations[]` sorted by `(code, file, line, target_id, message)`: `{code, file, line, target_id, target_title, message}`.
  - `warnings[]` sorted by `(code, file, message)`: `{code, file, message}`.
- **Check Markdown (`--format markdown` / `--md-out`):**
  Heading `# Tracewerk Traceability Report`, summary table (`Total`, `Active`, `Waived`, `Deprecated`, `Covered`, `Uncovered`, `Coverage`, `Threshold`, `Gate Mode`, `Status`), sorted requirement matrix table (`ID`, `Title`, `Status`, `Coverage`, `ARCH`, `IMPL`, `VER (Pass/Fail/Skip/Static)`, `Note`, `Attributes`), plus `## Violations` and `## Warnings` sections when non-empty.
- **Check Terminal (`--format terminal`):**
  Stdout summary lines: `status: <pass|fail>`, `requirements: <total> (active=<a>, waived=<w>, deprecated=<d>)`, `coverage: <covered>/<denominator> (<pct>%, threshold=<thr>%, mode=<mode>)`, `violations: <n>`, `warnings: <m>`. Detailed errors and warnings print to `stderr`.
- **Impact Traversal and JSON (`tracewerk impact --format json`):**
  Upstream traversal follows `REF` edges from refining child to parent transitively (`child -> parent`); downstream traversal follows inverse `REF` edges transitively (`parent -> child`). Query IDs appear in `query_ids` and are excluded from `upstream` and `downstream`. Let `impacted_ids` be `query_ids` union `upstream` (for `upstream`/`both`) union `downstream` (for `downstream`/`both`); `arch_links`, `impl_links`, and `ver_links` include every `ARCH`, `IMPL`, static `VER`, and aggregated JUnit `VER` link targeting any ID in `impacted_ids`.
  `{schema_version: 1, query_ids: [...], direction, upstream: [...], downstream: [...], arch_links: [...], impl_links: [...], ver_links: [...]}`
  - `query_ids`: deduplicated sorted `HEX16` strings.
  - `upstream[]`, `downstream[]` sorted by `id`: `{id, title, status, file, line}`.
  - `arch_links[]`, `impl_links[]` sorted by `(target_id, file, line)`: `{target_id, file, line}`.
  - `ver_links[]` sorted by `(target_id, kind, name, file, line)`: `{target_id, kind: "static"|"junit", classname, name, outcome, file, line}` where `classname`, `name`, and `outcome` are `null` when `kind == "static"`.
- **Impact Markdown (`tracewerk impact --format markdown`):**
  Heading `# Tracewerk Impact Report`, metadata list (`Query IDs`, `Direction`), and sorted tables for `## Upstream Requirements`, `## Downstream Requirements`, `## Architecture Links`, `## Implementation Links`, and `## Verification Links`.
- **Impact Terminal (`tracewerk impact --format terminal`):**
  Stdout lines listing `query: <ids> (direction=<dir>)` followed by compact sorted bullet lines per non-empty section (`upstream`, `downstream`, `arch`, `impl`, `ver`).

### Synthetic Reference Benchmark Dataset (`REQ-0036`)
- Deterministic fixed-seed (`20261210`) synthetic workspace matching `HLR-0007`:
  - **500 requirement files (10,000 requirements):** 100 YAML files (20 parent requirements each = 2,000 parents) and 400 Markdown files (20 leaf requirements each = 8,000 leaves, ~180 bytes each with 1 `TW:REF:` link).
  - **5,000 source and test files:** 4,900 plain-text source files (~1.5 KB each, 2 `TW:IMPL:` tokens per file, 10 percent also carrying `TW:ARCH:`) plus 100 JUnit reports (80 passing `<testcase>` elements per file = 8,000 passing tests carrying `TW_VER_<HEX16>` in `name` or `<properties>`).
- Use the same `x86_64` Linux machine with at least 4 available CPU cores for both worker counts.
- Run `tracewerk check --json-out <tmp>/report.json --md-out <tmp>/report.md`
  with all available CPU cores and with one worker thread. For the one-worker
  runs, the harness limits the CLI process to one CPU core through CPU affinity.
  For each count, discard 1 warmup run and measure 5 end-to-end wall-clock
  runs. The OS page cache can stay warm between runs.
- Each run must exit `0` and produce bit-identical JSON and Markdown reports
  across both counts. Divide the one-worker median wall-clock time by the
  all-core median wall-clock time. The ratio must be at least 1.5. The harness
  reports absolute wall-clock times for both counts as measurements only.

### Desktop Drafts, Dashboard, and Layout Contracts (`REQ-0064`..`REQ-0116`)
These baseline 3 flows run offline on Linux x86_64 and write nothing to the workspace. In baseline 3 the CLI syntax and the architecture of `ADR-0001` to `ADR-0010` stay unchanged. `tracewerk-gui` calls only the public `tracewerk-core` facade for all analysis (`REQ-0043`, `REQ-0112`).
- **Draft model (`ADR-0011`):** `{id, role = DEF, title, description, format: markdown|yaml, base: null | {sha256, title, description, links, metadata}, state: new|pending|applied|stale|missing, undo[], redo[]}`. `base` is set for a revision. The hash covers the normalized definition (title, a line feed, and the LF-normalized description) and the links and metadata (refines and REF links, status, rationale, coverage, note, attributes). A NEW ID is checked against workspace IDs and open draft IDs and regenerated on collision. The ID of a revision is never replaced (`REQ-0070`). A draft stays stable until discard (`REQ-0097`).
- **Core entry points (`tracewerk-core`):** `generate_id(role)`, `render_definition(fields, format)`, `render_link(role, id)`, and `impact(ids, direction)`. They return the same data as `tracewerk id`, the extractor input, the token `TW:<ROLE>:<HEX16>` for REF, ARCH, IMPL, or VER, and `tracewerk impact --format json`. A generation failure returns an error and creates no draft (`REQ-0098`). Revise reads title, description, and rationale from the extract intermediate file and the other fields from the check JSON report or the intermediate file (`REQ-0073`). Preserved links are compared as semantic links (role, source ID, target ID), not by line (`REQ-0074`). Rendered Markdown starts with `# TW:DEF:<HEX16> <title>`, then metadata lines, then the description. Rendered YAML is one `requirements:` entry. A revision keeps `refines`, `status`, `rationale`, `coverage`, `note`, and attributes.
- **Clipboard port:** `write(text) -> Result`. Copy ID writes 16 characters. Copy definition writes the rendered bytes. Copy link writes one token for an existing ID with role REF, ARCH, IMPL, or VER (`REQ-0096`). On error the model keeps the draft, shows the error, and offers Retry with the same text.
- **Blocked copy (`REQ-0069`):** empty trimmed title, line break in title, or malformed TW token in title or description. Copy ID stays available.
- **Revision states after Reload (`REQ-0076`..`REQ-0078`):** the order of checks is `missing` (ID gone), `pending` (workspace definition, links, and metadata equal the base; a draft equal to its base is always `pending`), `applied` (they equal the draft), then `stale`. A changed note or REF link also gives `stale`. Copy definition is blocked when the revision is stale, missing, ambiguous, or unsupported; the draft stays. For a missing source, expose only plain title and description text for recovery until restoration and reconciliation. Refresh shows the workspace version and the explicit Reconcile action sets it as the new base. Keep draft changes no base. Exit code 2 keeps all drafts. The app never replaces text alone.
- **Draft dialogs (`REQ-0099`, `REQ-0100`):** Cancel keeps the active draft. Only the discard of a draft with an edit or undo history asks for confirmation.
- **Dashboard categories (`REQ-0079`, `REQ-0080`):** covered, uncovered, failed, unverified, skipped, static_only, waived, deprecated. Counts and member IDs equal the CLI check JSON (`summary` and `verification_state`).
- **Tasks and context (`ADR-0012`):** Explore requirements, Prepare a requirement, Revise a requirement, Review failed requirements. The context holds task, selection, search text, selection history, open draft with undo history, and tree scroll position. It ends with the session.
- **Keys (`REQ-0072`, `REQ-0085`, `REQ-0086`, `REQ-0113`):** Ctrl+O Open Workspace, Ctrl+Q Quit, Ctrl+N New ID, Ctrl+F search, Ctrl+R Reload, Alt+Left Back, Ctrl+Z undo, Ctrl+Shift+Z redo. Tab and Shift+Tab cycle menu bar, dashboard, search, tree, graph, inspector, draft form (and open Settings/dialog controls); only visible and enabled controls take part. Enter activates. Esc closes an open menu, Settings/Help dialog, or message, then clears search, then focuses the tree, and never discards a draft.
- **Timing (`REQ-0087`, `REQ-0088`):** progress after 100 ms. The first presented feedback frame comes strictly less than 400 ms after dispatch, for select, search, drilldown, Back, New ID, edit, undo, copy, task start, Resume, Open, Reload, Retry, and impact, slow commands included. The release executable on Northline is the acceptance check. Telemetry records dispatch and presented frame with a monotonic clock. The impact request gives feedback, not completion, within 400 ms (`REQ-0075`).
- **Interaction (`REQ-0101`..`REQ-0104`, `REQ-0107`, `REQ-0113`, `REQ-0114`, `REQ-0116`):** every control and graph node has an accessible name and state. Arrow keys and Enter reach graph nodes. Each view (including Settings, Shortcuts, and About) has at most 1 primary action. The header shows Dashboard, Search, New ID, and Reload; rare controls are within 2 activations. Reduced motion removes animation. A standard top menu bar (`Tracewerk`, `File`, `Edit`, `Help`) built on `gpui-kit` `AppMenuBar` exposes standard desktop commands mapped to the headless model; `File -> Close Workspace` asks for confirmation before discarding an edited draft (`REQ-0113`). A session-only `Settings` view built on `gpui-kit` `Setting` opens from `Tracewerk -> Settings` for Light/Dark theme and reduced motion (OS reduced motion acts as a floor) without writing to the workspace (`REQ-0114`). `tracewerk-gui` uses native `gpui-kit` widgets (`AppMenuBar`, `Toolbar`, `StatusBar`, `Tree`, `Tabs`, `GridLayout`, `DataTable`, `List`/`VirtualList`, `Setting`, `SankeyChart`) with 0 additional GUI toolkit crates (`REQ-0116`).
- **Dashboard Sankey flow (`REQ-0115`):** when a workspace is open, the dashboard shows a `gpui-kit` `SankeyChart` traceability flow counting every requirement exactly once across three columns: lexicographically smallest root ancestor ID -> mutually exclusive binding (`deprecated`, `waived`, `transitive_parent`, `impl_and_ver`, `impl_only`, `ver_only`, `unlinked`) -> exact `tracewerk-core` `verification_state` (`verified`, `transitive`, `waived`, `deprecated`, `failed`, `unverified`, `skipped`, `static_only`). Every weight comes directly from `tracewerk-core`.
- **Visual (`REQ-0105`, `REQ-0106`, `REQ-0108`):** tokens only, in light and dark; only Regular 400 and Semibold 600; Lucide for control icons plus one Tracewerk origin icon set.
- **Layout checks (`REQ-0109`..`REQ-0111`):** real 4K check at 100% including maximum widths; dashboard and form centered within 1 px; a click hits exactly the node it draws.
- **Layout function (`ADR-0013`)** computes the base layout with
  `layout(logical_width, logical_height) -> {mode, panes, widths, gaps}`. Logical size is
  physical size divided by the scale factor. Side pane widths also use the requirement tree
  content and saved widths as specified in `ADR-0015`.

| Physical | Scale | Logical | Mode |
|---|---|---|---|
| 1920x1080 (Full HD minimum) | 100% | 1920x1080 | wide |
| 2560x1600 (WQXGA standard) | 100% | 2560x1600 | wide |
| 3840x2160 | 100% | 3840x2160 | wide |

- **Modes (`REQ-0093`):** Use actual window width after desktop decorations. Smaller windows do not change the minimum monitor size. Use compact below 1080 logical width (1 pane), 2 panes from 1080 to 1279, 3 panes from 1280, wide from 1920.
- **Limits (`REQ-0094`, `ADR-0015`)** use logical pixels for fixed widths and gaps. Center
  the dashboard and header controls within a grid of at most 1440. Limit the draft form to
  720, prose to 72ch, group gaps to 24, and the graph neighbor edge gap to 96. In modes with
  side panes, the default explorer width fits the widest requirement tree row plus a margin.
  Include the full title and coverage badge in the row width. The default has a minimum of
  280 and a maximum of 30 percent of the logical window width. Use an ellipsis when a title
  does not fit and keep its coverage badge fully visible. The inspector default is 360 to
  480. The user can drag either pane with the mouse from its minimum (280 for the explorer
  and 360 for the inspector) up to 45 percent of the logical window width. Save each dragged
  width across app restarts and apply the same limits on restore.
  No clipping and no horizontal shell scroll (`REQ-0091`). A resize keeps focus, selection,
  search, and drafts (`REQ-0092`).
- **Contrast (`REQ-0089`):** text at least 4.5:1; large text and UI parts at least 3:1, in light and dark themes. Values come from the baseline 3 design extension (`specs/design/baseline-3/README.md`, `tokens.json`), which extends `specs/design/tokens.json`.
- **Failure cases:** ID generation failure (`REQ-0098`), clipboard write failure (`REQ-0068`), blocked draft (`REQ-0069`), ID collision (`REQ-0070`), stale or missing revision and input errors (`REQ-0076`, `REQ-0078`), no workspace (`REQ-0081`), Revise with no selection (`REQ-0082`).

### Baseline 3.2 dashboard and lists

The dashboard opens on the summary. Promote the card in the table to first place. Keep the
relative order of the other cards. Enter on the first card opens its drilldown. Resume still
opens the previous task. Settings keeps the dashboard focus in memory for the session.

| Dashboard focus | First card and default drilldown |
|---|---|
| Requirements engineer (initial) | Uncovered requirements |
| Architect | Requirements with architecture links |
| Tester | Failed requirements |
| Quality lead | Violations |

Count each requirement with architecture links once, even if it has several links. Violations
counts entries in the CLI violation list. Both lists use the same page controls as Covered.
Use one-based positions. Disable Previous on the first page and Next on the last. For an empty
list show `0 of 0`. Selecting a requirement reveals it even when its tree row was off screen.

Next item to fix visits `E_UNRESOLVED_REF` and `E_DEPRECATED_REF` entries in the violation list.
It moves to the page that contains the entry. After Reload, keep the current entry if it still
exists. If it was fixed, show the next remaining entry in CLI order, wrapping to the first
remaining entry at the end. Show completion when neither code occurs in the new result.

Use the artifact kind of the item shown. A requirement defaults to REQ. An explicit
`attributes.kind` of `HLR` or `ADR` identifies that kind for display. An architecture,
implementation or verification link supplies ARCH, IMPL or VER. A Failed card counts requirements. It carries
the REQ mark and the word Failed.
In the Sankey flow, a root takes its requirement kind. A binding node carries the kind marks of
its evidence, including both IMPL and VER for `impl_and_ver`. A binding without evidence uses
REQ. The last column carries VER and the exact verification state. A ribbon repeats its source
marks and identifies its endpoints in its label. The legend pairs every displayed mark with text.
These marks use the weights and three columns of REQ-0115.

### Technical Plan for Baseline 3
1. Add `generate_id`, `render_definition`, and `impact` as public entry points of `tracewerk-core`, with unit tests.
2. Add the draft, dashboard, task, key, progress, and layout model to the `tracewerk-gui` library with a clipboard port and an injected clock.
3. Add views over the model with tokens from the baseline 3 design extension.
4. Add component tests through the external seam and the manual acceptance run.

### Baseline 4 desktop contract

Use the [baseline 4 design and scenario contract](design/baseline-4/README.md)
for all seven reference states. Its layout, flow columns, mode choices, dashboard preview
and 4K metrics replace the corresponding baseline 3 presentation limits on these views.
Apply the side pane rules of `ADR-0015` to these views where the panes are shown.
The dashboard loads only the visible priority preview before a drilldown. The core provides its summary, band weights and priority rows in the repairs query alongside the full repair list. Its flow groups
requirements, architecture and implementation links, verification links and JUnit outcomes.
Each band opens its contributing items. Every New ID entry opens the modal in flow 7.

#### Trace presentation

Apply the presentation in `REQ-0134` to Trace only. Keep the five lanes and the reference 02
layout, card density, radii, typography, artifact kind colors and cues. Keep breadcrumbs,
branch expansion, thin connectors and active path emphasis. Lane surfaces define the lane
regions. Remove duplicate outer lane frames and unnecessary separators where a surface
already shows the grouping. Keep functional boundaries. The contrast between a lane fill
and its surrounding surface is lower than the contrast of the state marks. Status
color is confined to the status icon or label area and leaves the status meaning intact.
The selected card has a visible cue of its own. The keyboard focus ring follows keyboard
focus, and the active path remains visible in its connectors. Use the approved token bindings
for Trace. Shared design tokens, the other views and all seven SVG references retain the
existing desktop contract.

Baseline 4.2 fixes the artwork for the app logo and application icons in the
[logo asset guide](design/logo/README.md).

#### Origin icons (`REQ-0160`, `REQ-0108`, `ADR-0016`)

Every evidence card shows one origin icon. The icon follows the origin system, never the
source format: a DOORS item exported as ReqIF shows the DOORS icon. Draw the icon in
`ink-muted` in Light and Dark with at least 3:1 contrast against the card fill (`REQ-0089`).
Its tooltip and accessible name give the display name (`REQ-0101`). Keep it visually separate
from the artifact kind cue (`REQ-0123`). The icons are own monochrome SVGs in the Lucide line
style. No vendor logos.

| Origin id | Display name | Icon asset |
|---|---|---|
| `workspace` | Workspace | by evidence role: `origin-document.svg` for DEF and REF requirement sources, `origin-code.svg` for ARCH and IMPL text sources, `origin-test.svg` for VER links and JUnit testcases |
| `jama` | Jama | `origin-jama.svg` |
| `sharepoint` | SharePoint | `origin-sharepoint.svg` |
| `github` | GitHub | `origin-github.svg` |
| `doors` | DOORS | `origin-doors.svg` |
| default (any other id) | the raw origin id | `origin-default.svg` |

Adding an importer adds one row to this table and one SVG asset.

### Public Release and Distribution (`REQ-0161`..`REQ-0165`, `ADR-0017`)

The first public version is `0.1.0` with the tag `v0.1.0`, for Linux x86_64 only. It is
before beta, so the policy of `ADR-0010` stays in force. Each GitHub release has one release
archive and one checksum file:

- `tracewerk-<tag>-x86_64-unknown-linux-gnu.tar.gz`
- `tracewerk-<tag>-x86_64-unknown-linux-gnu.tar.gz.sha256`, in `sha256sum` format

The release archive has one top-level directory with the archive name without `.tar.gz`. The
directory holds exactly these files:

| File | Content |
|---|---|
| `tracewerk` | CLI executable, mode 755 |
| `tracewerk-gui` | desktop app executable, mode 755 |
| `LICENSE` | licence of Tracewerk |
| `README.md` | installation, system packages for each host and use |
| `THIRD-PARTY-LICENSES` | third-party licence notice, plain UTF-8 text |
| `licenses/Inter-OFL.txt` | OFL text of the embedded Inter font |
| `licenses/JetBrainsMono-OFL.txt` | OFL text of the embedded JetBrains Mono font |

- **Version:** `tracewerk --version` and `tracewerk-gui --version` print the executable name
  and the tag without `v`, for example `tracewerk 0.1.0`. `tracewerk-gui --version` needs no
  graphical session.
- **Supported hosts:** Ubuntu 24.04, Ubuntu 26.04 and Debian 13 on x86_64. Build the
  executables on Ubuntu 24.04, because it has the oldest glibc of the three (2.39). The CLI
  needs only the libraries of `REQ-0033`. The desktop app can need system packages from the
  standard package sources of the host. They count as OS system libraries for `REQ-0038`.
- **Licence notice:** a line of exactly 80 `=` characters starts each entry. Text before the
  first such line is a header. An entry has these lines in this order, then one blank line and
  the licence text, which is not empty:
  - `Name: <name>`
  - `Version: <version>`, required for crates and optional for other entries
  - `License: <SPDX expression>`

  The entries that are not crates are `Inter`, `JetBrains Mono`, `Lucide icons` and
  `Rust standard library` (`MIT OR Apache-2.0`). Entries are sorted by name, then version, in
  bytewise order.
- **Packaging script:** `implementation/packaging/package.py --tag <tag> --bin-dir <dir>
  --out-dir <dir>` builds the archive, notice and checksum file from the compiled executables
  in `--bin-dir`. It works offline on a developer host when the locked crate sources are in
  the local Cargo home. It reads them from `CARGO_HOME` when set. When a crate source has no
  licence file, the script uses the upstream text that the project keeps as
  `implementation/packaging/licences/<crate>.txt`. Packaging fails when a linked crate has a
  licence text in neither place, or when that directory has a file for a crate that is not
  linked. On failure the script exits with a code other than 0, prints the reason with the
  crate name, if any, to `stderr` and leaves no release archive.
- **Publication:** the Leitwerk release workflow creates the GitHub release first. Then a
  human starts the project-owned GitHub workflow for that tag. It compiles both executables
  on Ubuntu 24.04, calls the packaging script and attaches the two files. It holds no
  packaging logic of its own. No push, schedule or agent starts a publication.
- **Desktop entry:** the `.desktop` entry and application icons of `REQ-0156` are not part of
  the release archive.
- **crates.io:** publication of `tracewerk-core`, `tracewerk` and `tracewerk-gui` is a later
  slice under `HLR-0013`. That slice adds its own requirements. Until then the CLI package
  keeps the name `tracewerk-cli`.

## Architecture References

- `ADR-0014` extends the engine-first boundary to every baseline 4 workspace query.
- `ADR-0002`: 16-character uppercase hex UTC-hour+entropy Tracewerk IDs, five link roles (`DEF`, `REF`, `ARCH`, `IMPL`, `VER`), and colon plus known-role underscore trace token grammar.
- `ADR-0003`: Original plain-text manifest, policy file, and intermediate file decision (superseded by `ADR-0004`).
- `ADR-0004`: Manifest defaults (fixed `all` parent coverage default with per-requirement `any`), optional intermediate file diagnostic arrays, and `tracewerk-core` subprocess and network isolation.
- `ADR-0005` sets `implementation/` as the Rust workspace directory.
- `ADR-0006` defines the Rust workspace and parallel engine and supersedes `ADR-0001`.
- `ADR-0008` replaces only the GUI choices of `ADR-0001` and `ADR-0006` decision 2: Linux x86_64 only, `gpui-kit` 0.13.0, `gpui-pre` `=0.3.16`, embedded Inter and JetBrains Mono fonts. The CLI and all other decisions stay.
- `ADR-0010` supersedes only the Rust minimum of `ADR-0007` and `ADR-0008` decision 3: latest Rust stable and latest compatible `gpui-kit` with matching `gpui-pre` throughout development, including the entire beta (decision 2), exact pair in manifest and `Cargo.lock`, no network in the app. Stabilization branches (decision 7) start only after beta, when the human explicitly elects stabilization. No date or beta milestone starts them automatically.
- `ADR-0011` (proposed): session-only drafts, clipboard transfer, core render and impact entry points, revision states.
- `ADR-0012` (proposed): dashboard, tasks, task context, keyboard map, progress and feedback timing.
- `ADR-0013` (proposed) defines the logical-size layout function, display sizes, modes, and
  contrast.
- `ADR-0015` supersedes only `ADR-0013` decision 4 and defines width limits and pane resizing.
- `ADR-0016` (proposed) adds the optional per-record `origin` key to intermediate file `schema_version = 1` (amends the key list of `ADR-0004` decision 3) and sets the origin icon policy.
- `ADR-0017` (proposed) sets the distribution channels and the crates.io package names. It supersedes only the crate name `tracewerk-cli` in `ADR-0006` decision 1, from the crates.io slice on.
- `ADR-0009` supersedes only `ADR-0008` decision 4: Inter for general UI, JetBrains Mono for IDs, paths, and hashes, and OS fallback only for glyphs missing from both embedded fonts.

## Test Seams and Verification Plan

- Drive the modal with keyboard and pointer and restore the draft after Esc
  (`REQ-0144`, `REQ-0145`). Extract a child definition, inspect the three evidence tokens,
  and compare batch IDs (`REQ-0146`, `REQ-0147`, `REQ-0148`). Edit a title and change the
  preview format (`REQ-0149`, `REQ-0150`). Capture editor arguments and clipboard bytes
  (`REQ-0151`, `REQ-0152`). Save externally and check the detected location and selection
  after Reload (`REQ-0153`). Compare core, CLI JSON and GUI results (`REQ-0154`).
- Compare release views to all seven SVGs and inspect the 4K type and spacing on screen
  (`REQ-0125`, `REQ-0126`). Inspect icon assets and theme bindings (`REQ-0127`).
- Compare the menu bar mark in both themes and activate it from Trace & Link (`REQ-0155`).
  Check the installed icons against the approved SVGs (`REQ-0156`).
- Drive mode, overview and category actions through the model (`REQ-0128`, `REQ-0129`,
  `REQ-0132`). Read Markdown and YAML group data and compare branch totals (`REQ-0130`, `REQ-0131`).
- Compare trace and repair queries with source edges, testcase identities and report lines
  (`REQ-0133`, `REQ-0135`, `REQ-0138`). Drive graph and queue actions with keys and pointer
  (`REQ-0134`, `REQ-0136`). Capture editor handoff with an argument-recording stub (`REQ-0137`).
- For `REQ-0134`, take four Trace captures total for OPS-003013. Capture the current
  baseline-4.6 build in Light and Dark and the candidate implementation in Light and Dark.
  Compare baseline and candidate within each theme at identical state. Use the same workspace,
  selection, trace depth, viewport, keyboard focus and display scale for each pair. Check lane
  fills and verify that the candidate removes duplicate outer lane frames and unnecessary
  separators where a surface already shows the grouping and retains functional boundaries.
  Check that status marks stay within their icon or label area. Compare radii, layout, density,
  typography, artifact kind colors and reference cues with the approved Trace presentation.
  In a separate interaction check with color removed, move keyboard focus away from selection,
  verify that selection, focus, active path and status remain distinguishable, then select with
  Enter. Measure contrast against the rendered adjacent surfaces in both themes (`REQ-0089`,
  `REQ-0123`). Keep the review captures outside Git.
- Compare matrix rows, group totals, drawer and CSV to fixture evidence (`REQ-0139`, `REQ-0140`).
  Compare all four JSON queries and both scenario contracts headlessly
  (`REQ-0141`, `REQ-0142`, `REQ-0143`).
- In `small-startup-showcase`, select in Specify "Show a pickup deadline"
  (`0EE2923BB5AEF289`), the flat branch REQ `0EEBB73723D936DE` (direct IMPL
  and VER) and the deep branch HLR `0EEBBF2D5BE49791` (four levels down to leaf
  `0EEBBD5014F36CE7`). Scroll the refinement view. At each selection, compare
  the rendered production view in Light and Dark with the approved renders
  `specs/design/mockups/graph-level-bands.svg` and
  `specs/design/mockups/graph-level-bands-dark.svg`. Check band colors,
  labels, dividers, the ARCH and IMPL band, the VER band and its right rail,
  and compact band height. Check card fills, selection, text content and
  connector routes against the prior view. Measure contrast against the
  actual rendered band below each item. Normal text needs at least 4.5:1.
  Large text and functional connectors need at least 3:1; the decorative
  level divider has no contrast check. Check that band and divider colors
  come from the `band-*` tokens (`REQ-0089`, `REQ-0105`, `REQ-0158`).
- Feed an intermediate file with origin values `doors` (ReqIF source format), `jama`,
  `unknownx` and one record without origin to `tracewerk check` and compare the check JSON
  origins. Check that existing extract digests do not change (`REQ-0159`, `REQ-0034`). Load the
  same file in the desktop app and compare each evidence card icon, tooltip and accessible name
  in Specify and Trace with the table and the CLI report. Measure icon contrast on card fills
  in both themes (`REQ-0160`, `REQ-0134`, `REQ-0158`, `REQ-0089`). Inspect icon sources
  (`REQ-0108`).
- **Release packaging (`tests/component/`, offline):** run the packaging script on compiled
  executables with tag `v0.1.0`. Compare the archive name, file list, modes and `--version`
  output with the release archive table (`REQ-0161`). Run `sha256sum -c` on the intact and on a
  changed archive (`REQ-0162`). Split the notice into entries, check their format and
  order, and compare them with `cargo tree` for the target. Then set `CARGO_HOME` to a copy
  where one linked crate has no licence text and check that packaging fails. Use a crate
  without a file in `implementation/packaging/licences/`. In a copy of the project, put a file
  for an unlinked crate into that directory and check that packaging fails (`REQ-0163`). No
  test needs GitHub or starts a publication.
- **Release acceptance (manual, before the announcement):** on a clean installation of each
  supported host, follow only the README. Verify and unpack the release archive, run both
  executables (`REQ-0164`) and run every README command (`REQ-0165`). Repeat the checks of
  `REQ-0033` and `REQ-0038` on the released executables.
- **Unit (`implementation/crates/tracewerk-core`)**
  `REQ-0007`, `REQ-0010`, `REQ-0020`, `REQ-0021`, `REQ-0022`, `REQ-0023`,
  `REQ-0024`, `REQ-0025`, `REQ-0028`, `REQ-0037`. Compare output bytes with 1 and
  2 worker threads and with the default count, and check the effective pool size.
- **Component (`tests/component/`, black-box `tracewerk` CLI over fixture workspaces):** `REQ-0001`, `REQ-0002`, `REQ-0003`, `REQ-0004`, `REQ-0005`, `REQ-0006`, `REQ-0008`, `REQ-0009`, `REQ-0011`, `REQ-0012`, `REQ-0014`, `REQ-0015`, `REQ-0016`, `REQ-0017`, `REQ-0018`, `REQ-0019`, `REQ-0026`, `REQ-0027`, `REQ-0029`, `REQ-0030`, `REQ-0031`, `REQ-0034`, `REQ-0035`.
- **Acceptance (`holdout/main`, black-box release binary):** `REQ-0013`, `REQ-0032`, `REQ-0033`, `REQ-0036`, plus end-to-end smoke of `REQ-0001`..`REQ-0035`.
- **Desktop unit (`implementation/crates/tracewerk-gui`):** `REQ-0043`, `REQ-0048`, `REQ-0049`, `REQ-0050`, `REQ-0051`, `REQ-0089` (contrast of every token pair in both themes), `REQ-0105` (token bindings), `REQ-0106` (font weights 400 and 600 only), `REQ-0108` (Lucide for controls plus one origin icon set), `REQ-0116` (native `gpui-kit` widget imports and 0 extra toolkit crates).
  `REQ-0043` uses source inspection of the `tracewerk-gui` sources and the
  `tracewerk-core` manifest. `REQ-0049` checks the 2 bundled font families, the role of each family
  (Inter for general UI, JetBrains Mono for IDs, paths, and hashes), and the
  fallback policy (OS font only for glyphs missing from both). It needs no
  particular system font.
- **Desktop external seam (`tests/component/`):** independent headless tests
  are cargo integration tests in a separate harness under `tests/component/`.
  They import the public model API of the `tracewerk-gui` library crate (load
  a workspace, reload, retry, search, select, back, read the model) and need
  no rendering and no new shipped flag. Each test also runs the `tracewerk
  check` CLI on the same fixture and compares only analysis data (summary,
  violations, warnings, requirement fields, diagnostics lines) with the
  model. The harness has no analysis engine of its own.
- **Desktop component (headless, through the external seam):**
  `REQ-0041`, `REQ-0042`, `REQ-0044`, `REQ-0045`, `REQ-0046`, `REQ-0047`, `REQ-0052`, `REQ-0053`, `REQ-0054`, `REQ-0055`, `REQ-0056`, `REQ-0057`, `REQ-0058`, `REQ-0059`, `REQ-0060`, `REQ-0061`, `REQ-0062`, `REQ-0064`, `REQ-0065`, `REQ-0066`, `REQ-0067`, `REQ-0068`, `REQ-0069`, `REQ-0070`, `REQ-0071`, `REQ-0072`, `REQ-0073`, `REQ-0074`, `REQ-0075`, `REQ-0076`, `REQ-0077`, `REQ-0078`, `REQ-0079`, `REQ-0080`, `REQ-0081`, `REQ-0082`, `REQ-0083`, `REQ-0084`, `REQ-0085`, `REQ-0086`, `REQ-0087`, `REQ-0090`, `REQ-0092`, `REQ-0093`, `REQ-0094`, `REQ-0096`, `REQ-0097`, `REQ-0098`, `REQ-0099`, `REQ-0100`, `REQ-0101`, `REQ-0102`, `REQ-0103`, `REQ-0104`, `REQ-0107`, `REQ-0110`, `REQ-0111`, `REQ-0112`, `REQ-0113`, `REQ-0114`, `REQ-0115`.
  Baseline 3 tests add a fake clipboard port that can fail, an injected clock, and the layout function. Round trip tests render into a temporary source root outside the workspace and run the core extractor. Fixtures include the `small-startup-minimal` scenario (Market Bell: 3 of 5
  covered, "Show a pickup deadline" unverified, "Print a pickup label"
  skipped). Seam tests search the full ID of "Print a pickup label", follow
  its parent, check the cleared search, then Back and check the restored
  search text. Both steps check tree highlight, graph center, and inspector.
- **Desktop acceptance (manual, release executable):** `REQ-0038`, `REQ-0039`, `REQ-0040`, `REQ-0063`, `REQ-0088`, `REQ-0091`, `REQ-0095`, `REQ-0109`. `REQ-0091` and `REQ-0095` run on Market Bell and Northline at the 3 configurations of the resolution table. `REQ-0088` runs on the release executable with Northline and reads the dispatch and presented-frame telemetry. `REQ-0109` runs on a real 3840x2160 display at 100%.
  A person runs the click flow on Market Bell: Open, search "pickup", select,
  inspect, follow a neighbor, Back, Reload. The run also searches the full ID of
  "Print a pickup label", follows its parent (search cleared), and checks that
  Back restores the search text.
- **Baseline 3.2 unit checks** (`REQ-0121`, `REQ-0123`). Count index builds, tree traversals,
  category scans and Sankey calculations during redraw. Resolve kind tokens and cues for each
  surface and run the existing contrast check on every added pair in both themes.
- **Baseline 3.2 component checks** (`REQ-0117`, `REQ-0118`, `REQ-0119`, `REQ-0120`,
  `REQ-0122`, `REQ-0124`). Count actual row and detail builds. Compare all pages to the CLI.
  Cross a page boundary, fix a reference in the fixture, reload and continue. Hold a core call
  while tabbing. Check each focus against the table and compare workspace digests.
- **Desktop acceptance** (`REQ-0117`, `REQ-0118`, `REQ-0119`, `REQ-0122`). Run Northline with
  5000 requirements and warm local files on the Core i9-13900K reference host with Hyprland
  Wayland at 3840x2160 and 60 Hz. Launch with the manifest path. End startup timing at the
  first frame that shows usable dashboard counts. Time analysis from the start of the core
  call until its result is ready. Time each action from input to the first frame that shows
  the result. For clicks, start at button release. Also record the Covered click in debug.
  Measure progress feedback separately under `REQ-0088`.
- **Architectural Fitness (`leitwerk fitness`)** enforces `ADR-0006` (zero terminal I/O in
  `tracewerk-core/src/`) and `ADR-0004` (zero subprocess or network calls in
  `tracewerk-core/src/`). It also checks project Rust rules (no `.unwrap()` in
  non-test code and a 600-line file cap).

## Non-Goals
- No web server. The only desktop deliverable is the Linux x86_64 desktop app (`ADR-0008`).
- No Windows or macOS desktop release, snapshot comparison, suspect-link tracking, or new adapters. Baseline 3 allows session-only drafts and clipboard transfer in the desktop app, but no editing of workspace files and no saved drafts. No corner-case expansion beyond the listed flows.
- No cross-repository resolution, remote fetching, or Artifactory, Git, or ALM network access in Baseline 1 (external CI pipelines may gather and convert remote data into local intermediate files).
- No Git CLI invocation, Git history inspection, or branch analysis at runtime in Baseline 1.
- No built-in user authentication, authorization, or change-history audit log (authorship and change history are delegated to Git).
- No in-place modification of project source, specification, or test files by the CLI or the desktop app. Printing generated Tracewerk IDs to stdout, initializing a new policy file, and Baseline 3 session-only drafts that leave the app only through the clipboard are not source-file changes.
- No external or proprietary tool connectors in Baseline 1 (no ReqIF, Word, Excel, PDF, DOORS, Polarion, Jira, Simulink, or CAD adapters).
- No test result formats other than JUnit XML in Baseline 1.
- No text encodings other than UTF-8 and no localized diagnostics (English only) in Baseline 1.
- No snapshot diffing or suspect-link change tracking.
- No automatic fixing or rewriting of malformed tokens or source files, and
  no tool-level caching between runs in Baseline 1. The per-file extraction
  boundary allows a later verified cache with identical outputs (`ADR-0006`).
  Warm benchmark runs may use the OS page cache.
- No binary databases, SQL stores, background daemons, or network services.
- No new importer or source adapter for Jama, SharePoint, GitHub or DOORS in Baseline 5.3, and no vendor logos as origin icons (`ADR-0016`).
- No Windows or macOS builds, archives or release verification in the first public release.
- No desktop entry, icons or install script in the release archive.
- No distribution packages, auto-update or signed archives. The SHA256 file shows that the download is complete and unchanged. It does not prove who built the archive.
- No crates.io publication in `0.1.0` and no stable `tracewerk-core` API during `0.x` (`ADR-0017`).
- No Windows or macOS release verification gates and no scale or memory-limit gates beyond the 10,000-requirement reference repository in Baseline 1.
- No formal safety tool qualification kit (such as DO-178C or ISO 26262 certification artifacts) in Baseline 1.

## Open Questions
None.
