---
id: ADR-0011
status: proposed
date: 2026-12-13
supersedes: none
---

# ADR-0011: Session-Only Drafts and Clipboard Transfer

## Context
`HLR-0010` and `HLR-0011` let a user generate an ID, prepare a requirement,
and revise a description in the desktop app. `ADR-0008` and `REQ-0042` keep
the app free of workspace writes. The user saves changes in their own editor.

## Decision
1. Keep every workspace file unchanged (`REQ-0042` stays in force). The app
   holds a draft in memory for the current session only. It saves no draft.
2. Transfer a draft only by the clipboard: Copy ID and Copy definition.
3. Add public entry points to `tracewerk-core`: ID generation (`REQ-0064`),
   rendering of a definition as Markdown or YAML (`REQ-0066`, `REQ-0067`),
   and impact (`REQ-0075`). They count as the public analysis entry points of
   `REQ-0043`. `tracewerk-gui` adds no extraction, rendering, or graph code.
4. Reach the clipboard through a small port trait in `tracewerk-gui`. The
   shipped adapter uses the toolkit clipboard. Tests use a fake port that can
   fail, so copy failure and Retry are testable (`REQ-0068`).
5. A revision stores the SHA-256 of its base: the normalized definition plus
   links and metadata. After Reload it is `missing`, `pending`, `applied`, or
   `stale`, checked in this order (`REQ-0076`..`REQ-0078`). Copy definition is
   blocked when the source changed, is missing, ambiguous, or unsupported.
   For a missing source, recover only plain title and description text until
   the source is restored and reconciled. The
   user refreshes and reconciles by hand. The app never rebases alone.
8. Copy link renders `TW:<ROLE>:<HEX16>` in the core for REF, ARCH, IMPL, and
   VER (`REQ-0096`). ID generation failure creates no draft (`REQ-0098`).
6. A NEW ID that equals a workspace ID or an open draft ID is regenerated before it is shown. The ID of a revision is never replaced.
7. Round trip tests write rendered text into a temporary source root outside
   the app workspace and run the core extractor on it.

## Rejected Alternatives
- **Write the draft into the workspace.** This breaks `REQ-0042` and the
  non-goal of in-place source changes.
- **Save drafts in a user data directory.** It adds a hidden state that is
  not tied to a workspace, and it needs a cleanup rule.
- **Render text inside `tracewerk-gui`.** It would duplicate grammar that
  only `tracewerk-core` may own (`REQ-0043`).

## Consequences
- A crash or exit loses all drafts. The UI says so when drafts exist.
- The core gains a render function. Its output must pass the extractor of
  `REQ-0001` and `REQ-0002` unchanged.
- Users merge a revision by hand in their own editor, then Reload.
