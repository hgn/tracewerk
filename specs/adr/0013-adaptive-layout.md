---
id: ADR-0013
status: proposed
date: 2026-12-13
supersedes: none
---

# ADR-0013: Adaptive Layout, Resolutions, and Contrast

## Context
`HLR-0012` requires keyboard and pointer use at all listed desktop sizes.
`ADR-0008` decision 5 takes visual values from `specs/design/tokens.json`.
The operator provides `specs/design/baseline-3/README.md` and `tokens.json` as
a semantic extension of that file for themes, contrast, and layout limits.

## Decision
1. Compute the layout from the logical window size by a pure function in
   `tracewerk-gui`. Logical size = physical size / scale factor.
2. Supported logical sizes: 960x500 client (minimum desktop 1024x600),
   1280x720, 1366x768, 1920x1080, 2560x1440, and physical 3840x2160 at 100,
   125, 150, and 200 percent (3840x2160, 3072x1728, 2560x1440, 1920x1080)
   (`REQ-0090`).
3. Mode by logical width: compact below 1080 (1 pane), 2 panes from 1080 to
   1279, 3 panes from 1280, wide from 1920 (`REQ-0093`).
4. Limits: dashboard centered, at most 1440; form at most 720; prose at most
   72ch; group gaps at most 24; explorer 280 to 400; inspector 360 to 480;
   graph neighbor edge gap at most 96 (`REQ-0094`).
5. No clipping and no horizontal shell scroll. A resize keeps focus,
   selection, search, and drafts (`REQ-0091`, `REQ-0092`).
6. Light and dark themes use the tokens of the baseline 3 extension. Text has
   at least 4.5:1 contrast. Large text and UI parts have at least 3:1
   (`REQ-0089`). The base `tokens.json` stays authoritative where the
   extension is silent.
7. Add no toolkit and no network. Fonts follow `ADR-0009`, with only the
   weights Regular 400 and Semibold 600 (`REQ-0106`). Use one icon family,
   respect reduced motion, and bind all values to tokens (`REQ-0105`,
   `REQ-0107`, `REQ-0108`).
8. Check real 4K at 100, 125, 150, and 200 percent, centering within 1 px, and
   exact node hit-testing (`REQ-0109`..`REQ-0111`).

## Rejected Alternatives
- **Fixed window size.** It fails at 960x500 and at scale 200 percent.
- **Scale by pixel zoom.** It blurs text and breaks the 72ch limit.

## Consequences
- The layout function is testable with no window (`REQ-0090`..`REQ-0094`).
- A manual run on the release executable covers real clipping (`REQ-0091`).
- A new size or limit needs a new requirement and an update of this ADR.
