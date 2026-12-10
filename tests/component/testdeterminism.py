import hashlib

from helpers import CHILD, PARENT, UNKNOWN, TracewerkTest, Workspace


def encoded(content, line_endings):
    if line_endings == "lf":
        return content.encode("utf-8")
    if line_endings == "crlf":
        return content.replace("\n", "\r\n").encode("utf-8")
    return "".join(
        line.replace("\n", "\r\n") if index % 2 == 0 else line
        for index, line in enumerate(content.splitlines(keepends=True))
    ).encode("utf-8")


class DeterministicOutputs(TracewerkTest):
    def populate(self, workspace, endings):
        files = {
            "tracewerk.toml": (
                '[[sources]]\nname = "docs"\nkind = "markdown"\nroot = "docs"\n'
                'include = ["**/*.md"]\nexclude = []\n'
                '[[sources]]\nname = "yaml"\nkind = "yaml"\nroot = "yaml"\n'
                'include = ["**/*.yaml"]\nexclude = []\n'
                '[[sources]]\nname = "reports"\nkind = "junit"\nroot = "reports"\n'
                'include = ["**/*.xml"]\nexclude = []\n'
            ),
            "docs/nested/child.md": (
                f"# TW:DEF:{CHILD} Child\n"
                "Child description.\n"
                "More detail.\n"
                f"TW:REF:{PARENT}\n"
                f"TW:IMPL:{CHILD}\n"
                f"TW:VER:{CHILD}\n"
            ),
            "yaml/parent.yaml": (
                f"- id: {PARENT}\n"
                "  title: Parent\n"
                "  description: |-\n"
                "    Description première.\n"
                "    Description suivante.\n"
                "  note: |-\n"
                "    First note.\n"
                f"    TW:ARCH:{PARENT}\n"
            ),
            "reports/run.xml": (
                '<testsuites>\n<testsuite>\n<testcase classname="Suite" name="run">\n'
                f"<system-out>\nTW:VER:{CHILD}\n</system-out>\n"
                "</testcase>\n</testsuite>\n</testsuites>\n"
            ),
            f".tracewerk/policies/{PARENT}.toml": 'title = "Parent"\n',
        }
        for file, content in files.items():
            workspace.write(file, encoded(content, endings))

    def fingerprints(self, workspace):
        commands = (
            ("extract",), ("check", "--format", "json"), ("check", "--format", "markdown"),
            ("impact", CHILD, "--format", "json"), ("impact", CHILD, "--format", "markdown"),
        )
        digests = []
        for args in commands:
            result = self.stable_cli(*args, workspace=workspace)
            self.assertTrue(result.stdout)
            self.assertEqual(result.stderr, b"")
            self.assertNotIn(str(workspace.path).encode("utf-8"), result.stdout)
            digests.append(hashlib.sha256(result.stdout).hexdigest())
        return digests

    def test_checkout_paths_and_repeated_runs(self):
        """REQ-0034"""
        first = self.workspace
        second = Workspace(self.directory / "another checkout")
        for workspace in (first, second):
            self.populate(workspace, "lf")
        self.assertEqual(self.fingerprints(first), self.fingerprints(second))

    def test_lf_crlf_and_mixed_outputs_and_diagnostic_line_numbers(self):
        """REQ-0035"""
        baseline = self.outputs_and_diagnostics("lf")
        for endings in ("crlf", "mixed"):
            with self.subTest(endings=endings):
                self.assertEqual(self.outputs_and_diagnostics(endings), baseline)

    def outputs_and_diagnostics(self, endings):
        workspace = Workspace(self.directory / endings)
        self.populate(workspace, endings)
        digests = self.fingerprints(workspace)
        file = "docs/nested/invalid.md"
        workspace.write(file, encoded(
            f"# Outside the requirement\n\nTW:BAD:{PARENT}\n\nTW:VER:{UNKNOWN}\n",
            endings,
        ))
        result = self.stable_cli("check", "--format", "json", workspace=workspace, code=1)
        self.assert_diagnostic(result, "E_MALFORMED_TOKEN", file=file, line=3)
        self.assert_diagnostic(result, "E_UNRESOLVED_REF", file=file, line=5)
        data = self.read_json(result)
        self.assertEqual([(v["file"], v["line"]) for v in data["violations"]],
                         [(file, 3), (file, 5)])
        return digests, result.stdout, result.stderr

    def test_lone_cr_is_an_input_error(self):
        """REQ-0035"""
        self.populate(self.workspace, "lf")
        file = "docs/nested/invalid.md"
        self.workspace.write(file, b"First line\rSecond line\n")
        result = self.stable_cli("extract", code=2)
        self.assert_diagnostic(result, "E_LONE_CR", file=file)
