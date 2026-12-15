---
id: ADR-0015
status: accepted
date: 2026-12-15
supersedes: ADR-0013
---

# ADR-0015: Content-Fitted Side Panes

## Context
The 400 logical pixel limit can cut off requirement titles and coverage badges
in the explorer. PR #212 added mouse resizing for both side panes. The product
owner confirmed the default and drag limits in issue #225.

## Decision
1. Supersede only decision 4 of `ADR-0013` (`REQ-0094`). Use logical pixels
   for fixed widths and gaps. Base percentage limits on the logical window width.
2. With no saved width, open the explorer at the width of the widest requirement
   tree row plus a margin, with a minimum of 280 logical pixels and a maximum of
   30 percent of the window width. Measure each row with its full title and
   coverage badge. End any title that does not fit with an ellipsis and keep its
   coverage badge fully visible.
3. Keep the inspector default width between 360 and 480 logical pixels.
4. Let the user drag each side pane with the mouse. Limit the dragged width
   to 280 logical pixels or more for the explorer and 360 or more for the
   inspector. Limit each to 45 percent of the window width. Save each dragged
   width across app restarts and apply the same limits when restoring it.
5. Center the dashboard and header controls within a grid of at most 1440.
   Limit the draft form to 720, prose to 72ch, and group gaps to 24. In the
   neighbor graph, limit the gap between the edges of the selected node and an
   immediate neighbor to 96.

## Rejected Alternatives
- **Cap the explorer at 400 logical pixels.** A wider window can fit more of the tree.
- **Limit mouse drags to the default ranges.** A user could drag only up to
  30 percent for the explorer and 480 logical pixels for the inspector.

## Consequences
- Check the default widths, title ellipsis, coverage badge visibility, drag limits,
  and restored widths against `REQ-0094`.
