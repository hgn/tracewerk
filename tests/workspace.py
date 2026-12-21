import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest


PARENT = "A000000000000001"
CHILD = "A000000000000002"
OTHER = "A000000000000003"
SOURCES = {
    "markdown": ("docs", "*.md"),
    "yaml": ("requirements", "*.yaml"),
    "text": ("src", "*.txt"),
    "junit": ("results", "*.xml"),
}


def release_binary():
    configured = os.environ.get('TRACEWERK_BIN') or os.environ.get('LEITWERK_ARTIFACT')
    default = Path(__file__).resolve().parents[2] / "product/target/release/tracewerk"
    return Path(configured or default).resolve()


def put(root, name, content):
    path = root / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(content if isinstance(content, bytes) else content.encode())
    return path


def manifest(root, *kinds, settings=""):
    parts = [settings]
    for kind in kinds:
        directory, pattern = SOURCES[kind]
        (root / directory).mkdir(parents=True, exist_ok=True)
        parts.append(
            f'[[sources]]\nname = "{kind}"\nkind = "{kind}"\nroot = "{directory}"\n'
            f'include = ["{pattern}"]\nexclude = ["ignored-*"]\n'
        )
    put(root, "tracewerk.toml", "\n".join(parts))


def suite(requirement, outcome=""):
    return (
        f'<testsuite><testcase classname="Release" name="TW_VER_{requirement}">'
        f'{outcome}</testcase></testsuite>\n'
    )


def covered_workspace(root):
    manifest(root, *SOURCES)
    put(root, "requirements/system.yaml",
        f'requirements:\n  - id: "{PARENT}"\n    title: System\n')
    put(root, "docs/recovery.md",
        f'# TW:DEF:{CHILD} Recovery\nnote: Local check\nattr.team: tools\n'
        f'Restore the last revision.\nTW:REF:{PARENT}\n')
    put(root, "src/recover.txt", f'TW:ARCH:{PARENT}\nTW:IMPL:{CHILD}\nTW:VER:{CHILD}\n')
    put(root, "results/pass.xml", suite(CHILD))


class Workspace(unittest.TestCase):
    longMessage = False

    def setUp(self):
        self.binary = release_binary()
        self.assertTrue(self.binary.is_file() and os.access(self.binary, os.X_OK),
                        "Release executable unavailable at " + str(self.binary))
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)

    def cli(self, *args, code=0, root=None, stdin=None, env=None):
        try:
            result = subprocess.run(
                [self.binary, *args], cwd=root or self.root, capture_output=True,
                env=env or {**os.environ, "LC_ALL": "C"}, input=stdin, timeout=60, check=False,
            )
        except subprocess.TimeoutExpired:
            self.fail(f"{args[0]} did not finish within 60 seconds")
        except OSError as error:
            self.fail(f"{args[0]} could not start: {error.strerror}")
        self.assertEqual(result.returncode, code,
                         f"{args[0]} exited {result.returncode}, expected {code}")
        return result

    def document(self, data):
        try:
            result = json.loads(data)
        except (ValueError, UnicodeError):
            self.fail("Tracewerk output was not a UTF-8 JSON report")
        self.assertIsInstance(result, dict, "Tracewerk output was not a JSON object")
        return result

    def records(self, document, key):
        rows = document.get(key)
        self.assertIsInstance(rows, list, f"Report did not contain a {key} list")
        self.assertTrue(all(isinstance(row, dict) for row in rows),
                        f"Report contained an invalid {key} record")
        return rows

    def by_id(self, document, *ids):
        rows = self.records(document, "requirements")
        result = {row.get("id"): row for row in rows}
        self.assertEqual(len(rows), len(ids), "Report listed the wrong requirement count")
        self.assertEqual(set(result), set(ids), "Report listed the wrong requirement IDs")
        return result
