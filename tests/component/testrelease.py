"""Offline black-box tests of release packaging (REQ-0161, REQ-0162, REQ-0163)."""

import hashlib
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
TARGET = "x86_64-unknown-linux-gnu"
TAG = "v0.1.0"
TOP = f"tracewerk-{TAG}-{TARGET}"
ARCHIVE = f"{TOP}.tar.gz"
CHECKSUM = f"{ARCHIVE}.sha256"
NOTICE = "THIRD-PARTY-LICENSES"
EXECUTABLES = ("tracewerk", "tracewerk-gui")
FONTS = ("licenses/Inter-OFL.txt", "licenses/JetBrainsMono-OFL.txt")
FILES = {*EXECUTABLES, "LICENSE", "README.md", NOTICE, *FONTS}
ASSETS = ("Inter", "JetBrains Mono", "Lucide icons", "Rust standard library")
SEPARATOR = "=" * 80
LICENCE_FILE = re.compile(r"(un)?licen[cs]e|copying|copyright|notice", re.IGNORECASE)
PROBE = "tracewerk-unlinked-probe"


def cargo_home():
    return Path(os.environ.get("CARGO_HOME") or Path.home() / ".cargo").resolve()


def offline_env(**extra):
    dead = "http://127.0.0.1:9"
    return os.environ | {
        "CARGO_NET_OFFLINE": "true",
        "HTTP_PROXY": dead,
        "HTTPS_PROXY": dead,
        "http_proxy": dead,
        "https_proxy": dead,
        "LC_ALL": "C.UTF-8",
    } | extra


def compiled(name):
    """Return the built executable, or None."""
    override = os.environ.get("TRACEWERK_BIN") if name == "tracewerk" else None
    candidates = [Path(override)] if override else [
        REPO / "implementation/target" / profile / name for profile in ("release", "debug")
    ]
    return next((path.resolve() for path in candidates if path.is_file()), None)


def stand_ins(directory):
    """Write two distinct executables that are not mode 755 and hold non-text bytes."""
    directory.mkdir()
    for name in EXECUTABLES:
        path = directory / name
        path.write_bytes(f"#!/bin/sh\necho {name} 0.1.0\nexit 0\n".encode() + bytes(range(256)))
        path.chmod(0o700)
    return directory


def package(bin_dir, out_dir, repo=REPO, env=None):
    script = repo / "implementation/packaging/package.py"
    if not script.is_file():
        raise AssertionError(f"Packaging script missing: {script}")
    out_dir.mkdir(exist_ok=True)
    # -S hides site-packages: only the Python standard library is available.
    return subprocess.run(
        [sys.executable, "-S", "-B", str(script), "--tag", TAG,
         "--bin-dir", str(bin_dir), "--out-dir", str(out_dir)],
        cwd=out_dir,
        env=env or offline_env(),
        capture_output=True,
        timeout=600,
        check=False,
    )


def read_archive(path):
    """Return the member list and the bytes of each regular file."""
    with tarfile.open(path, "r:gz") as archive:
        members = archive.getmembers()
        contents = {m.name: archive.extractfile(m).read() for m in members if m.isfile()}
    return members, contents


def parse_notice(data):
    """Return (name, version, license, text) for each entry; reject a bad format."""
    lines = data.decode("utf-8").split("\n")
    starts = [index for index, line in enumerate(lines) if line == SEPARATOR]
    entries = []
    for start, end in zip(starts, [*starts[1:], len(lines)]):
        block = lines[start + 1:end]
        match = re.fullmatch(
            r"Name: (\S[^\n]*)\n(?:Version: (\S+)\n)?License: (\S[^\n]*)\n\n(.*)",
            "\n".join(block),
            re.DOTALL,
        )
        if match is None:
            raise AssertionError(f"Bad notice entry at line {start + 1}: {block[:5]!r}")
        name, version, expression, text = match.groups()
        if not text.strip():
            raise AssertionError(f"Empty licence text for {name}")
        entries.append((name, version, expression, text))
    return entries


def cargo(*args):
    result = subprocess.run(
        ["cargo", *args],
        cwd=REPO / "implementation",
        env=offline_env(),
        capture_output=True,
        text=True,
        timeout=600,
        check=False,
    )
    if result.returncode != 0:
        raise AssertionError(f"cargo {' '.join(args)} failed:\n{result.stderr}")
    return result.stdout


def linked_crates():
    """(name, version) of normal, non-proc-macro, non-project dependencies of both packages."""
    output = cargo(
        "tree", "--offline", "--locked", "--target", TARGET,
        "-p", "tracewerk-cli", "-p", "tracewerk-gui",
        "-e", "normal,no-proc-macro", "--prefix", "none", "--format", "{p}",
    )
    project = set(cargo(
        "tree", "--offline", "--locked", "--workspace", "--depth", "0",
        "--prefix", "none", "--format", "{p}",
    ).split("\n"))
    project_names = {line.split()[0] for line in project if line.strip()}
    crates = set()
    for line in output.split("\n"):
        fields = line.split()
        if len(fields) >= 2 and "(proc-macro)" not in line and fields[0] not in project_names:
            crates.add((fields[0], fields[1].removeprefix("v")))
    return crates


