---
id: ADR-0008
status: accepted
date: 2026-12-12
supersedes: ADR-0006
---

# ADR-0008: Desktop Pilot Architecture

## Context
`HLR-0008` and `HLR-0009` add a desktop app to the Baseline 2 pilot. `ADR-0001`
and `ADR-0006` decision 2 chose `egui`, `eframe`, and `wgpu`, with one GUI
binary for Linux and Windows. The human changed this choice: the pilot targets
Linux x86_64 only and uses `gpui-kit`.

## Decision
1. Supersede only the GUI choices of `ADR-0006` decision 2 and of `ADR-0001`
   (the `tracewerk-gui` bullet). Every other decision of `ADR-0001` and
   `ADR-0006`, and all other ADRs, stay in force. The CLI is unchanged.
2. Add `implementation/crates/tracewerk-gui` as the binary `tracewerk-gui`. It
   is a thin client of `tracewerk-core` and holds a headless view model.
3. Pin `gpui-kit` 0.13.0 with `gpui-pre` `=0.3.16`. Add no other GUI toolkit.
4. Embed the Inter and JetBrains Mono fonts. Read no host fonts.
5. Take visual values from `specs/design/tokens.json`. It is authoritative for
   in-scope features only.
6. Ship one native Linux x86_64 executable. Windows and macOS are out of scope.

## Rejected Alternatives
- **Keep `egui` and `eframe`.** The human chose `gpui-kit`.
- **Webview or Electron.** `ADR-0001` already rejected both.

## Consequences
- `leitwerk fitness` also checks that `tracewerk-gui` has zero analysis code
  (`REQ-0043`) and that `tracewerk-core` has zero GUI dependencies.
- The view model is the test seam for component tests (`REQ-0044`).
- The two toolkit crates are exact pins. A version change needs a new ADR.
