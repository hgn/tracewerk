---
id: ADR-0014
status: accepted
date: 2026-12-14
supersedes: null
---

# ADR-0014: Headless workspace queries

## Context
ADR-0001 puts analysis in the core. ADR-0008 gives the GUI a headless view model.
The new desktop views need the same answers as a CLI user and a future MCP client.

## Decision
Put category trees, trace paths, repair guidance, evidence locations, matrix rows,
owner and last change in the public tracewerk-core facade. Expose every query through
tracewerk-cli with JSON output. Both clients read the same result types. Keep filters
that change query results, counts and roll-ups in the core. The GUI owns presentation,
focus, navigation, editor launch and clipboard actions. A future MCP server can call
the facade directly. Baseline 4 ships the CLI interface and desktop views.

## Rejected Alternatives
- Compute paths and repairs in the GUI. A CLI caller would need a second implementation.
- Start the GUI to serve queries. This requires a display for headless tests.

## Consequences
- Component tests compare CLI JSON with the public core result for each query on Linux.
- The GUI uses zero private core items and computes zero domain results.
- Source metadata and generated evidence remain available without Git or a network call.
