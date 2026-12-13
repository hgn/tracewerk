# Desktop presentation and acceptance

Apply the base [palette and measurements](../tokens.json) through the
[Baseline 3 bindings](tokens.json). Use this contract over legacy mockups.
The monochrome prototype tests routes and relative hierarchy. It has no production
theme or performance authority.

## From screen to usable space

GNOME [recommends 1024 × 600 for desktop displays](https://developer.gnome.org/hig/guidelines/adaptive.html).
This is a product floor for Tracewerk on Linux. A desktop panel consumes pixels.
Use the actual client width after compositor scaling and window decorations to select
layout. Measure in logical pixels inside the application including the app header.
Run the smallest screen at 100% with a 960 × 500 client. Allow vertical scrolling
inside content. The user must reach the focused control and the primary action.
Only the graph and data grids may pan horizontally inside their own region.

| Client width | Reading order and space allocation |
| --- | --- |
| 960 to 1079 | One work surface. List → detail → evidence. Back restores the list. Keep the primary actions reachable. Secondary details open inline. |
| 1080 to 1279 | Results and selected detail side by side. Impact and evidence share the detail area. |
| 1280 to 1919 | Explorer, central work and inspector. At 1280 use 280 and 360 side panes by default. Allow the center to reflow. |
| 1920 and up | Keep the three regions anchored. Bound side panes, center dashboard and forms. Let the graph display additional context at the same density. |

Align header controls and the wide dashboard to one centered twelve-column grid
up to 1440 logical px. Keep header actions together with gaps of at most 24 px. Use equal
outer margins within one pixel. Coverage occupies four columns and next actions eight.
Put evidence lists below, aligned to the same grid. Collapse to one reading column
in compact mode. Keep a draft within 720 px and prose within 72ch. Left align labels
and fields. Group gaps stay at or below 24 px in the active content. Never justify
buttons to opposite ends of a 4K monitor. Keep the selected graph node and direct
neighbors in one cluster. Grow the canvas around them. Center the cluster on first
open, preserve user pan thereafter and reveal a newly followed neighbor. Measure
the axis gap between facing edges of adjacent connected ranks, at most 96 px.
When 5000 rows exist, limit rendering to the visible range plus overscan. Reveal
selection by stable ID, independent of list index and scroll offset.

### Required rendering matrix

| Physical display | OS scale | Logical full area | What to exercise |
| --- | ---: | --- | --- |
| 1024 × 600 | 100% | 1024 × 600 | 960 × 500 client, long text, Retry, draft and keyboard |
| 1280 × 720 | 100% | 1280 × 720 | Boundary at three panes, list and form |
| 1366 × 768 | 100% | 1366 × 768 | Laptop workflow with native chooser |
| 1920 × 1080 | 100% | 1920 × 1080 | Wide transition, resize through both narrow modes |
| 2560 × 1440 | 100% | 2560 × 1440 | More rows, constant group gaps |
| 3840 × 2160 | 100% | 3840 × 2160 | Dashboard centering and bounded graph neighborhood |
| 3840 × 2160 | 125% | 3072 × 1728 | Fractional scaling, focus and graph hit tests |
| 3840 × 2160 | 150% | 2560 × 1440 | Compare layout to native 2560 width |
| 3840 × 2160 | 200% | 1920 × 1080 | Compare layout to native 1920 width |

Run both examples and both themes. Record physical display size, scale, actual client
bounds, font scale, compositor, app revision and a screenshot outside Git. Test one
pixel below and at 1080, 1280 and 1920. Resize while a draft is dirty and again
with OPS-000031 selected. Check focus, typed text, selected ID, query and visible
row. No overlapping controls, clipped actions or hidden keyboard targets. Click
the center of each visible graph node after resize. Each hit must match its label.
A browser viewport test is preliminary. Repeat in the native build with compositor
scaling before accepting the requirement.

## Visual vocabulary

- Inter Regular and Semibold. Use metric 22/28 once for the dominant number, heading
  15/20, body 13/18 and meta 12/16. JetBrains Mono Regular 12/18 is for IDs, paths
  and hashes. Use ADR-0009 fallback. No other weights. Let text wrap, including long IDs.
- Space on a 4 px base. Use 4 for related labels, 8 between controls, 12 within
  groups, 16 panel padding, 24 group separation, 32 outer inset when space allows.
  Corner radii are 4, 6 and 10. Use one Lucide outline family at 16 logical px,
  1.5 px stroke. Give each control an accessible name. Include text for ambiguous actions.
- Minimum dense target 28 × 28. Allow rows to grow. Primary target at least 36 × 36.
  Group nearby actions near the content they affect. A destructive action is separate.
  Keep a 2 px focus ring with a 2 px offset against a known surface.
- One accent-filled suggestion per active view at most. Use text plus icon and color.
  Verified uses the success pair. Missing evidence and skipped tests use attention.
  Reserve red for failure, errors and destructive actions. Preserve core status names.
  Never color an ordinary uncovered requirement as a failure.
- Default to the system appearance. Offer Light, Dark and System in the secondary
  menu. Use the same semantic roles across themes. Decorative hairlines never carry
  meaning. Essential boundaries use the control bindings, including on hover.
- Move focus immediately. Hover transitions last 80 ms, pane changes 160 ms, reduced
  motion zero. Transitions must never gate input. Announce loading, copy success,
  error and changed result counts through the accessibility layer. Use names,
  roles and state for every result and an equivalent keyboard list for graph edges.
- Measure from input dispatch to first presented feedback frame with a monotonic
  clock. Every sampled interaction must be below 400 ms. For long work, display
  progress before that deadline. Record completion time separately and keep the
  previous result identifiable. Never present stale results as current.

## Keyboard and control

| Input | Effect |
| --- | --- |
| Ctrl+F / Ctrl+N / Ctrl+R | Focus search / start a draft / reload the current workspace |
| Tab / Shift+Tab | Traverse visible actions in reading order in both directions |
| Arrows / Enter | Move within a collection / activate the focused choice |
| Alt+Left / Esc | Restore the previous navigation state / close the uppermost temporary surface |
| Ctrl+Z / Ctrl+Shift+Z | Undo / redo the focused draft edit without rotating its ID |
| Ctrl+C | Copy selected text. Use an explicit action to copy a whole definition or link. |

On dismissal return focus to the invoker. Suppress global shortcuts during input
method composition. Avoid implicit copy on selection. A confirmation is justified
when closing would permanently lose a changed draft. Copy, filter, history and reload
do not need confirmation if the draft survives.

## Design references and local choices

Use [GNOME button guidance](https://developer.gnome.org/hig/patterns/controls/buttons.html)
and [KDE navigation guidance](https://develop.kde.org/hig/layout_and_nav/) for Linux
interaction. Adopt hierarchy and alignment from [Apple HIG](https://developer.apple.com/design/human-interface-guidelines/layout),
type rhythm and density from [Fluent](https://fluent2.microsoft.design/typography)
and [adaptive layout](https://fluent2.microsoft.design/layout), and the list-detail
and supporting pane patterns from [Material](https://developer.android.com/develop/ui/views/layout/canonical-layouts).
Use native focus and file dialogs. A glass effect would make evidence contrast depend
on the canvas, so the baseline uses opaque panels.
[WCAG text contrast](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum)
sets a design target of 4.5:1 for body text and 3:1 for large text. Test all current
text roles at 4.5:1. Essential controls and focus need 3:1. These references guide
design and do not establish formal certification.
