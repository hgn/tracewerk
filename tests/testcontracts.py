from pathlib import Path
import tempfile
import time

from workspace import CHILD, OTHER, PARENT, Workspace, manifest, put, suite


class Contracts(Workspace):
    def test_id_output(self):
        before = int((time.time() - 1577836800) // 3600)
        lines = self.cli("id", "--count", "3", "--role", "ARCH", "--title", "Engine",
                         "--note", "Review").stdout.splitlines()
        after = int((time.time() - 1577836800) // 3600)
        self.assertEqual(len(lines), 3, "ID generation printed the wrong number of tokens")
        for line in lines:
            self.assertRegex(line, rb"^TW:ARCH:[0-9A-F]{16} # Engine \| Review$",
                             "ID output lost the role, title, note, or uppercase hex ID")
            self.assertTrue(before <= int(line[8:13], 16) <= after,
                            "Generated ID did not start with the current UTC hour")
        self.assertIn(b"E_CLI", self.cli("id", "--count", "0", code=2).stderr,
                      "Invalid ID count lacked a usage diagnostic")

    def test_workspace_boundary(self):
        manifest(self.root, "text")
        source = self.root / "src/link.txt"
        with tempfile.TemporaryDirectory() as external:
            source.symlink_to(put(Path(external), "external.txt", f"TW:DEF:{PARENT}\n"))
            self.assertIn(b"E_WORKSPACE_ESCAPE", self.cli("check", code=2).stderr,
                          "Check did not identify an escaping source link")
        source.unlink()
        source.symlink_to(source.name)
        self.assertIn(b"E_SYMLINK_LOOP", self.cli("check", code=2).stderr,
                      "Check did not identify a source link loop")

    def test_structural_violations(self):
        manifest(self.root, "markdown", "text", settings='gate_mode = "advisory"\n')
        put(self.root, "docs/cycle.md", f"# TW:DEF:{PARENT} Parent\nTW:REF:{CHILD}\n"
            f"# TW:DEF:{CHILD} Child\nTW:REF:{PARENT}\n")
        put(self.root, "src/errors.txt",
            f"TW_TIMEOUT\nTW:IMPL:{OTHER}\nTW_IMPL_SHORT\nTW:DEF:{PARENT}\n")
        result = self.cli("check", "--format", "json", code=1)
        rows = self.records(self.document(result.stdout), "violations")
        codes = [row.get("code") for row in rows]
        expected = {"E_UNRESOLVED_REF", "E_DUPLICATE_DEF",
                    "E_REFINEMENT_CYCLE", "E_MALFORMED_TOKEN"}
        self.assertEqual(set(codes), expected, "Check lost or misclassified a graph violation")
        self.assertEqual(codes, sorted(codes), "The violation report was out of order")
        malformed = [row.get("line") for row in rows if row.get("code") == "E_MALFORMED_TOKEN"]
        self.assertEqual(malformed, [3], "Check did not distinguish a malformed token from a macro")

    def test_policy_conflict_and_rationale(self):
        manifest(self.root, "markdown", settings='policies_dir = "policy"\n')
        put(self.root, "docs/system.md", f"# TW:DEF:{PARENT} System\n")
        policy = f"policy/{PARENT}.toml"
        put(self.root, policy, 'title = "Incompatible"\n')
        self.assertIn(b"E_POLICY_CONFLICT", self.cli("check", code=2).stderr,
                      "Check accepted contradictory requirement titles")
        put(self.root, policy, 'status = "waived"\n')
        self.assertIn(b"E_MISSING_RATIONALE", self.cli("check", code=2).stderr,
                      "Check accepted a waiver without a rationale")
        put(self.root, policy, 'status = "waived"\nrationale = "Approved"\n')
        self.cli("check")
        self.assertIn(b"E_UNKNOWN_ID", self.cli("impact", OTHER, code=2).stderr,
                      "Impact accepted an undefined requirement")

    def test_coverage_rules(self):
        manifest(self.root, "markdown")
        put(self.root, "docs/system.md",
            f"# TW:DEF:{PARENT} System\n# TW:DEF:{CHILD} Reviewed\nTW:REF:{PARENT}\n"
            f"status: waived\nrationale: Reviewed locally\n# TW:DEF:{OTHER} Pending\n"
            f"TW:REF:{PARENT}\n")
        policy = f".tracewerk/policies/{PARENT}.toml"

        def report(code):
            result = self.cli("check", "--format", "json", code=code)
            return self.by_id(self.document(result.stdout), PARENT, CHILD, OTHER)

        self.assertIs(report(1)[PARENT].get("covered"), False,
                      "An uncovered refining child satisfied the default parent rule")
        put(self.root, policy, 'coverage = "any"\n')
        records = report(1)
        self.assertIs(records[PARENT].get("covered"), True,
                      "A waived refining child did not satisfy the any rule")
        put(self.root, f".tracewerk/policies/{OTHER}.toml",
            'status = "deprecated"\nrationale = "Removed"\n')
        summary = self.document(self.cli("check", "--format", "json").stdout).get("summary", {})
        self.assertEqual((summary.get("covered"), summary.get("coverage_percent")), (2, 100),
                         "The report counted a deprecated child in coverage")

    def test_junit_and_waiver(self):
        manifest(self.root, "markdown", "junit")
        put(self.root, "docs/approval.md", f"# TW:DEF:{CHILD} Approval\nstatus: waived\n"
            f"rationale: Reviewed\n# TW:DEF:{PARENT} Previous\nstatus: deprecated\n"
            "rationale: Replaced\n")
        put(self.root, "results/check.xml", "<testsuites><testsuite>"
            f'<testcase classname="A" name="check"><properties><property name="requirement" '
            f'value="TW:VER:{CHILD}"/></properties><failure/></testcase>'
            f'<testcase classname="B" name="check"><system-out>TW:VER:{PARENT}</system-out>'
            "</testcase></testsuite></testsuites>")
        result = self.cli("check", "--format", "json", code=1)
        doc = self.document(result.stdout)
        codes = {r.get("code") for r in self.records(doc, "violations")}
        self.assertEqual(codes, {"E_TEST_FAILED", "E_DEPRECATED_REF"},
                         "Check lost a failed waived verification or a deprecated target")
        waived = self.by_id(doc, PARENT, CHILD)[CHILD]
        self.assertEqual((waived.get("covered"), waived.get("verification_state")),
                         (True, "failed"),
                         "A waiver hid a failed testcase or lost its coverage credit")

    def test_empty_coverage(self):
        manifest(self.root, "text", "junit")
        put(self.root, "results/empty.xml", "<testsuite/>")
        result = self.cli("check", "--format", "json")
        self.assertIn(b"W_EMPTY_REQUIREMENTS", result.stderr, "Empty coverage lacked a warning")
        self.assertIn(b"W_JUNIT_EMPTY", result.stderr, "An empty JUnit suite lacked a warning")
        self.assertEqual(self.document(result.stdout).get("summary", {}).get("coverage_percent"),
                         100, "An empty requirement set did not have 100 percent coverage")
        put(self.root, "src/system.txt", f"TW:DEF:{PARENT}\nTW:IMPL:{PARENT}\n")
        self.cli("check", code=1)
        put(self.root, "results/empty.xml", suite(PARENT))
        self.cli("check")
