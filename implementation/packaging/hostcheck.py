#!/usr/bin/env python3
"""Check an unpacked Tracewerk release directory for host GLIBC compatibility."""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
from pathlib import Path

EXECUTABLES = ("tracewerk", "tracewerk-gui")
MAX_GLIBC = (2, 39)

GLIBC_RE = re.compile(r"Name:\s+GLIBC_(\d+(?:\.\d+)*)")
NEEDED_RE = re.compile(r"\(NEEDED\).*\[(.+?)\]")


def _format_version(version: tuple[int, ...]) -> str:
    return ".".join(str(part) for part in version)


def inspect(path: Path) -> tuple[tuple[int, ...] | None, list[str]]:
    """Run readelf on path and return (highest_glibc_version, needed_libraries)."""
    env = os.environ | {"LC_ALL": "C"}
    result = subprocess.run(
        ["readelf", "-W", "-V", "-d", "--", str(path)],
        env=env,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        check=False,
    )
    if result.returncode != 0:
        detail = (
            result.stderr.strip()
            or result.stdout.strip()
            or f"exit code {result.returncode}"
        )
        raise RuntimeError(f"readelf failed: {detail}")

    versions = [
        tuple(int(part) for part in match.split("."))
        for match in GLIBC_RE.findall(result.stdout)
    ]
    highest = max(versions) if versions else None
    libraries = NEEDED_RE.findall(result.stdout)
    return highest, libraries


def _print_report(
    name: str,
    highest: tuple[int, ...] | None,
    libraries: list[str],
) -> None:
    version_text = _format_version(highest) if highest is not None else "none"
    print(f"{name}:")
    print(f"  highest GLIBC: {version_text}")
    print("  needed libraries:")
    if libraries:
        for library in libraries:
            print(f"    {library}")
    else:
        print("    (none)")


def _parse_args(argv: list[str] | None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Check GLIBC symbol versions and needed libraries of an unpacked release directory."
    )
    parser.add_argument(
        "release_dir",
        type=Path,
        help="Path to the unpacked release directory",
    )
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = _parse_args(argv)
    if not args.release_dir.is_dir():
        sys.stderr.write(f"ERROR: release directory not found: {args.release_dir}\n")
        return 1

    failed = False
    max_text = _format_version(MAX_GLIBC)

    for name in EXECUTABLES:
        path = args.release_dir / name
        if not path.is_file():
            sys.stderr.write(f"ERROR: {name}: missing executable ({path})\n")
            failed = True
            continue

        try:
            highest, libraries = inspect(path)
        except OSError as exc:
            sys.stderr.write(f"ERROR: {name}: cannot run readelf: {exc}\n")
            failed = True
            continue
        except RuntimeError as exc:
            sys.stderr.write(f"ERROR: {name}: {exc}\n")
            failed = True
            continue

        _print_report(name, highest, libraries)

        if highest is not None and highest > MAX_GLIBC:
            sys.stderr.write(
                f"ERROR: {name}: requires GLIBC {_format_version(highest)}, "
                f"exceeds maximum {max_text}\n"
            )
            failed = True

    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