class PackagedRelease(unittest.TestCase):
    """One successful run on stand-in executables, shared by the read-only checks."""

    @classmethod
    def setUpClass(cls):
        temporary = tempfile.TemporaryDirectory(prefix="tracewerk-release-")
        cls.addClassCleanup(temporary.cleanup)
        cls.directory = Path(temporary.name)
        cls.bin_dir = stand_ins(cls.directory / "bin")
        cls.out_dir = cls.directory / "out"
        cls.result = package(cls.bin_dir, cls.out_dir)

    def setUp(self):
        self.assertEqual(
            self.result.returncode, 0,
            f"package.py failed\nstdout: {self.result.stdout!r}\nstderr: {self.result.stderr!r}",
        )


class ReleaseArchive(PackagedRelease):
    def test_output_directory_holds_archive_and_checksum(self):
        """REQ-0161 REQ-0162"""
        self.assertEqual({p.name for p in self.out_dir.iterdir()}, {ARCHIVE, CHECKSUM})

    def test_archive_has_one_directory_with_exactly_the_table_files(self):
        """REQ-0161"""
        members, contents = read_archive(self.out_dir / ARCHIVE)
        names = [member.name.rstrip("/") for member in members]
        self.assertEqual(len(names), len(set(names)), names)
        self.assertEqual({name.split("/")[0] for name in names}, {TOP})
        self.assertEqual(set(contents), {f"{TOP}/{name}" for name in FILES})
        for member in members:
            if not member.isfile():
                self.assertTrue(member.isdir(), member.name)
                self.assertIn(member.name.rstrip("/"), {TOP, f"{TOP}/licenses"})

    def test_executables_have_mode_755_and_equal_the_input_bytes(self):
        """REQ-0161"""
        members, contents = read_archive(self.out_dir / ARCHIVE)
        modes = {member.name: member.mode for member in members}
        for name in EXECUTABLES:
            with self.subTest(name=name):
                self.assertEqual(modes[f"{TOP}/{name}"], 0o755)
                self.assertEqual(contents[f"{TOP}/{name}"], (self.bin_dir / name).read_bytes())

    def test_licence_and_readme_files_have_content(self):
        """REQ-0161"""
        _, contents = read_archive(self.out_dir / ARCHIVE)
        self.assertTrue(contents[f"{TOP}/README.md"].strip())
        self.assertTrue(contents[f"{TOP}/LICENSE"].strip())
        for name in FONTS:
            with self.subTest(name=name):
                self.assertIn(b"SIL OPEN FONT LICENSE", contents[f"{TOP}/{name}"].upper())


class ReleaseChecksum(PackagedRelease):
    def verify(self, directory):
        return subprocess.run(
            ["sha256sum", "-c", CHECKSUM],
            cwd=directory, capture_output=True, timeout=60, check=False,
        )

    def test_checksum_file_is_one_sha256sum_line_without_directory(self):
        """REQ-0162"""
        digest = hashlib.sha256((self.out_dir / ARCHIVE).read_bytes()).hexdigest()
        line = (self.out_dir / CHECKSUM).read_bytes().decode("ascii")
        self.assertRegex(line, rf"\A{digest} [ *]{re.escape(ARCHIVE)}\n\Z")

    def test_sha256sum_accepts_intact_and_rejects_changed_archive(self):
        """REQ-0162"""
        with tempfile.TemporaryDirectory(dir=self.directory) as temporary:
            copy = Path(temporary)
            for name in (ARCHIVE, CHECKSUM):
                shutil.copyfile(self.out_dir / name, copy / name)
            intact = self.verify(copy)
            self.assertEqual(intact.returncode, 0, intact.stderr)
            data = bytearray((copy / ARCHIVE).read_bytes())
            data[len(data) // 2] ^= 0x01
            (copy / ARCHIVE).write_bytes(data)
            self.assertNotEqual(self.verify(copy).returncode, 0)


class LicenceNotice(PackagedRelease):
    def notice(self, out_dir=None):
        _, contents = read_archive((out_dir or self.out_dir) / ARCHIVE)
        return contents[f"{TOP}/{NOTICE}"]

    def test_entries_have_the_format_and_bytewise_order(self):
        """REQ-0163"""
        entries = parse_notice(self.notice())
        self.assertTrue(entries)
        keys = [(name.encode(), (version or "").encode()) for name, version, _, _ in entries]
        self.assertEqual(keys, sorted(keys))
        self.assertEqual(len(keys), len(set(keys)), "Duplicate notice entries")

    def test_every_linked_crate_is_listed_with_its_locked_version(self):
        """REQ-0163"""
        crates = linked_crates()
        self.assertTrue(crates)
        listed = {(name, version) for name, version, _, _ in parse_notice(self.notice())}
        self.assertEqual(sorted(crates - listed), [])

    def test_assets_and_rust_standard_library_are_listed(self):
        """REQ-0163"""
        entries = {name: expression for name, _, expression, _ in parse_notice(self.notice())}
        self.assertEqual([name for name in ASSETS if name not in entries], [])
        self.assertEqual(entries["Rust standard library"], "MIT OR Apache-2.0")

    def test_repeat_run_gives_a_byte_identical_notice(self):
        """REQ-0163"""
        again = self.directory / "again"
        result = package(self.bin_dir, again)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.notice(again), self.notice())


