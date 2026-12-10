#!/usr/bin/env python3

import argparse
import decimal
import json
import os
import re
import shutil
import subprocess
import tempfile
import tomllib
from pathlib import Path


def relative_path(value):
    path = Path(value)
    if path == Path(".") or path.is_absolute() or ".." in path.parts:
        raise ValueError(f"expected a relative file path, got {value!r}")
    return path


def read_checks(path):
    with path.open("rb") as manifest:
        checks = tomllib.load(manifest).get("checks")
    if not isinstance(checks, list) or not checks:
        raise ValueError("scenario.toml must contain at least one [[checks]] entry")
    for check in checks:
        if not isinstance(check, dict):
            raise ValueError("each check must be a table")
        name = check.get("name")
        if not isinstance(name, str) or not name.strip():
            raise ValueError("each check needs a name")
        args = check.get("args")
        if not isinstance(args, list) or not args or not all(isinstance(arg, str) for arg in args):
            raise ValueError(f"{name}: args must be a non-empty list of strings")
        exit_code = check.get("exit_code")
        if type(exit_code) is not int or exit_code not in (0, 1, 2):
            raise ValueError(f"{name}: exit_code must be 0, 1, or 2")
        req_ids = check.get("req_ids")
        if not isinstance(req_ids, list) or not req_ids or not all(
            isinstance(req_id, str) and re.fullmatch(r"REQ-[0-9]{4}", req_id) for req_id in req_ids
        ):
            raise ValueError(f"{name}: req_ids must be a non-empty list of REQ IDs")
        reports = check.get("reports", {})
        if not isinstance(reports, dict) or not all(
            isinstance(file, str) for file in reports.values()
        ):
            raise ValueError(f"{name}: reports must map output paths to expected paths")
        check["reports"] = {
            relative_path(output): relative_path(expected) for output, expected in reports.items()
        }
    return checks


def reject_duplicate_keys(pairs, workspace_path):
    result = {}
    for key, value in pairs:
        key = key.replace(workspace_path, "<workspace>")
        if key in result:
            raise ValueError(f"duplicate key {key!r}")
        result[key] = value
    return result


def normalize_report(value, workspace_path):
    if isinstance(value, str):
        return value.replace(workspace_path, "<workspace>")
    if isinstance(value, list):
        return [normalize_report(item, workspace_path) for item in value]
    if isinstance(value, dict):
        return {key: normalize_report(item, workspace_path) for key, item in value.items()}
    return value


def read_json(path, report, workspace_path):
    try:
        value = json.loads(
            path.read_text(encoding="utf-8"),
            object_pairs_hook=lambda pairs: reject_duplicate_keys(pairs, workspace_path),
            parse_float=decimal.Decimal,
        )
    except decimal.InvalidOperation as error:
        raise ValueError(f"{report}: JSON number is out of range") from error
    except ValueError as error:
        raise ValueError(f"{report}: {error}") from error
    return normalize_report(value, workspace_path)


def json_difference(actual, expected, location="$"):
    if isinstance(actual, dict) and isinstance(expected, dict):
        if actual.keys() != expected.keys():
            return f"{location} has different object keys"
        for key in sorted(expected):
            difference = json_difference(actual[key], expected[key], f"{location}.{key}")
            if difference:
                return difference
    elif isinstance(actual, list) and isinstance(expected, list):
        if len(actual) != len(expected):
            return f"{location} has {len(actual)} items, expected {len(expected)}"
        for index, (actual_item, expected_item) in enumerate(zip(actual, expected)):
            difference = json_difference(actual_item, expected_item, f"{location}[{index}]")
            if difference:
                return difference
    elif actual != expected or isinstance(actual, bool) != isinstance(expected, bool):
        return f"{location} is {actual!r}, expected {expected!r}"
    return None


def normalize_diagnostic(detail, workspace_path):
    for spelling in (workspace_path, repr(workspace_path)[1:-1], json.dumps(workspace_path)[1:-1]):
        detail = detail.replace(spelling, "<workspace>")
    return detail


def run_check(binary, check, workspace, expected_dir):
    workspace_path = str(workspace)
    for output in check["reports"]:
        if (workspace / output).exists():
            raise ValueError(f"output path already exists: {output}")

    result = subprocess.run(
        [binary, *check["args"]],
        cwd=workspace,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        check=False,
    )
    if result.returncode != check["exit_code"]:
        stderr = result.stderr.strip().splitlines()
        detail = f" ({normalize_diagnostic(stderr[0], workspace_path)})" if stderr else ""
        raise ValueError(f"exit {result.returncode}, expected {check['exit_code']}{detail}")

    for output, reference in check["reports"].items():
        if not (workspace / output).is_file():
            raise ValueError(f"missing JSON report {output}")
        actual = read_json(workspace / output, output, workspace_path)
        expected = read_json(expected_dir / reference, f"expected/{reference}", workspace_path)
        difference = json_difference(actual, expected)
        if difference:
            raise ValueError(f"{output} differs from expected/{reference}: {difference}")


def run_scenario(binary, scenario, workspace):
    checks = read_checks(scenario / "scenario.toml")
    shutil.copytree(scenario / "workspace", workspace)
    for check in checks:
        try:
            run_check(binary, check, workspace, scenario / "expected")
        except OSError as error:
            detail = normalize_diagnostic(str(error), str(workspace))
            raise ValueError(f"{check['name']}: {detail}") from error
        except ValueError as error:
            raise ValueError(f"{check['name']}: {error}") from error
    return len(checks)


def main():
    parser = argparse.ArgumentParser(description="Run Tracewerk workspace scenarios.")
    parser.add_argument("scenario", nargs="?", help="scenario directory name (default: all)")
    args = parser.parse_args()
    root = Path(__file__).resolve().parent
    scenarios = sorted(path.parent for path in root.glob("*/scenario.toml") if path.is_file())
    if args.scenario:
        scenarios = [scenario for scenario in scenarios if scenario.name == args.scenario]
    if not scenarios:
        parser.error("no matching scenario.toml files")

    configured_binary = os.environ.get("TRACEWERK_BIN")
    if not configured_binary:
        parser.error("set TRACEWERK_BIN to the Tracewerk executable")
    binary = shutil.which(configured_binary)
    if not binary:
        parser.error(f"TRACEWERK_BIN is not executable: {configured_binary}")
    binary = str(Path(binary).absolute())

    failed = False
    for scenario in scenarios:
        workspace = None
        try:
            with tempfile.TemporaryDirectory(prefix="tracewerk-scenario-") as directory:
                workspace = Path(directory).resolve() / "workspace"
                count = run_scenario(binary, scenario, workspace)
        except (OSError, ValueError) as error:
            detail = str(error)
            if isinstance(error, OSError) and workspace is not None:
                detail = normalize_diagnostic(detail, str(workspace))
            detail = " ".join(detail.splitlines())
            print(f"{scenario.name}: FAIL ({detail})")
            failed = True
        else:
            print(f"{scenario.name}: PASS ({count} checks)")
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
