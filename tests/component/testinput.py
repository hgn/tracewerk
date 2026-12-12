import os
import re
import shutil

from helpers import CHILD, PARENT, UNKNOWN, TracewerkTest, intermediate, link, source


class SourceSelection(TracewerkTest):
    def test_only_included_and_nonexcluded_files_are_read(self):
        """REQ-0005"""
        self.workspace.manifest(source("text", "src", "**/*.txt", exclude=["**/skip/**"]))
        self.workspace.write("src/nested/matched.txt", f"TW:DEF:{PARENT}\n")
        self.workspace.write("src/skip/excluded.txt", b"\xff")
        self.workspace.write("src/nested/not-included.bin", b"\xff")
        self.workspace.write("src/skip/would-match.txt", f"TW:DEF:{CHILD}\n")
        self.workspace.write("outside.txt", b"\xff")
        result = self.stable_cli("extract")
        self.assertEqual(result.stderr, b"")
        self.assertEqual(
            [(r["id"], r["file"]) for r in self.read_json(result)["requirements"]],
            [(PARENT, "src/nested/matched.txt")],
        )
        (self.workspace.path / "src/nested/matched.txt").unlink()
        result = self.stable_cli("extract")
        self.assertEqual(self.read_json(result)["requirements"], [])

    def test_root_outside_workspace(self):
        """REQ-0005 REQ-0014"""
        external = self.directory / "external"
        external.mkdir()
        (external / "outside.txt").write_text(f"TW:DEF:{PARENT}\n", encoding="utf-8")
        self.workspace.manifest(source("text", "../external", "*.txt"))
        result = self.stable_cli("check", code=2)
        self.assert_diagnostic(result, "E_WORKSPACE_ESCAPE", file="../external")

    def test_escaping_symlink_and_symlink_loop(self):
        """REQ-0005 REQ-0014"""
        self.workspace.manifest(source("text", "src", "**/*.txt"))
        self.workspace.write("src/violation.txt", f"TW:BAD:{PARENT}\n")
        external = self.directory / "external.txt"
        external.write_text("", encoding="utf-8")
        symlink = self.workspace.path / "src/alias.txt"
        for target, code in ((external, "E_WORKSPACE_ESCAPE"), ("alias.txt", "E_SYMLINK_LOOP")):
            with self.subTest(code=code):
                symlink.symlink_to(target)
                try:
                    result = self.stable_cli("check", code=2)
                    self.assert_diagnostic(result, code, file="src/alias.txt")
                    self.assertNotIn(b"E_MALFORMED_TOKEN", result.stderr)
                finally:
                    symlink.unlink()


