import re

from helpers import CHILD, OTHER, PARENT, UNKNOWN, TracewerkTest, source


def markdown_rows(text, first_cell):
    lines = text.splitlines()
    for index, line in enumerate(lines):
        if line.startswith("|") and line.split("|")[1].strip() == first_cell:
            rows = []
            for row in lines[index:]:
                if not row.startswith("|"):
                    break
                rows.append([cell.strip() for cell in row.strip("|").split("|")])
            return rows
    return []


class CheckReports(TracewerkTest):
    def make_workspace(self):
        self.workspace.manifest(
            source("markdown", "docs", "*.md"),
            source("text", "src", "*.txt"),
            source("junit", "reports", "*.xml"),
            gate_mode="advisory",
        )
        self.workspace.write(
            "docs/requirements.md",
            f"# TW:DEF:{OTHER} Other\n"
            f"# TW:DEF:{CHILD} Child\n"
            "note: See CI evidence\n"
            "attr.owner: operations\n"
            f"TW:REF:{PARENT}\n"
            f"# TW:DEF:{PARENT} Parent\n",
        )
        self.workspace.write(
            "src/evidence.txt", f"TW:IMPL:{CHILD}\nTW:ARCH:{CHILD}\nTW:VER:{CHILD}\n",
        )
        self.workspace.write(
            "reports/test.xml",
            f'<testsuite>\n<testcase classname="Suite" name="TW_VER_{CHILD}"/>\n</testsuite>\n',
        )

    def test_check_json_contract(self):
        """REQ-0030"""
        self.make_workspace()
        before = self.workspace.files()
        result = self.stable_cli("check", "--format", "json")
        report = self.read_json(result)
        req_file = "docs/requirements.md"
        expected_keys = {
            "id", "title", "status", "coverage_rule", "covered", "verification_state", "note",
            "attributes", "file", "line", "parent_ids", "child_ids", "arch_links",
            "impl_links", "ver_static_links", "ver_tests", "origin",
        }
        self.assertEqual(set(report), {
            "schema_version", "status", "gate_mode", "coverage_threshold", "summary",
            "requirements", "violations", "warnings",
        })
        self.assertEqual(report["schema_version"], 1)
        self.assertEqual(report["status"], "pass")
        self.assertEqual((report["gate_mode"], report["coverage_threshold"]), ("advisory", 100.0))
        self.assertEqual(report["summary"], {
            "total": 3, "active": 3, "waived": 0, "deprecated": 0,
            "covered": 2, "uncovered": 1, "coverage_percent": 66.67,
        })
        for record in report["requirements"]:
            self.assertEqual(set(record), expected_keys)
            self.assertEqual(record["status"], "active")
            self.assertEqual(record["coverage_rule"], "all")
        parent, child, other = report["requirements"]
        self.assertEqual(child, {
            "id": CHILD, "title": "Child", "status": "active", "coverage_rule": "all",
            "covered": True, "verification_state": "verified", "note": "See CI evidence",
            "attributes": {"owner": "operations"}, "file": req_file, "line": 2,
            "origin": "workspace",
            "parent_ids": [PARENT], "child_ids": [],
            "arch_links": [{"file": "src/evidence.txt", "line": 2, "origin": "workspace"}],
            "impl_links": [{"file": "src/evidence.txt", "line": 1, "origin": "workspace"}],
            "ver_static_links": [{"file": "src/evidence.txt", "line": 3, "origin": "workspace"}],
            "ver_tests": [{"classname": "Suite", "name": f"TW_VER_{CHILD}", "outcome": "passed",
                           "origin": "workspace"}],
        })
        self.assertEqual(
            [(r["id"], r["title"], r["covered"], r["verification_state"], r["file"], r["line"])
             for r in (parent, other)],
            [(PARENT, "Parent", True, "transitive", req_file, 6),
             (OTHER, "Other", False, "unverified", req_file, 1)],
        )
        self.assertEqual(parent["child_ids"], [CHILD])
        self.assertEqual(report["violations"], [])
        warning, = report["warnings"]
        self.assertEqual(set(warning), {"code", "file", "message"})
        self.assertEqual(warning["code"], "W_COVERAGE_ADVISORY")
        self.assertTrue(warning["message"].strip())
        self.assertEqual(self.workspace.files(), before)

    def test_check_markdown_matrix_and_terminal_summary(self):
        """REQ-0030"""
        self.make_workspace()
        before = self.workspace.files()
        markdown = self.stable_cli("check", "--format", "markdown").stdout.decode("utf-8")
        self.assertEqual(markdown.splitlines()[0], "# Tracewerk Traceability Report")
        for label in (
            "Total", "Active", "Waived", "Deprecated", "Covered", "Uncovered", "Coverage",
            "Threshold", "Gate Mode", "Status",
        ):
            self.assertRegex(markdown, rf"(?m)^[|].*\b{label}\b.*[|]$")
        matrix = markdown_rows(markdown, "ID")
        self.assertEqual(matrix[0], [
            "ID", "Title", "Status", "Coverage", "ARCH", "IMPL", "VER (Pass/Fail/Skip/Static)",
            "Note", "Attributes",
        ])
        self.assertEqual(len(matrix), 5)
        for row, req_id, title in zip(matrix[2:], (PARENT, CHILD, OTHER),
                                      ("Parent", "Child", "Other")):
            self.assertEqual(row[0].strip("`"), req_id)
            self.assertEqual(row[1:3], [title, "active"])
        child = matrix[3]
        self.assertEqual(child[7], "See CI evidence")
        self.assertIn("owner", child[8])
        self.assertIn("operations", child[8])
        self.assertRegex(markdown, r"(?m)^## Warnings$")
        self.assertNotIn("## Violations", markdown)
        self.assertIn("66.67", markdown)

        terminal = self.stable_cli("check")
        self.assertEqual(terminal.stdout, self.stable_cli("check", "--format", "terminal").stdout)
        lines = terminal.stdout.decode("utf-8").splitlines()
        self.assertEqual(len(lines), 5)
        self.assertEqual(lines[:2], [
            "status: pass", "requirements: 3 (active=3, waived=0, deprecated=0)",
        ])
        coverage = re.fullmatch(
            r"coverage: 2/3 \(([0-9.]+)%, threshold=([0-9.]+)%, mode=advisory\)", lines[2],
        )
        self.assertIsNotNone(coverage, lines[2])
        self.assertEqual(round(float(coverage[1]), 2), 66.67)
        self.assertEqual(float(coverage[2]), 100)
        self.assertEqual(lines[3:], ["violations: 0", "warnings: 1"])
        self.assert_diagnostic(terminal, "W_COVERAGE_ADVISORY")
        self.assertEqual(self.workspace.files(), before)

    def test_violations_in_json_and_markdown(self):
        """REQ-0030"""
        self.make_workspace()
        self.workspace.write("src/z.txt", f"TW:ARCH:{UNKNOWN}\n")
        self.workspace.write("src/a.txt", f"TW:IMPL:{UNKNOWN}\n")
        data = self.read_json(self.stable_cli("check", "--format", "json", code=1))
        self.assertEqual(data["status"], "fail")
        self.assertEqual([(v["code"], v["file"], v["line"], v["target_id"])
                          for v in data["violations"]], [
            ("E_UNRESOLVED_REF", "src/a.txt", 1, UNKNOWN),
            ("E_UNRESOLVED_REF", "src/z.txt", 1, UNKNOWN),
        ])
        for v in data["violations"]:
            self.assertEqual(set(v), {
                "code", "file", "line", "target_id", "target_title", "message",
            })
        output = self.stable_cli("check", "--format", "markdown", code=1)
        self.assertRegex(output.stdout.decode("utf-8"), r"(?m)^## Violations$")
        self.assertIn(UNKNOWN.encode("ascii"), output.stdout)

    def test_empty_check_reports(self):
        """REQ-0030"""
        self.workspace.manifest(source("text", "src", "*.txt"))
        self.workspace.write("src/empty.txt", "")
        result = self.stable_cli("check", "--format", "json")
        data = self.read_json(result)
        self.assertEqual(data["requirements"], [])
        self.assertEqual(data["summary"], {
            "total": 0, "active": 0, "waived": 0, "deprecated": 0,
            "covered": 0, "uncovered": 0, "coverage_percent": 100.0,
        })
        self.assert_diagnostic(result, "W_EMPTY_REQUIREMENTS")

    def test_report_outputs_and_diagnostics_use_their_own_streams(self):
        """REQ-0029"""
        self.make_workspace()
        expected = {}
        for file_format, name in (("json", "report.json"), ("markdown", "report.md")):
            reference = self.stable_cli("check", "--format", file_format)
            expected[name] = reference.stdout
            self.assert_diagnostic(reference, "W_COVERAGE_ADVISORY")
            self.assertNotIn(b"WARNING: W_COVERAGE_ADVISORY:", reference.stdout)
            self.assertNotIn(b"# Tracewerk Traceability Report", reference.stderr)
            if file_format == "json":
                self.assertEqual(self.read_json(reference)["status"], "pass")
            written = self.run_cli("check", "--format", file_format, "--out", name)
            self.assertEqual(written.stdout, b"")
            self.assertEqual(written.stderr, reference.stderr)
            self.assertEqual((self.workspace.path / name).read_bytes(), reference.stdout)

        dual = self.stable_cli("check", "--json-out", "dual.json", "--md-out", "dual.md")
        self.assertEqual(dual.stdout, b"")
        self.assert_diagnostic(dual, "W_COVERAGE_ADVISORY")
        for suffix in ("json", "md"):
            self.assertEqual((self.workspace.path / f"dual.{suffix}").read_bytes(),
                             expected[f"report.{suffix}"])

    def test_conflicting_output_options_are_usage_errors(self):
        """REQ-0015 REQ-0029 REQ-0030"""
        self.make_workspace()
        before = self.workspace.files()
        for extra in (
            ("--json-out", "report.json"), ("--md-out", "report.md"),
            ("--json-out", "report.json", "--md-out", "report.md"),
        ):
            with self.subTest(extra=extra):
                result = self.stable_cli("check", "--out", "report.out", *extra, code=2)
                self.assertEqual(result.stdout, b"")
                self.assert_diagnostic(result, "E_CLI")
        self.assertEqual(self.workspace.files(), before)
