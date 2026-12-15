#!/usr/bin/env python3
"""Unit test step: one run that leaves coverage, JUnit and metrics for the PR report.

Falls back to plain `cargo test` when cargo-llvm-cov or cargo-nextest is missing, so local
role runs keep working without the quality tools.
"""

import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MANIFEST = ROOT / "implementation" / "Cargo.toml"
OUT_DIR = ROOT / "implementation" / "coverage"
BIN_NAME = "tracewerk"


def say(message):
    print(f"ci-test: {message}", file=sys.stderr)


def target_dir():
    env = os.environ.get("CARGO_TARGET_DIR")
    if not env:
        return ROOT / "implementation" / "target"
    path = Path(env)
    return path if path.is_absolute() else ROOT / path


def tool_available(subcommand):
    if shutil.which("cargo") is None:
        return False
    probe = subprocess.run(
        ["cargo", subcommand, "--version"], capture_output=True, check=False
    )
    return probe.returncode == 0


def count_packages(lock_text):
    """Count crates.io packages in a Cargo.lock; returns a set of 'name version' strings."""
    packages = set()
    name = version = None
    for line in lock_text.splitlines():
        if line.startswith("[[package]]"):
            name = version = None
        elif line.startswith('name = "'):
            name = line.split('"')[1]
        elif line.startswith('version = "'):
            version = line.split('"')[1]
        elif line.startswith('source = "') and "registry+" in line and name and version:
            packages.add(f"{name} {version}")
    return packages


def git_show_lock():
    """Cargo.lock of the merge base with origin/main, or None when git cannot tell."""
    env = {**os.environ, "LC_ALL": "C"}
    base = subprocess.run(
        ["git", "-C", str(ROOT), "merge-base", "HEAD", "origin/main"],
        capture_output=True, text=True, check=False, env=env,
    )
    if base.returncode != 0:
        return None
    shown = subprocess.run(
        ["git", "-C", str(ROOT), "show", f"{base.stdout.strip()}:implementation/Cargo.lock"],
        capture_output=True, text=True, check=False, env=env,
    )
    return shown.stdout if shown.returncode == 0 else None


def write_metrics(target):
    metrics = []
    binary = target / "release" / BIN_NAME
    if binary.is_file():
        metrics.append(
            {"name": "release binary size", "value": binary.stat().st_size / 1024, "unit": "KiB"}
        )
    lock = ROOT / "implementation" / "Cargo.lock"
    if lock.is_file():
        current = count_packages(lock.read_text(encoding="utf-8"))
        metrics.append({"name": "crates.io packages", "value": len(current), "unit": ""})
        old_text = git_show_lock()
        if old_text is not None:
            added = current - count_packages(old_text)
            metrics.append({"name": "new packages vs main", "value": len(added), "unit": ""})
    (OUT_DIR / "metrics.json").write_text(json.dumps(metrics, indent=2) + "\n", encoding="utf-8")


def find_junit(target):
    # cargo-llvm-cov builds into its own target subdirectory.
    for base in (target / "llvm-cov-target", target):
        candidate = base / "nextest" / "ci" / "junit.xml"
        if candidate.is_file():
            return candidate
    return None


def main() -> int:
    manifest = str(MANIFEST)
    if not (tool_available("llvm-cov") and tool_available("nextest")):
        say("cargo-llvm-cov or cargo-nextest missing, running plain cargo test (no report files)")
        return subprocess.run(
            ["cargo", "test", "--manifest-path", manifest, "--workspace", "-q"], check=False
        ).returncode

    shutil.rmtree(OUT_DIR, ignore_errors=True)
    OUT_DIR.mkdir(parents=True)
    target = target_dir()
    stale = find_junit(target)
    if stale is not None:
        stale.unlink()
    result = subprocess.run(
        [
            "cargo", "llvm-cov", "nextest", "--manifest-path", manifest, "--workspace",
            "--all-features", "--profile", "ci", "--no-fail-fast", "--lcov",
            "--output-path", str(OUT_DIR / "lcov.info"),
        ],
        check=False,
    )
    junit = find_junit(target)
    if junit is not None:
        shutil.copyfile(junit, OUT_DIR / "junit.xml")
    else:
        say("nextest wrote no junit.xml")
    write_metrics(target)
    return result.returncode


if __name__ == "__main__":
    raise SystemExit(main())