class InputErrors(TracewerkTest):
    def test_file_errors_outrank_graph_violations_in_canonical_order(self):
        """REQ-0014"""
        self.workspace.manifest(
            source("yaml", "yaml", "*.yaml"),
            source("markdown", "docs", "*.md"),
            source("junit", "reports", "*.xml"),
            source("text", "src", "*.txt"),
            source("text", "missing", "*.txt"),
        )
        self.workspace.write("src/violation.txt", f"TW:BAD:{PARENT}\nTW:REF:{UNKNOWN}\n")
        self.workspace.write("src/utf8.txt", b"\xff")
        self.workspace.write("src/cr.txt", b"line 1\rline 2\n")
        self.workspace.write("src/empty.txt", b"")
        self.workspace.write(
            "docs/duplicate.md", f"# TW:DEF:{PARENT} Parent\nnote: One\nnote: Two\n",
        )
        self.workspace.write("docs/enum.md", f"# TW:DEF:{CHILD} Child\ncoverage: some\n")
        self.workspace.write("yaml/bad.yaml", "requirements: [\n")
        self.workspace.write("reports/zero.xml", b"")
        self.workspace.write("reports/invalid.xml", "<testsuite><testcase\n")
        result = self.stable_cli("check", "--format", "json", code=2)
        expected = [
            ("E_IO", "missing"),
            ("E_LONE_CR", "src/cr.txt"),
            ("E_PARSE", "docs/duplicate.md"),
            ("E_PARSE", "docs/enum.md"),
            ("E_PARSE", "reports/invalid.xml"),
            ("E_PARSE", "reports/zero.xml"),
            ("E_PARSE", "yaml/bad.yaml"),
            ("E_UTF8", "src/utf8.txt"),
        ]
        for code, file in expected:
            self.assert_diagnostic(result, code, file=file)
        errors = [line for line in result.stderr.decode("utf-8").splitlines()
                  if line.startswith("ERROR: ")]
        locations = []
        for error in errors:
            self.assertRegex(error, r"^ERROR: E_[A-Z0-9_]+: [^/].+?: \S.*$")
            _, code, location, _ = error.split(": ", 3)
            locations.append((code, re.sub(r":[0-9]+$", "", location)))
        self.assertEqual(locations, expected)

    def test_unreadable_matched_file(self):
        """REQ-0014"""
        self.workspace.manifest(source("text", "src", "*.txt"))
        self.workspace.write("src/violation.txt", f"TW:BAD:{PARENT}\n")
        unreadable = self.workspace.write("src/unreadable.txt", "Content\n")
        unreadable.chmod(0)
        self.addCleanup(unreadable.chmod, 0o600)
        privileges = None
        if os.geteuid() == 0:
            self.directory.chmod(0o755)
            privileges = {"user": 65534, "group": 65534, "extra_groups": []}
        result = self.stable_cli("check", code=2, privileges=privileges)
        self.assert_diagnostic(result, "E_IO", file="src/unreadable.txt")
        self.assertNotIn(b"E_MALFORMED_TOKEN", result.stderr)

    def test_malformed_intermediate_outranks_graph_violation(self):
        """REQ-0014"""
        self.workspace.write("bad.json", '{"schema_version": 1,\n')
        self.workspace.write_json(
            "graph.json", intermediate(links=[link("VER", UNKNOWN, "src/code.txt", 2)]),
        )
        result = self.stable_cli(
            "check", "--intermediate", "graph.json", "--intermediate", "bad.json", code=2,
        )
        self.assert_diagnostic(result, "E_PARSE", file="bad.json")
        self.assertNotIn(b"E_UNRESOLVED_REF", result.stderr)

    def test_missing_and_invalid_manifest(self):
        """REQ-0011 REQ-0015"""
        for content in (
            None, "coverage_threshold = [\n", "coverage_threshold = -0.01\n",
            "coverage_threshold = 100.01\n", 'gate_mode = "optional"\n',
            '[[sources]]\nname = "bad"\nkind = "binary"\nroot = "."\ninclude = ["*"]\n',
        ):
            with self.subTest(content=content):
                if content is not None:
                    self.workspace.write("tracewerk.toml", content)
                result = self.stable_cli("check", code=2)
                self.assert_diagnostic(result, "E_MANIFEST", file="tracewerk.toml")

    def test_required_policy_rationale_is_nonempty(self):
        """REQ-0015"""
        self.workspace.manifest(source("text", "src", "*.txt"))
        self.workspace.write("src/defs.txt", f"TW:DEF:{PARENT}\n")
        file = f".tracewerk/policies/{PARENT}.toml"
        for status in ("waived", "deprecated"):
            for rationale in ("", 'rationale = ""\n', 'rationale = "  "\n'):
                with self.subTest(status=status, rationale=rationale):
                    self.workspace.write(file, f'status = "{status}"\n' + rationale)
                    result = self.stable_cli("check", code=2)
                    self.assert_diagnostic(result, "E_MISSING_RATIONALE", mentions=(PARENT,))
                    self.assertRegex(
                        result.stderr.decode("utf-8"),
                        rf"E_MISSING_RATIONALE: (src/defs\.txt|{re.escape(file)})(:[0-9]+)?: ",
                    )


class JunitWarnings(TracewerkTest):
    def test_missing_and_empty_junit_sources_warn_and_contribute_zero_passes(self):
        """REQ-0004 REQ-0016"""
        self.workspace.write("src/code.txt", f"TW:DEF:{PARENT}\nTW:IMPL:{PARENT}\n")
        root = self.workspace.path / "reports"
        for state in ("missing", "no matches", "empty suite"):
            if root.exists():
                shutil.rmtree(root)
            if state == "no matches":
                self.workspace.write("reports/ignored.txt", "Not XML\n")
            if state == "empty suite":
                self.workspace.write("reports/empty.xml", "<testsuite/>\n")
            for mode, code in (("strict", 1), ("advisory", 0)):
                with self.subTest(state=state, mode=mode):
                    self.workspace.manifest(
                        source("text", "src", "*.txt"),
                        source("junit", "reports", "*.xml"),
                        gate_mode=mode,
                    )
                    result = self.stable_cli("check", "--format", "json", code=code)
                    self.assert_diagnostic(result, "W_JUNIT_EMPTY")
                    report = self.read_json(result)
                    self.assertEqual(report["summary"]["covered"], 0)
                    self.assertEqual(report["requirements"][0]["ver_tests"], [])
                    self.assertEqual(report["requirements"][0]["verification_state"], "unverified")
                    self.assertIn("W_JUNIT_EMPTY", [item["code"] for item in report["warnings"]])