class PackagingFailures(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix="tracewerk-release-fail-")
        self.addCleanup(temporary.cleanup)
        self.directory = Path(temporary.name)
        self.bin_dir = stand_ins(self.directory / "bin")

    def assert_succeeds(self, **kwargs):
        result = package(self.bin_dir, self.directory / "control", **kwargs)
        self.assertEqual(result.returncode, 0, f"Control run failed: {result.stderr!r}")

    def assert_rejected(self, crate, **kwargs):
        out_dir = self.directory / "rejected"
        result = package(self.bin_dir, out_dir, **kwargs)
        self.assertNotEqual(result.returncode, 0, result.stdout)
        self.assertIn(crate.encode(), result.stderr)
        self.assertEqual([p.name for p in out_dir.rglob("*.tar.gz")], [])

    def removable_crate(self):
        """A linked registry crate with licence files and without a fallback text."""
        crates = linked_crates()
        names = [name for name, _ in crates]
        fallbacks = REPO / "implementation/packaging/licences"
        for name, version in sorted(crates):
            if names.count(name) != 1 or (fallbacks / f"{name}.txt").exists():
                continue
            for source in cargo_home().glob(f"registry/src/*/{name}-{version}"):
                if any(p.is_file() and LICENCE_FILE.match(p.name) for p in source.iterdir()):
                    return name, source
        self.fail("No linked registry crate with a licence file and without a fallback")

    def shadow_cargo_home(self, source):
        """CARGO_HOME of symlinks in which only the source of one crate is a real copy."""
        real = cargo_home()
        shadow = self.directory / "cargo-home"

        def mirror(origin, target, skip):
            target.mkdir()
            for entry in origin.iterdir():
                if entry.name != skip:
                    (target / entry.name).symlink_to(entry)

        index = source.parent
        mirror(real, shadow, "registry")
        mirror(real / "registry", shadow / "registry", "src")
        mirror(real / "registry/src", shadow / "registry/src", index.name)
        mirror(index, shadow / "registry/src" / index.name, source.name)
        copy = shadow / "registry/src" / index.name / source.name
        shutil.copytree(source, copy, symlinks=True)
        return shadow, copy

    def test_linked_crate_without_licence_text_is_rejected(self):
        """REQ-0163"""
        name, source = self.removable_crate()
        shadow, copy = self.shadow_cargo_home(source)
        env = offline_env(CARGO_HOME=str(shadow))
        self.assert_succeeds(env=env)
        for path in list(copy.rglob("*")):
            if LICENCE_FILE.match(path.name) and (path.is_symlink() or path.is_file()):
                path.unlink()
        self.assert_rejected(name, env=env)

    def test_fallback_file_for_unlinked_crate_is_rejected(self):
        """REQ-0163"""
        project = self.directory / "project"
        shutil.copytree(
            REPO, project, symlinks=True,
            ignore=shutil.ignore_patterns(".git", "target", "node_modules", "__pycache__"),
        )
        self.assert_succeeds(repo=project)
        fallbacks = project / "implementation/packaging/licences"
        fallbacks.mkdir(exist_ok=True)
        (fallbacks / f"{PROBE}.txt").write_text("Probe licence text.\n", encoding="utf-8")
        self.assert_rejected(PROBE, repo=project)


class VersionOutput(unittest.TestCase):
    def assert_version(self, binary, name):
        env = {k: v for k, v in os.environ.items() if k not in ("DISPLAY", "WAYLAND_DISPLAY")}
        result = subprocess.run(
            [str(binary), "--version"], env=env, capture_output=True, timeout=15, check=False,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout, f"{name} 0.1.0\n".encode())

    def test_cli_prints_the_version_of_the_tag(self):
        """REQ-0161"""
        binary = compiled("tracewerk")
        self.assertIsNotNone(binary, "tracewerk not built. Build it or set TRACEWERK_BIN")
        self.assert_version(binary, "tracewerk")

    def test_gui_prints_the_version_without_a_graphical_session(self):
        """REQ-0161"""
        binary = compiled("tracewerk-gui")
        if binary is None:
            self.skipTest("tracewerk-gui is not built in implementation/target")
        self.assert_version(binary, "tracewerk-gui")


if __name__ == "__main__":
    unittest.main()
