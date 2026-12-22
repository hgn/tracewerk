#!/usr/bin/env python3
"""Build the offline Tracewerk Linux x86_64 release archive, checksum, and licence notice."""

from __future__ import annotations

import argparse
import gzip
import hashlib
import io
import os
import re
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

TARGET = "x86_64-unknown-linux-gnu"
EXECUTABLES = ("tracewerk", "tracewerk-gui")
FONTS = (
    ("Inter", "Inter-OFL.txt"),
    ("JetBrains Mono", "JetBrainsMono-OFL.txt"),
)
SEPARATOR = "=" * 80
ARCHIVE_SUFFIX = ".tar.gz"
CHECKSUM_SUFFIX = ".sha256"
NOTICE_NAME = "THIRD-PARTY-LICENSES"
RUST_MIT_PLACEHOLDER = "Copyright (c) <year> <copyright holders>"
RUST_MIT_COPYRIGHT = "Copyright (c) The Rust Project contributors"

LICENCE_FILE_RE = re.compile(r"^(licen[cs]e|copying|unlicense)", re.IGNORECASE)
NOTICE_FILE_RE = re.compile(r"^(licen[cs]e|copying|unlicense|notice|copyright)", re.IGNORECASE)
NOT_CRATE_LICENCE = frozenset({"LICENSE-LUCIDE"})


class PackagingError(RuntimeError):
    """Expected packaging error reported cleanly to stderr."""


def _cargo_home() -> Path:
    return Path(os.environ.get("CARGO_HOME") or Path.home() / ".cargo").resolve()


def _normalize_license(expression: str, crate_name: str) -> str:
    expr = expression.strip()
    if not expr:
        raise PackagingError(f"missing licence expression for crate {crate_name}")
    if expr == "MIT/Apache-2.0":
        return "MIT OR Apache-2.0"
    return expr


def _run_cargo(workspace: Path, *args: str) -> str:
    result = subprocess.run(
        ["cargo", *args],
        cwd=workspace,
        env=os.environ,
        capture_output=True,
        text=True,
        check=False,
    )
    if result.returncode != 0:
        detail = result.stderr.strip() or result.stdout.strip() or "unknown cargo error"
        raise PackagingError(f"cargo {' '.join(args)} failed: {detail}")
    return result.stdout


def linked_crates(workspace: Path) -> list[tuple[str, str, str]]:
    """Return sorted unique (name, version, license) for linked non-project crates."""
    project_output = _run_cargo(
        workspace,
        "tree",
        "--offline",
        "--locked",
        "--workspace",
        "--depth",
        "0",
        "--prefix",
        "none",
        "--format",
        "{p}",
    )
    project_names = {
        line.split()[0] for line in project_output.splitlines() if line.strip()
    }

    tree_output = _run_cargo(
        workspace,
        "tree",
        "--offline",
        "--locked",
        "--target",
        TARGET,
        "-p",
        "tracewerk-cli",
        "-p",
        "tracewerk-gui",
        "-e",
        "normal,no-proc-macro",
        "--prefix",
        "none",
        "--format",
        "{p}|{l}",
    )

    found: dict[tuple[str, str], str] = {}
    for raw_line in tree_output.splitlines():
        line = raw_line.replace(" (*)", "").strip()
        if not line or "(proc-macro)" in line:
            continue
        if "|" not in line:
            raise PackagingError(f"unexpected cargo tree output line: {line!r}")
        pkg, lic = line.split("|", 1)
        fields = pkg.split()
        if len(fields) < 2:
            raise PackagingError(f"unexpected package field in cargo tree output: {pkg!r}")
        name = fields[0]
        version = fields[1].removeprefix("v")
        if name in project_names:
            continue
        normalized = _normalize_license(lic, name)
        key = (name, version)
        if key not in found:
            found[key] = normalized

    return [(name, version, lic) for (name, version), lic in sorted(found.items())]


def _find_crate_source(name: str, version: str, cargo_home: Path) -> Path:
    matches = sorted(cargo_home.glob(f"registry/src/*/{name}-{version}"))
    for candidate in matches:
        if candidate.is_dir():
            return candidate
    raise PackagingError(f"source directory not found in CARGO_HOME for crate {name} {version}")


def _read_text(path: Path) -> str:
    return path.read_text(encoding="utf-8", errors="replace").strip()


