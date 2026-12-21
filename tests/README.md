# Holdout Tests

Locked end-to-end acceptance tests isolated from main.

## Run

Each command in `manifest.yaml` runs from the holdout root:

    python3 tests/run.py <test name> [<test name> ...]

`run.py` exits with 0 only if at least one test ran and all tests passed. A skipped test does
not count as passed.

The tests take the release executable from the first of these:

1. `TRACEWERK_BIN`
2. `LEITWERK_ARTIFACT` (set by `leitwerk release check`)
3. `product/target/release/tracewerk`, next to the holdout root

## Baseline 5.3 coverage (REQ-0125 to REQ-0160)

CLI-observable requirements are tested in `testorigin.py` and `testqueries.py`.

Field names that `specs/spec.md` does not fix (the `new-id` request keys, the keys inside
query results) are not guessed: the tests use only the names the spec gives and search the
JSON for IDs, codes and paths.

### GUI-only requirements (no holdout test)
These are visible only in the desktop GUI rendering, an installed asset or a source inspection:
- REQ-0125, REQ-0126, REQ-0127: design states, 4K type and spacing, icon sources.
- REQ-0128, REQ-0129: work modes and dashboard overview.
- REQ-0132: category browser. The data is tested through the category query (REQ-0131).
- REQ-0134, REQ-0158: Trace lanes and refinement view. Their origin data is tested through
  the check JSON (REQ-0159).
- REQ-0137: editor launch.
- REQ-0144, REQ-0145, REQ-0152, REQ-0153: New ID modal behavior. REQ-0146, REQ-0149, REQ-0150,
  REQ-0151 and REQ-0154 are tested through `tracewerk new-id`.
- REQ-0155, REQ-0156: app logo and installed icons.
- REQ-0160, REQ-0108: origin icons, tooltips, contrast and icon sources. The CLI shows only
  the origin ids that feed the icon (tested under REQ-0159 and REQ-0160).

### Not tested here
- REQ-0142, REQ-0143: the Northline and Market Bell scenario data belongs to `tests/scenarios`.
- REQ-0147, REQ-0148: the evidence and batch request keys of `new-id` are not fixed by the spec.
- REQ-0157: withdrawn.
