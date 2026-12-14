# Baseline 4.1 desktop design

For REQ-0125, capture each release view at 3840x2160 in the Light theme at 100% scale.
Use real workspace values, paths, lines and outcomes. Open the state in the table
and check that every listed element is visible in the screenshot.

| Reference | View state and element checklist |
| --- | --- |
| [Shell and work modes](reference/01-shell-and-work-modes.svg) | Open Northline. Check the command bar, left rail, focus choices, four health cards, clickable flow, priority queue, active context, mode guide and status bar. |
| [Layered trace](reference/02-traceability-layered.svg) | Open OPS-003013, select two hops, expand its parent and focus a card. Check the breadcrumb, controls, five lanes, labeled edges, hidden counts, preview and legend. |
| [Actionable violations](reference/03-violations-actionable.svg) | Select the failed dispatch check. Compare the group controls, progress and filtered list on the left with the cause, impact, numbered steps, locations and navigation on the right. |
| [Requirements by category](reference/04-requirements-by-category.svg) | Expand Scheduling, Dispatch, River terminal. Compare the tree and health bars, breadcrumb, filters, paged table, kind and health chips, source actions and bottom preview. |
| [New ID modal](reference/05-new-id-context.svg) | Select OPS-003013 in River terminal and open New ID. Enter a similar title. Check the dimmed workspace, three modes, category and parent strip, Clear context, kind controls, title, match and Inspect, description and editable placement on the left. On the right check the ID, Copy ID, regenerate action, three formats, snippet, target file and line, editor and target controls. Check the handoff steps, shortcuts, Cancel, Copy Snippet and Copy & Close. |
| [New ID after Reload](reference/05b-new-id-after-reload.svg) | Copy the child definition, paste and save it in the external editor, then Reload. Check the confirmation with its ID, indexed file and line, category, parent, Jump to item, link and New ID actions. Check the increased branch count, new row, missing evidence, selected preview with source actions, and status bar. |
| [Coverage matrix](reference/06-coverage-matrix.svg) | Open the failed JUnit cell for OPS-000100. Compare the summary, scope controls, column switches, grouped rows, readiness, paging and right evidence drawer. |

The window starts on the dashboard. Rail and focus buttons open the mode's main view directly.
Ctrl+1 through Ctrl+6 select Specify, Trace, Repair, Change, Release and Setup in that order.
Change opens the existing revision and impact view. Setup shows configured sources, include
rules, diagnostics and Retry. Back restores selection, filters and page. The command bar offers
workspace and focus, global jump (Ctrl+K), Back, Reload (Ctrl+R), New ID (Ctrl+N) and Modes.
The app logo opens the dashboard. Keep the desktop menus and Settings reachable. Every New ID
entry opens the blocking New ID modal for the current selection. The status bar identifies the workspace and current scope.

| Mode | Main view |
| --- | --- |
| Find & Specify | Requirements by category or the ungrouped refinement view |
| Trace & Link | Layered trace |
| Verify & Repair | Repair queue |
| Review a Change | Revision and impact |
| Review & Release | Coverage matrix |
| Set up & Recover | Source configuration and diagnostics |

## Size and color

Use the approved 1920-wide composition, including the 84 px mode rail. The redesigned
views use the available width inside the shell. Baseline 3 form and prose limits still apply
to the draft and to reading text. Use the existing Light and Dark artifact-kind tokens from
[baseline 3](../baseline-3/tokens.json). Tint Lucide SVGs from gpui-kit-assets with the
foreground token for their control state. Supply one original Tracewerk SVG for the app logo.

At 3840x2160 and 100%, apply the [baseline 4 tokens](tokens.json). Use the following logical pixel tokens across the shell, menus,
controls, table, inspector and status bar. Retain regular and semibold weights. The type
takes up less of the screen than a proportional doubling of the reference. Compare on the
physical display. Read a path, a failed outcome and its repair step without zooming.

| Type role | 4K size / line height |
| --- | --- |
| Metric | 30 / 38 |
| Heading | 22 / 30 |
| Body and emphasis | 17 / 24 |
| Caption and identifier | 15 / 22 |
| Label and small identifier | 14 / 20 |

