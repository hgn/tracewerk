---
name: gpui-ui
description: >-
  Build or review Tracewerk desktop interactions in GPUI. Use for GUI tickets
  and visible UI changes. Skip CLI and core-only work.
---

# Tracewerk desktop pilot

## Before a change

1. Read the ticket's flow in `specs/spec.md` and ADR-0008. Use only the controls
   and data in scope. Open the relevant component in `specs/design/components/`
   and compare with its mockup. Use `specs/design/tokens.json` for measurements.
2. Check the pinned toolkit API in Cargo sources. The design pack contains
   sketches. Its sample IDs, states and extra views do not define product behavior.
3. Write a failing test for the changed interaction or the mapping from core data.
   Keep selection and navigation testable without a display.

## Implement

- Read analysis results from the core. Keep file scans off the UI thread.
  Selection changes should reuse the loaded graph.
- Prefer native `gpui-kit` widgets (`AppMenuBar`, `Toolbar`, `StatusBar`,
  `Tree`, `Tabs`, `GridLayout`, `DataTable`, `List`/`VirtualList`, `Setting`,
  `SankeyChart`) over custom `div()` reimplementations so large workspaces
  stay fast and accessible.
- Use one selected Tracewerk ID for the tree, graph and inspector. Derive their
  content from it. Route keyboard and pointer input through the same GPUI action.
- Use theme tokens, 28 px rows and the specified fonts. Pair each coverage glyph
  with color and text. Keep keyboard focus visible and distinct from selection.
- Draw graph links and nodes in the same coordinate system. Check that the node
  under the pointer is the node that receives the click after a resize.

## Verify the changed flow

Use the relevant steps supported by the ticket. Run automated tests first.
With a Linux display, open `tests/scenarios/small-startup-minimal/workspace`.

1. Check that the summary shows three of five covered. Find “Print a pickup label”
   and confirm the inspector shows its skipped test and source location.
2. Follow its parent, then go back. Check that all three views return to the
   same requirement. Search by its ID and confirm the same selection.
3. Select “Show a pickup deadline”. Check that the missing verification looks
   different from the skipped test. Try the changed action with the keyboard.
4. Resize the window once. Check legibility, focus and pointer targets.

Report the steps observed. If no display is available, mark the window check
as pending for the operator. A passing model test cannot verify the rendered view.

## Review

Check the ticket criteria and the normal flow above. Identify the exact step
and visible effect of a failure. In phase develop, keep cosmetic preferences and unusual
layouts as minor feedback. Avoid pixel comparisons and requests for future views.
