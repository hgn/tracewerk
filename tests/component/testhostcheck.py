"""Black-box tests of the host compatibility check of a release directory (REQ-0164, REQ-0165).

The tests link small ELF files against stub libraries, so that the real readelf reports
exact GLIBC symbol versions and needed libraries on every build host.
"""

import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
SCRIPT = REPO / "implementation/packaging/hostcheck.py"
EXECUTABLES = ("tracewerk", "tracewerk-gui")
OWN_LIBRARY = {"tracewerk": "libtwclistub.so.1", "tracewerk-gui": "libtwguistub.so.2"}


def compile_elf(work, output, source, *args):
    path = work / f"{output.name}.c"
    path.write_text(source, encoding="ascii")
    result = subprocess.run(
        ["cc", "-nostdlib", "-fPIC", str(path), "-o", str(output), *args],
        cwd=work, capture_output=True, text=True, timeout=60, check=False,
    )
    if result.returncode != 0:
        raise AssertionError(f"cc failed for {output.name}:\n{result.stderr}")


def build_executable(path, versions):
    """Link an ELF that needs GLIBC_<version> of libc.so.6 and one library of its own."""
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="tracewerk-elf-") as temporary:
        work = Path(temporary)
        symbols = ["glibc_" + version.replace(".", "_") for version in versions]
        (work / "libc.map").write_text(
            "".join(f"GLIBC_{version} {{ global: {symbol}; }};\n"
                    for version, symbol in zip(versions, symbols)),
            encoding="ascii",
        )
        libc = work / "libc.so.6"
        compile_elf(work, libc, "".join(f"void {s}(void) {{}}\n" for s in symbols),
                    "-shared", "-Wl,-soname,libc.so.6", "-Wl,--version-script=libc.map")
        own = work / OWN_LIBRARY[path.name]
        compile_elf(work, own, "void own_symbol(void) {}\n",
                    "-shared", f"-Wl,-soname,{own.name}")
        source = "".join(f"void {s}(void);\n" for s in [*symbols, "own_symbol"])
        calls = "".join(f"{s}(); " for s in [*symbols, "own_symbol"])
        compile_elf(work, path, f"{source}void _start(void) {{ {calls}}}\n",
                    "-pie", "-Wl,--no-as-needed", str(libc), str(own))
    path.chmod(0o755)


class HostCheck(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix="tracewerk-hostcheck-")
        self.addCleanup(temporary.cleanup)
        self.directory = Path(temporary.name)
        self.release = self.directory / "tracewerk-v0.1.0-x86_64-unknown-linux-gnu"
        self.release.mkdir()

    def build(self, cli=("2.2.5", "2.34"), gui=("2.17", "2.36")):
        for name, versions in zip(EXECUTABLES, (cli, gui)):
            if versions:
                build_executable(self.release / name, versions)

    def check(self, env=None):
        self.assertTrue(SCRIPT.is_file(), f"Host check script missing: {SCRIPT}")
        # -S hides site-packages: only the Python standard library is available.
        result = subprocess.run(
            [sys.executable, "-S", "-B", str(SCRIPT), str(self.release)],
            cwd=self.directory,
            env=env or os.environ | {"LC_ALL": "C"},
            capture_output=True, text=True, timeout=60, check=False,
        )
        self.assertNotIn("Traceback", result.stderr)
        return result

    def assert_version(self, version, output):
        pattern = rf"(?<![\d.]){re.escape(version)}(?!\.?\d)"
        self.assertRegex(output, pattern)

    def assert_passes(self):
        result = self.check()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        return result

    def assert_fails(self, *mentions, env=None):
        result = self.check(env)
        self.assertGreater(result.returncode, 0, result.stdout + result.stderr)
        output = result.stdout + result.stderr
        for text in mentions:
            self.assertIn(text, output)
        return output

    def test_reports_highest_version_and_libraries_of_both_executables(self):
        """REQ-0164"""
        self.build()
        output = self.assert_passes().stdout
        for name in EXECUTABLES:
            self.assertIn(name, output)
            self.assertIn(OWN_LIBRARY[name], output)
        self.assertIn("libc.so.6", output)
        self.assert_version("2.34", output)
        self.assert_version("2.36", output)

    def test_accepts_the_unpacked_release_directory(self):
        """REQ-0164 REQ-0165"""
        self.build()
        for name in ("LICENSE", "README.md", "THIRD-PARTY-LICENSES",
                     "licenses/Inter-OFL.txt", "licenses/JetBrainsMono-OFL.txt"):
            path = self.release / name
            path.parent.mkdir(exist_ok=True)
            path.write_text(f"{name}\n", encoding="ascii")
        self.assert_passes()

    def test_accepts_glibc_2_39_and_compares_versions_as_numbers(self):
        """REQ-0164"""
        # As text, 2.4 is after 2.39. As a version, it is older.
        self.build(cli=("2.4", "2.39"), gui=("2.39",))
        self.assert_version("2.39", self.assert_passes().stdout)

    def test_output_is_deterministic(self):
        """REQ-0164"""
        self.build()
        first, second = self.assert_passes(), self.assert_passes()
        self.assertEqual((first.stdout, first.stderr), (second.stdout, second.stderr))

    def test_rejects_a_cli_that_needs_a_newer_glibc(self):
        """REQ-0164"""
        self.build(cli=("2.34", "2.40"))
        output = self.assert_fails("tracewerk")
        self.assert_version("2.40", output)

    def test_rejects_a_desktop_app_that_needs_a_newer_glibc(self):
        """REQ-0164"""
        self.build(gui=("2.34", "2.41"))
        output = self.assert_fails("tracewerk-gui")
        self.assert_version("2.41", output)

    def test_rejects_a_missing_cli(self):
        """REQ-0164"""
        self.build(cli=None)
        self.assert_fails("tracewerk")

    def test_rejects_a_missing_desktop_app(self):
        """REQ-0164"""
        self.build(gui=None)
        self.assert_fails("tracewerk-gui")

    def test_rejects_an_empty_release_directory(self):
        """REQ-0164"""
        self.assert_fails("tracewerk")

    def test_rejects_a_file_that_readelf_cannot_inspect(self):
        """REQ-0164"""
        self.build(gui=None)
        (self.release / "tracewerk-gui").write_text("not an ELF file\n", encoding="ascii")
        self.assert_fails("tracewerk-gui")

    def test_rejects_a_host_without_readelf(self):
        """REQ-0164"""
        self.build()
        empty = self.directory / "empty-path"
        empty.mkdir()
        self.assert_fails("readelf", env=os.environ | {"PATH": str(empty), "LC_ALL": "C"})


if __name__ == "__main__":
    unittest.main()
