# Tracewerk scenarios

A scenario is a small, fictive workspace with requirements, source files, and a
JUnit report. Each scenario is both an end-to-end regression test and an example
of how a team can use Tracewerk.

## Run a scenario

Use Python 3.12 or later and set `TRACEWERK_BIN` to a Tracewerk executable. From
the repository root, run one scenario by directory name.

```sh
TRACEWERK_BIN=/path/to/tracewerk python3 tests/scenarios/run-scenarios.py small-startup-minimal
```

Omit the name to run all scenarios. The runner uses a temporary copy of each
workspace and prints one result line per scenario. Any mismatch makes the runner
exit with a non-zero code. The checked-in JUnit reports let you run the scenarios
with the Python standard library alone.

## Add a scenario

1. Make a directory in `tests/scenarios/`. Write a `README.md` about the company,
   how its team works, where the workspace files live, and what the reports show.
2. Put the manifest, requirements, source files, pytest tests, and JUnit report
   under `workspace/`. Keep the workspace free of Git history.
3. Use the contracts in [the specification](../../specs/spec.md) to write the
   expected JSON reports under `expected/`.
4. Add a `scenario.toml` with one `[[checks]]` entry per command. Give each check
   a `name`, an `args` list starting with the Tracewerk subcommand, the expected
   `exit_code`, and the `req_ids` it verifies. In `reports`, map each generated
   JSON path relative to the workspace to its reference path relative to
   `expected/`. Use a fresh output path for each report.

The runner discovers directories that contain `scenario.toml`. JSON comparison
checks the fields, values, and array order. Whitespace and object key order can
differ.
