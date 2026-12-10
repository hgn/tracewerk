from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import tempfile
import tomllib

from workspace import CHILD, OTHER, PARENT, Workspace, covered_workspace, manifest, put, suite


class UserFlows(Workspace):
    def test_extract_and_replay(self):
        covered_workspace(self.root)
        put(self.root, "src/ignored-input.txt", b"\xff")
        put(self.root, "docs/unmatched.bin", b"\xff")
        sources = {p: p.read_bytes() for p in self.root.rglob("*") if p.is_file()}
        intermediate = self.document(self.cli("extract").stdout)
        self.assertIn("schema_version", intermediate, "Extract produced an unversioned document")
        records = self.by_id(intermediate, PARENT, CHILD)
        child = records[CHILD]
        self.assertEqual(child.get("title"), "Recovery", "Extract lost the Markdown title")
        self.assertIn("Restore the last revision.", child.get("description", ""),
                      "Extract lost the requirement description")
        self.assertEqual(child.get("attributes"), {"team": "tools"}, "Extract lost attributes")
        self.assertEqual(child.get("note"), "Local check", "Extract lost the requirement note")
        self.assertEqual(records[PARENT].get("title"), "System", "Extract lost the YAML title")
        links = {(row.get("role"), row.get("target_id"))
                 for row in self.records(intermediate, "links")}
        self.assertTrue({("REF", PARENT), ("ARCH", PARENT), ("IMPL", CHILD), ("VER", CHILD)}
                        <= links, "Extract omitted a refinement or source file link")
        tests = self.records(intermediate, "test_results")
        self.assertTrue(any(r.get("outcome") == "passed" and CHILD in r.get("target_ids", [])
                            for r in tests), "Extract lost the passing JUnit verification")
        for path, content in sources.items():
            self.assertTrue(path.is_file() and path.read_bytes() == content,
                            f"Extract changed {path.relative_to(self.root)}")

        with tempfile.TemporaryDirectory() as directory:
            isolated = Path(directory)
            evidence = dict(schema_version=intermediate["schema_version"], requirements=[],
                            links=intermediate.pop("links"), test_results=tests)
            intermediate.update(links=[], test_results=[])
            put(isolated, "requirements.json", json.dumps(intermediate))
            put(isolated, "evidence.json", json.dumps(evidence))
            inputs = ["--intermediate", "requirements.json", "--intermediate", "evidence.json"]
            report = self.document(self.cli("check", "--format", "json", *inputs,
                                            root=isolated).stdout)
            replayed = self.by_id(report, PARENT, CHILD)
            self.assertTrue(all(r.get("covered") is True for r in replayed.values()),
                            "Check lost coverage when reading two intermediate files")

    def test_parallel_ids(self):
        def generate(_):
            return self.cli("id", "--count", "25").stdout.splitlines()

        with ThreadPoolExecutor(max_workers=4) as pool:
            batches = list(pool.map(generate, range(4)))
        ids = [item for batch in batches for item in batch]
        self.assertTrue(all(len(batch) == 25 for batch in batches),
                        "An ID request returned the wrong number of IDs")
        self.assertTrue(all(item.isalnum() for item in ids), "An ID contained non-ASCII text")
        self.assertEqual(len(set(ids)), len(ids), "Concurrent ID requests repeated an ID")
        self.assertFalse(any(self.root.iterdir()), "ID generation created a workspace file")

    def test_policy_files(self):
        manifest(self.root, "text")
        result = self.cli("id", "--count", "2", "--title", "Local audit", "--note", "On paper",
                          "--init-policy")
        ids = [line.split()[0].decode("ascii") for line in result.stdout.splitlines() if line]
        self.assertEqual(len(set(ids)), 2, "Policy initialization did not print two distinct IDs")
        for item in ids:
            policy = self.root / ".tracewerk/policies" / (item + ".toml")
            self.assertTrue(policy.is_file(), "A generated ID lacked its own policy file")
            fields = tomllib.loads(policy.read_text(encoding="utf-8"))
            self.assertEqual((fields.get("title"), fields.get("note")), ("Local audit", "On paper"),
                             "The initialized policy lost its title or note")
            # A user can edit policy metadata without editing the requirement.
            put(self.root, policy, 'title = "Local audit"\nnote = "On paper"\nstatus = "waived"\n'
                'rationale = "Signed audit"\n[attributes]\nowner = "QA"\n')
        put(self.root, "src/audit.txt", "".join(f"TW:DEF:{item}\n" for item in ids))
        records = self.by_id(self.document(self.cli("check", "--format", "json").stdout), *ids)
        for record in records.values():
            self.assertEqual((record.get("status"), record.get("note"), record.get("attributes")),
                             ("waived", "On paper", {"owner": "QA"}),
                             "Check did not apply the edited requirement policy")

    def test_input_errors_take_precedence(self):
        manifest(self.root, "text", "junit")
        put(self.root, "src/links.txt", f"TW:IMPL:{OTHER}\n")
        put(self.root, "src/invalid.txt", b"\xff")
        put(self.root, "results/incomplete.xml", "<testsuite>")
        errors = self.cli("check", code=2).stderr
        for path in (b"src/invalid.txt", b"results/incomplete.xml"):
            self.assertIn(path, errors, "An input error omitted the affected path " + path.decode())
        put(self.root, "src/invalid.txt", "")
        put(self.root, "results/incomplete.xml", "<testsuite/>")
        errors = self.cli("check", code=1).stderr
        self.assertIn(b"src/links.txt:1:", errors, "Unresolved link omitted its file and line")

    def test_transitive_coverage_and_impact(self):
        covered_workspace(self.root)
        put(self.root, "docs/system.md", f"# TW:DEF:{OTHER} Assembly\n")
        put(self.root, "requirements/system.yaml",
            f'- id: "{PARENT}"\n  title: System\n  refines: ["{OTHER}"]\n')
        report = self.document(self.cli("check", "--format", "json").stdout)
        records = self.by_id(report, PARENT, CHILD, OTHER)
        self.assertTrue(all(r.get("covered") is True for r in records.values()),
                        "Passing leaf evidence did not cover both ancestors")
        for query, direction, expected in ((CHILD, "upstream", {PARENT, OTHER}),
                                           (OTHER, "downstream", {PARENT, CHILD})):
            report = self.document(self.cli("impact", query, "--direction", direction,
                                            "--format", "json").stdout)
            self.assertEqual({r.get("id") for r in self.records(report, direction)}, expected,
                             f"Impact lost a transitive {direction} requirement")
            self.assertTrue(any(r.get("target_id") == PARENT
                                for r in self.records(report, "arch_links")),
                            "Impact lost the architecture link to the middle requirement")

        report = self.document(self.cli("impact", PARENT, "--direction", "both",
                                        "--format", "json").stdout)
        for direction, item in (("upstream", OTHER), ("downstream", CHILD)):
            self.assertEqual([r.get("id") for r in self.records(report, direction)], [item],
                             f"Bidirectional impact returned the wrong {direction} requirement")
        put(self.root, "results/second.xml", suite(CHILD, "<skipped/>"))
        records = self.by_id(self.document(self.cli("check", "--format", "json", code=1).stdout),
                             PARENT, CHILD, OTHER)
        self.assertTrue(all(r.get("covered") is False for r in records.values()),
                        "A skipped duplicate testcase supplied transitive coverage")

    def test_report_streams(self):
        manifest(self.root, "text", settings='gate_mode = "advisory"\n')
        put(self.root, "src/open.txt", f"TW:DEF:{CHILD}\n")
        json_run = self.cli("check", "--format", "json")
        self.assertTrue(json_run.stderr.strip(), "Advisory coverage produced no stderr warning")
        record = self.by_id(self.document(json_run.stdout), CHILD)[CHILD]
        self.assertIs(record.get("covered"), False, "The uncovered requirement appeared covered")
        md_run = self.cli("check", "--format", "markdown")
        self.assertIn(CHILD.encode(), md_run.stdout, "Markdown omitted the uncovered requirement")
        self.cli("check", "--json-out", "matrix.json", "--md-out", "matrix.md")
        for filename, data in (("matrix.json", json_run.stdout), ("matrix.md", md_run.stdout)):
            path = self.root / filename
            self.assertTrue(path.is_file() and path.read_bytes() == data,
                            f"The dual-format check produced a different {filename} report")

    def test_relocated_reports(self):
        expected = None
        for ending in ("LF", "CRLF", "mixed"):
            root = self.root / ending
            covered_workspace(root)
            put(root, "src/problem.txt", f"first\nsecond\nTW:IMPL:{OTHER}\n")
            for path in root.rglob("*"):
                if path.is_file():
                    lines = path.read_bytes().splitlines(keepends=True)
                    path.write_bytes(b"".join(
                        line.replace(b"\n", b"\r\n") if ending == "CRLF" or
                        (ending == "mixed" and i % 2 == 0) else line
                        for i, line in enumerate(lines)
                    ))
            for _ in range(2):
                outputs = [self.cli("extract", root=root).stdout]
                for fmt in ("json", "markdown"):
                    check = self.cli("check", "--format", fmt, code=1, root=root)
                    self.assertIn(b"src/problem.txt:3:", check.stderr,
                                  "Check reported the wrong source line after relocation")
                    outputs.append(check.stdout)
                    # Query a valid graph. The unresolved link is only for the check diagnostic.
                    problem = root / "src/problem.txt"
                    saved = problem.read_bytes()
                    problem.unlink()
                    outputs.append(self.cli("impact", CHILD, "--format", fmt, root=root).stdout)
                    problem.write_bytes(saved)
                for data in outputs:
                    self.assertIn(CHILD.encode(), data, "A relocated report omitted its child ID")
                    self.assertNotIn(bytes(root), data, "A report contained an absolute path")
                if expected is None:
                    expected = outputs
                self.assertEqual(outputs, expected,
                                 f"Report bytes changed across runs or locations with {ending}")
