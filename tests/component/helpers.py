import json
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path


PARENT = "A000000000000001"
CHILD = "A000000000000002"
OTHER = "A000000000000003"
UNKNOWN = "FFFFFFFFFFFFFFFF"
HEX_ID = r"[0-9A-F]{16}"
REPO = Path(__file__).resolve().parents[2]


def requirement(req_id, file, line, **fields):
    return {
        "id": req_id,
        "title": "",
        "description": "",
        "status": "active",
        "rationale": "",
        "coverage_rule": "all",
        "note": "",
        "attributes": {},
        "file": file,
        "line": line,
    } | fields


def link(role, target, file, line, source=None):
    return {"role": role, "target_id": target, "source_id": source, "file": file, "line": line}


def testcase(classname, name, outcome, targets, file, line):
    return {
        "classname": classname,
        "name": name,
        "outcome": outcome,
        "target_ids": targets,
        "file": file,
        "line": line,
    }


def intermediate(requirements=(), links=(), test_results=(), **diagnostics):
    return {
        "schema_version": 1,
        "requirements": list(requirements),
        "links": list(links),
        "test_results": list(test_results),
    } | diagnostics


def source(kind, root, *include, exclude=()):
    return {
        "name": root,
        "kind": kind,
        "root": root,
        "include": list(include),
        "exclude": list(exclude),
    }


class Workspace:
    def __init__(self, path):
        self.path = path
        self.path.mkdir(exist_ok=True)

    def write(self, name, content):
        path = self.path / name
        path.parent.mkdir(parents=True, exist_ok=True)
        if isinstance(content, str):
            content = content.encode("utf-8")
        path.write_bytes(content)
        return path

    def write_json(self, name, document):
        return self.write(name, json.dumps(document, ensure_ascii=False) + "\n")

    def manifest(self, *sources, name="tracewerk.toml", **settings):
        lines = [f"{key} = {json.dumps(value, ensure_ascii=False)}"
                 for key, value in settings.items()]
        for entry in sources:
            lines += ["", "[[sources]]"]
            lines += [f"{key} = {json.dumps(value, ensure_ascii=False)}"
                      for key, value in entry.items()]
        return self.write(name, "\n".join(lines) + "\n")

    def files(self):
        return {path.relative_to(self.path).as_posix(): path.read_bytes()
                for path in self.path.rglob("*") if path.is_file()}


class TracewerkTest(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix="tracewerk-component-")
        self.addCleanup(temporary.cleanup)
        self.directory = Path(temporary.name)
        self.workspace = Workspace(self.directory / "workspace")

    def run_cli(self, *args, code=0, workspace=None, privileges=None):
        override = os.environ.get("TRACEWERK_BIN")
        candidates = [Path(override)] if override else [
            REPO / "implementation/target/release/tracewerk",
            REPO / "implementation/target/debug/tracewerk",
        ]
        binary = next((path.resolve() for path in candidates if path.is_file()), None)
        if binary is None:
            checked = ", ".join(str(path) for path in candidates)
            self.fail(f"Tracewerk binary missing. Set TRACEWERK_BIN. Checked {checked}")
        try:
            result = subprocess.run(
                [str(binary), *map(str, args)],
                cwd=(workspace or self.workspace).path,
                env={**os.environ, "LC_ALL": "C", "NO_COLOR": "1"},
                capture_output=True,
                timeout=15,
                check=False,
                **(privileges or {}),
            )
        except (OSError, subprocess.TimeoutExpired) as error:
            self.fail(f"Could not run Tracewerk {args!r}: {error}")
        self.assertEqual(
            result.returncode, code,
            f"tracewerk {args!r}\nstdout: {result.stdout!r}\nstderr: {result.stderr!r}",
        )
        return result

    def stable_cli(self, *args, **kwargs):
        first = self.run_cli(*args, **kwargs)
        repeated = self.run_cli(*args, **kwargs)
        self.assertEqual((first.stdout, first.stderr), (repeated.stdout, repeated.stderr))
        return first

    def read_json(self, result):
        return json.loads(result.stdout.decode("utf-8"))

    def assert_diagnostic(self, result, code, *, file=None, line=None, mentions=()):
        level = "WARNING" if code.startswith("W_") else "ERROR"
        prefix = f"{level}: {code}: "
        if file is not None:
            location = re.escape(file)
            location += r"(?::[1-9][0-9]*)?" if line is None else f":{line}"
            prefix += location + ": "
        pattern = re.compile(prefix + r"\S.*")
        lines = result.stderr.decode("utf-8").splitlines()
        self.assertTrue(
            any(pattern.fullmatch(entry) and all(word in entry for word in mentions)
                for entry in lines),
            f"Expected diagnostic {pattern.pattern!r} with {mentions!r} in {lines!r}",
        )