def crate_texts(name: str, version: str, cargo_home: Path, fallback_dir: Path) -> str:
    """Return combined licence/notice text for a linked crate, using fallback if needed."""
    source_dir = _find_crate_source(name, version, cargo_home)

    matching_files = sorted(
        (p for p in source_dir.iterdir() if p.is_file() and NOTICE_FILE_RE.match(p.name)),
        key=lambda p: p.name,
    )
    parts: list[str] = []
    has_licence_file = False

    for path in matching_files:
        text = _read_text(path)
        if not text:
            continue
        if path.name.upper() in NOT_CRATE_LICENCE:
            continue
        parts.append(text)
        if LICENCE_FILE_RE.match(path.name):
            has_licence_file = True

    licenses_subdir = source_dir / ".licenses"
    if licenses_subdir.is_dir():
        subdir_files = sorted(
            (p for p in licenses_subdir.iterdir() if p.is_file()),
            key=lambda p: p.name,
        )
        for path in subdir_files:
            text = _read_text(path)
            if not text:
                continue
            parts.append(text)
            has_licence_file = True

    if not has_licence_file:
        fallback = fallback_dir / f"{name}.txt"
        if not fallback.is_file():
            raise PackagingError(
                f"missing licence text for crate {name} {version} "
                f"(not in crate source and no fallback at {fallback})"
            )
        fallback_text = _read_text(fallback)
        if not fallback_text:
            raise PackagingError(
                f"empty fallback licence text for crate {name} {version}: {fallback}"
            )
        parts.append(fallback_text)

    combined = "\n\n".join(parts).strip()
    if not combined:
        raise PackagingError(f"empty licence text for crate {name} {version}")
    return combined


def _check_unused_fallbacks(fallback_dir: Path, linked_names: set[str]) -> None:
    if not fallback_dir.is_dir():
        return
    for entry in sorted(fallback_dir.iterdir(), key=lambda p: p.name):
        if entry.name.startswith("."):
            continue
        if not entry.is_file() or entry.suffix != ".txt":
            raise PackagingError(
                f"unexpected file in fallback licences directory: {entry.name}"
            )
        if entry.stem not in linked_names:
            raise PackagingError(
                f"unused fallback licence file for unlinked crate {entry.stem}"
            )


def _rust_std_license_text() -> str:
    result = subprocess.run(
        ["rustc", "--print", "sysroot"],
        capture_output=True,
        text=True,
        check=False,
    )
    if result.returncode != 0:
        detail = result.stderr.strip() or "rustc --print sysroot failed"
        raise PackagingError(detail)
    lic_dir = Path(result.stdout.strip()) / "share" / "doc" / "rust" / "licenses"
    mit_path = lic_dir / "MIT.txt"
    apache_path = lic_dir / "Apache-2.0.txt"
    if not mit_path.is_file() or not apache_path.is_file():
        raise PackagingError(f"Rust standard library licence files missing in {lic_dir}")
    mit_text = _read_text(mit_path).replace(RUST_MIT_PLACEHOLDER, RUST_MIT_COPYRIGHT)
    apache_text = _read_text(apache_path)
    if not mit_text or not apache_text:
        raise PackagingError(f"Rust standard library licence files empty in {lic_dir}")
    return f"{mit_text}\n\n{apache_text}"


def _escape_separator(text: str) -> str:
    return "\n".join(
        f"  {line}" if line == SEPARATOR else line for line in text.splitlines()
    )


def build_notice(
    crates: list[tuple[str, str, str]],
    cargo_home: Path,
    fallback_dir: Path,
    workspace: Path,
) -> str:
    """Build the deterministic THIRD-PARTY-LICENSES text."""
    linked_names = {name for name, _, _ in crates}
    _check_unused_fallbacks(fallback_dir, linked_names)

    entries: list[tuple[str, str | None, str, str]] = []
    for name, version, lic in crates:
        text = crate_texts(name, version, cargo_home, fallback_dir)
        entries.append((name, version, lic, text))

    fonts_dir = workspace / "crates" / "tracewerk-gui" / "assets" / "fonts"
    for font_name, filename in FONTS:
        font_lic = fonts_dir / filename
        if not font_lic.is_file():
            raise PackagingError(f"missing font licence file: {font_lic}")
        font_text = _read_text(font_lic)
        if not font_text:
            raise PackagingError(f"empty font licence file: {font_lic}")
        entries.append((font_name, None, "OFL-1.1", font_text))

    gpui_assets = [
        (name, version) for name, version, _ in crates if name == "gpui-kit-assets"
    ]
    if not gpui_assets:
        raise PackagingError("linked crate gpui-kit-assets not found for Lucide icons licence")
    lucide_path = _find_crate_source(*gpui_assets[0], cargo_home) / "LICENSE-LUCIDE"
    if not lucide_path.is_file():
        raise PackagingError(f"missing Lucide licence file: {lucide_path}")
    lucide_text = _read_text(lucide_path)
    if not lucide_text:
        raise PackagingError(f"empty Lucide licence file: {lucide_path}")
    entries.append(("Lucide icons", None, "ISC AND MIT", lucide_text))

    entries.append(
        ("Rust standard library", None, "MIT OR Apache-2.0", _rust_std_license_text())
    )

    entries.sort(key=lambda item: (item[0].encode("utf-8"), (item[1] or "").encode("utf-8")))

    chunks = [
        "Third-Party Software Licences for Tracewerk\n"
        "\n"
        "This file lists the linked third-party crates, the Rust standard library,\n"
        "and embedded third-party assets included in this release archive.\n"
    ]
    for name, version, lic, text in entries:
        lines = [SEPARATOR, f"Name: {name}"]
        if version is not None:
            lines.append(f"Version: {version}")
        lines.append(f"License: {lic}")
        lines.append("")
        lines.append(_escape_separator(text))
        chunks.append("\n".join(lines) + "\n")

    return "\n".join(chunks)