At 4K use 5, 10, 15, 20, 30 and 40 px for the six spacing tokens in ascending order.
Apply them to icon gaps, control padding, panel insets, lane gutters and section gaps.
Grow rows and bars to fit their line height and padding. Check all seven states at all three
supported display sizes for readable text, visible focus and zero horizontal shell scroll.

## Counts and paths

The dashboard separates requirement coverage from testcase outcomes. The matrix compares
direct evidence and shows the core coverage state of each requirement, including inherited
coverage. Category membership never creates an edge. A card connects to the ID named by
its token. An architecture or ADR card and an implementation card in adjacent lanes need
a recorded relationship to draw an edge between them. Show a suspect mark only when the
source explicitly marks a link for review. Relative ages in the references illustrate
available metadata. Show the supplied revision when present.

## Scenario data contract

The component-test-author owns the following additions and the expected CLI results.
Northline currently has 5,000 definitions, refinement links, one flat evidence token file
and one generated report. Its 4,850 passing, 100 skipped and 50 failing testcases give
4,760 covered requirements under the current parent rule. Its definitions lack descriptions,
categories and owners. There are no separate ADR, implementation or testcase sources.

Assign a source group to each of the following title families. Ignore the OPS suffix when
matching. Use lowercase path segments and append the site from the title as the third
segment (north-depot, west-warehouse, airport-hub or river-terminal).

| Top group | Second segment and assignment | Rows |
| --- | --- | ---: |
| operations | pickup, delivery, dispatch for Confirm parcel pickup, pallet delivery or order dispatch | 725 |
| scheduling | pickup, delivery, dispatch, transfer for Schedule and the matching work phrase | 1,000 |
| tracking | same four work phrases for Track | 993 |
| records | pickup, delivery, dispatch for Record and the three Operations work phrases | 737 |
| inventory | transfer-confirmation for Confirm stock transfer, transfer-records for Record stock transfer | 528 |
| assurance | dispatch-review for Review order dispatch, delivery-review for Review pallet delivery | 492 |
| Uncategorized | omit the group for Review parcel pickup and Review stock transfer | 525 |

The existing scheduling:dispatch:river-terminal branch has 49 rows.
Add descriptions for all six top groups in the manifest. Keep the five thousand IDs and OPS
labels. Mark the existing ancestor 3F4B1A70C074718E as HLR. Describe its obligation, the
intermediate OPS-000602 parent and the OPS-003013 dispatch requirement in their source.
Give an existing sibling under that parent a description. Include an owner and revision on the selected
requirement and one linked source. Leave one sibling without either field.

Supply named architecture and ADR sources, including a dispatch cutoff decision with an
explicit review mark. Link the scheduler design and implementation to OPS-003013. Link
the decision and delivery implementation to OPS-000100. Add named test functions matching
the generated identities for OPS-003013 (pass), OPS-000100 (fail) and OPS-000098 (skip).
Include these files in the manifest. Give each a description or meaningful source label.
Verify every reported path and one-based line against the actual token or function.
Keep the failure and skip messages. Include an editable REF token to an undefined ID,
OPS-000008 with its IMPL token removed, and OPS-000412 without static VER or a testcase. Retain representative
passing, failing and skipped rows when creating the no-testcase row. Derive updated
expected totals from the resulting sources. Record the known row IDs and expected
locations for the component checks. Correct the REF in a temporary copy and check Reload. In a separate temporary case, repeat one definition and
check that the repair item names both editable lines.

Market Bell (small-startup-minimal) already has Markdown and YAML, a three-level
refinement path, one architecture file, real Python implementation and test functions,
a passing test, a skipped test and one unverified leaf. Its owner and group fields are
absent. Keep all five IDs, the existing three covered rows and the ungrouped workspace.
Mark the YAML root as HLR and add a description to the counter workflow parent.
Use the architecture file and existing test functions for source jumps. Check absent
owner and last change on a leaf. Exercise a YAML group and optional description in a
temporary copy. Northline supplies the failing testcase and unresolved reference.
