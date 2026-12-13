---
id: ADR-0012
status: proposed
date: 2026-12-13
supersedes: none
---

# ADR-0012: Dashboard, Task Navigation, and Keyboard Map

## Context
`HLR-0012` adds a dashboard start view, task choice, resume, and a keyboard
map. `HLR-0009` already defines selection and selection history (`REQ-0060`).

## Decision
1. The dashboard is the start view. Its counts are the check summary and
   `verification_state` counts of `tracewerk-core` (`REQ-0079`). A category
   drilldown lists the requirements of one category (`REQ-0080`). With no
   workspace, the dashboard shows only Open and New ID (`REQ-0081`).
2. A task is one of: Explore requirements, Prepare a requirement, Revise a
   requirement, Review failed requirements (`REQ-0082`).
3. A task context holds the task, selection, search text, selection history,
   the open draft with its undo history, and the tree scroll position. Resume
   restores it. It ends with the session (`REQ-0083`).
4. Every selection change reveals the selected tree row (`REQ-0084`).
5. Keys: Ctrl+O Open Workspace, Ctrl+Q Quit, Ctrl+N New ID, Ctrl+F search,
   Ctrl+R Reload, Alt+Left Back, Ctrl+Z undo, Ctrl+Shift+Z redo (`REQ-0072`,
   `REQ-0085`, `REQ-0113`). Tab, Shift+Tab, Enter, and Esc follow one fixed
   order (`REQ-0086`). Esc closes menus or dialogs and never discards a draft.
6. The model is headless. Input maps to model commands, so each key and
   button gives the same state. An injected monotonic clock measures
   feedback time (`REQ-0087`, `REQ-0088`).
7. Operations that run longer than 100 ms show progress. The first presented
   feedback frame comes strictly less than 400 ms after dispatch, slow
   commands included (`REQ-0088`). Only visible, enabled controls take part in
   the Tab order. Each view has one primary action, and the header holds
   Dashboard, Search, New ID, and Reload (`REQ-0103`, `REQ-0104`).
8. The window includes a standard top menu bar (`Tracewerk`, `File`, `Edit`,
   `Help`) via `gpui-kit` `AppMenuBar` (`REQ-0113`), a session-only `Settings`
   view via `gpui-kit` `Setting` (`REQ-0114`), a dashboard `SankeyChart` flow
   from `tracewerk-core` (`REQ-0115`), and native `gpui-kit` widgets with 0
   extra toolkit crates (`REQ-0116`).

## Rejected Alternatives
- **Modal dialog sequence per task.** It hides the tree and slows normal use.
- **Persist the task context on disk.** It writes outside the workspace and
  keeps hidden state.

## Consequences
- Back keeps its meaning from `REQ-0060`; Alt+Left is a second trigger.
- Tests run through the model API with no rendering (`REQ-0044` seam).
- A new shortcut needs a new requirement and an update of this map.