def _add_dir(tar: tarfile.TarFile, arcname: str) -> None:
    info = tarfile.TarInfo(name=arcname)
    info.type = tarfile.DIRTYPE
    info.mode = 0o755
    info.uid = 0
    info.gid = 0
    info.uname = ""
    info.gname = ""
    info.mtime = 0
    tar.addfile(info)


def _add_bytes(tar: tarfile.TarFile, arcname: str, data: bytes, mode: int) -> None:
    info = tarfile.TarInfo(name=arcname)
    info.type = tarfile.REGTYPE
    info.mode = mode
    info.uid = 0
    info.gid = 0
    info.uname = ""
    info.gname = ""
    info.mtime = 0
    info.size = len(data)
    tar.addfile(info, io.BytesIO(data))


def _read_required_bytes(path: Path, label: str) -> bytes:
    if not path.is_file():
        raise PackagingError(f"missing {label}: {path}")
    return path.read_bytes()


def _remove_if_exists(path: Path) -> None:
    if path.exists() or path.is_symlink():
        path.unlink()


def _parse_args(argv: list[str] | None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Package Tracewerk Linux x86_64 release archive, checksum, and notice."
    )
    parser.add_argument("--tag", required=True, help="Release tag, for example v0.1.0")
    parser.add_argument("--bin-dir", required=True, type=Path, help="Directory with executables")
    parser.add_argument("--out-dir", required=True, type=Path, help="Output directory")
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = _parse_args(argv)
    script_path = Path(__file__).resolve()
    workspace = script_path.parents[1]
    root = script_path.parents[2]
    fallback_dir = script_path.parent / "licences"
    cargo_home = _cargo_home()

    out_dir = args.out_dir
    out_dir.mkdir(parents=True, exist_ok=True)
    top = f"tracewerk-{args.tag}-{TARGET}"
    archive_name = f"{top}{ARCHIVE_SUFFIX}"
    checksum_name = f"{archive_name}{CHECKSUM_SUFFIX}"
    archive_path = out_dir / archive_name
    checksum_path = out_dir / checksum_name

    # Ensure no stale release archive remains if packaging fails.
    _remove_if_exists(archive_path)
    _remove_if_exists(checksum_path)

    try:
        bin_bytes = {
            name: _read_required_bytes(args.bin_dir / name, f"executable {name}")
            for name in EXECUTABLES
        }
        license_bytes = _read_required_bytes(root / "LICENSE", "root LICENSE")
        readme_bytes = _read_required_bytes(root / "README.md", "root README.md")
        fonts_dir = workspace / "crates" / "tracewerk-gui" / "assets" / "fonts"
        font_bytes = {
            filename: _read_required_bytes(fonts_dir / filename, f"font licence {filename}")
            for _, filename in FONTS
        }

        crates = linked_crates(workspace)
        notice_text = build_notice(crates, cargo_home, fallback_dir, workspace)
        notice_bytes = notice_text.encode("utf-8")

        with tempfile.TemporaryDirectory(dir=out_dir) as tmp_dir_name:
            tmp_dir = Path(tmp_dir_name)
            tmp_archive = tmp_dir / archive_name
            tmp_checksum = tmp_dir / checksum_name

            with tmp_archive.open("wb") as raw_fh:
                with gzip.GzipFile(filename="", mode="wb", fileobj=raw_fh, mtime=0) as gz_fh:
                    with tarfile.open(fileobj=gz_fh, mode="w") as tar:
                        _add_dir(tar, top)
                        _add_dir(tar, f"{top}/licenses")
                        for name in EXECUTABLES:
                            _add_bytes(tar, f"{top}/{name}", bin_bytes[name], 0o755)
                        _add_bytes(tar, f"{top}/LICENSE", license_bytes, 0o644)
                        _add_bytes(tar, f"{top}/README.md", readme_bytes, 0o644)
                        _add_bytes(tar, f"{top}/{NOTICE_NAME}", notice_bytes, 0o644)
                        for _, filename in FONTS:
                            _add_bytes(
                                tar, f"{top}/licenses/{filename}", font_bytes[filename], 0o644
                            )

            digest = hashlib.sha256(tmp_archive.read_bytes()).hexdigest()
            tmp_checksum.write_text(f"{digest}  {archive_name}\n", encoding="ascii")

            os.replace(tmp_archive, archive_path)
            os.replace(tmp_checksum, checksum_path)

        return 0
    except Exception as exc:
        _remove_if_exists(archive_path)
        _remove_if_exists(checksum_path)
        sys.stderr.write(f"ERROR: {exc}\n")
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
