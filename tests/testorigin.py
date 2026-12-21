import copy
import json
import re

from workspace import CHILD, OTHER, PARENT, Workspace, covered_workspace, manifest, put, suite

FOURTH = "A000000000000004"
# Origin system of each requirement. None means the record has no origin key.
ORIGINS = {PARENT: "doors", CHILD: "jama", OTHER: "unknownx", FOURTH: None}
# Origin of evidence links written in src/all.txt, by (role, target).
LINK_ORIGINS = {("IMPL", PARENT): "sharepoint", ("ARCH", CHILD): "github", ("VER", PARENT): "github"}
REPORT_KEYS = {"schema_version", "status", "gate_mode", "coverage_threshold", "summary",
               "requirements", "violations", "warnings"}
SUMMARY_KEYS = {"total", "active", "waived", "deprecated", "covered", "uncovered",
                "coverage_percent"}
REQUIREMENT_KEYS = {"id", "title", "status", "coverage_rule", "covered", "verification_state",
                    "note", "attributes", "file", "line", "origin", "parent_ids", "child_ids",
                    "arch_links", "impl_links", "ver_static_links", "ver_tests"}


def evidence_workspace(root):
    """Four leaf requirements, each with all four evidence kinds and a passing testcase."""
    manifest(root, "text", "junit")
    put(root, "src/all.txt", "".join(
        f"TW:DEF:{item}\nTW:ARCH:{item}\nTW:IMPL:{item}\nTW:VER:{item}\n" for item in ORIGINS))
    for item in ORIGINS:
        put(root, f"results/{item}.xml", suite(item))


def stamp(document):
    """Return a copy of an intermediate document with origin keys as an external tool writes."""
    result = copy.deepcopy(document)
    for row in result["requirements"]:
        if ORIGINS[row["id"]]:
            row["origin"] = ORIGINS[row["id"]]
    for row in result["links"]:
        origin = LINK_ORIGINS.get((row["role"], row["target_id"]))
        if origin and row["file"].startswith("src/"):
            row["origin"] = origin
    for row in result["test_results"]:
        origin = ORIGINS[row["target_ids"][0]]
        if origin:
            row["origin"] = origin
    return result


class Origin(Workspace):
    def intermediate(self, document=None, name="stamped.json"):
        """Write an intermediate file into an isolated directory and return that directory."""
        if document is None:
            evidence_workspace(self.root / "source")
            document = stamp(self.document(self.cli("extract", root=self.root / "source").stdout))
        isolated = self.root / ("replay-" + name)
        put(isolated, name, json.dumps(document))
        return isolated

    def replay(self, directory, name, fmt="json", code=0):
        return self.cli("check", "--format", fmt, "--intermediate", name, code=code,
                        root=directory)

    def test_origin_in_check_report(self):
        isolated = self.intermediate()
        report = self.document(self.replay(isolated, "stamped.json").stdout)
        records = self.by_id(report, *ORIGINS)
        for item, origin in ORIGINS.items():
            self.assertEqual(records[item].get("origin"), origin or "workspace",
                             f"Check reported the wrong origin for a {origin or 'plain'} record")
        for item, record in records.items():
            for key, role in (("arch_links", "ARCH"), ("impl_links", "IMPL"),
                              ("ver_static_links", "VER")):
                expected = {LINK_ORIGINS.get((role, item), "workspace")}
                rows = self.records(record, key)
                self.assertTrue(rows, f"Check lost the {role} links of a requirement")
                self.assertTrue(all(set(row) == {"file", "line", "origin"} for row in rows),
                                f"A {key} item did not have exactly file, line and origin")
                self.assertEqual({row["origin"] for row in rows}, expected,
                                 f"Check reported the wrong origin on a {role} link")
            tests = self.records(record, "ver_tests")
            self.assertTrue(tests, "Check lost the testcase of a requirement")
            self.assertTrue(all(set(row) == {"classname", "name", "outcome", "origin"}
                                for row in tests),
                            "A ver_tests item did not have exactly its four keys")
            self.assertEqual({row["origin"] for row in tests},
                             {ORIGINS[item] or "workspace"},
                             "Check reported the wrong origin on a testcase")

    def test_origin_pattern_rejected(self):
        evidence_workspace(self.root / "source")
        plain = self.document(self.cli("extract", root=self.root / "source").stdout)
        for kind in ("requirements", "links", "test_results"):
            for bad in ("DOORS", "my_system", "9jama"):
                document = copy.deepcopy(plain)
                document[kind][0]["origin"] = bad
                isolated = self.intermediate(document, "bad.json")
                result = self.replay(isolated, "bad.json", code=2)
                self.assertIn(b"E_PARSE", result.stderr,
                              f"An invalid origin {bad} in {kind} did not give E_PARSE")
        document = copy.deepcopy(plain)
        document["requirements"][0]["origin"] = "share-point2"
        isolated = self.intermediate(document, "ok.json")
        report = self.document(self.replay(isolated, "ok.json").stdout)
        self.assertEqual(self.records(report, "requirements")[0].get("origin"), "share-point2",
                         "A valid origin with a hyphen and a digit was not kept")

    def test_extract_has_no_origin(self):
        evidence_workspace(self.root / "one")
        evidence_workspace(self.root / "two")
        first = self.cli("extract", root=self.root / "one").stdout
        self.assertEqual(first, self.cli("extract", root=self.root / "one").stdout,
                         "Extract output changed between two runs")
        self.assertEqual(first, self.cli("extract", root=self.root / "two").stdout,
                         "Extract output changed between two checkout locations")
        document = self.document(first)
        for kind in ("requirements", "links", "test_results"):
            self.assertTrue(self.records(document, kind), f"Extract produced no {kind}")
            self.assertFalse(any("origin" in row for row in document[kind]),
                             f"Extract wrote an origin key into {kind}")
        # With no origin on any record, every origin in the check report is workspace.
        report = self.document(self.cli("check", "--format", "json", root=self.root / "one").stdout)
        for record in self.records(report, "requirements"):
            origins = {record.get("origin")}
            for key in ("arch_links", "impl_links", "ver_static_links", "ver_tests"):
                origins |= {row.get("origin") for row in self.records(record, key)}
            self.assertEqual(origins, {"workspace"},
                             "A workspace record was not reported with origin workspace")

    def test_markdown_and_terminal_ignore_origin(self):
        evidence_workspace(self.root / "source")
        plain = self.document(self.cli("extract", root=self.root / "source").stdout)
        with_origin = self.intermediate(stamp(plain), "stamped.json")
        without = self.intermediate(plain, "plain.json")
        for fmt in ("markdown", "terminal"):
            a = self.replay(with_origin, "stamped.json", fmt)
            b = self.replay(without, "plain.json", fmt)
            self.assertEqual((a.stdout, a.stderr), (b.stdout, b.stderr),
                             f"Origin values changed the {fmt} check output")

    def test_origin_does_not_change_coverage(self):
        # HLR-0001: an optional origin system is accepted and the results stay the same.
        evidence_workspace(self.root / "source")
        plain = self.document(self.cli("extract", root=self.root / "source").stdout)
        results = []
        for name, document in (("plain.json", plain), ("stamped.json", stamp(plain))):
            report = self.document(self.replay(self.intermediate(document, name), name).stdout)
            results.append((report.get("status"), report.get("summary"),
                            [(r.get("id"), r.get("covered"), r.get("verification_state"))
                             for r in self.records(report, "requirements")]))
        self.assertEqual(results[0], results[1], "An origin system changed the coverage result")
        self.assertEqual(results[0][0], "pass", "Check did not pass for covered requirements")

    def test_origin_exit_codes(self):
        # HLR-0006: exit 1 on a failed test, diagnostics on stderr, report on stdout.
        evidence_workspace(self.root / "source")
        document = stamp(self.document(self.cli("extract", root=self.root / "source").stdout))
        for row in document["test_results"]:
            if row["target_ids"] == [PARENT]:
                row["outcome"] = "failed"
        isolated = self.intermediate(document, "failed.json")
        result = self.replay(isolated, "failed.json", code=1)
        self.assertTrue(result.stderr.strip(), "A failed testcase produced no stderr diagnostic")
        report = self.document(result.stdout)
        self.assertEqual(report.get("status"), "fail", "The report of a failed check said pass")
        self.assertIs(self.by_id(report, *ORIGINS)[PARENT].get("covered"), False,
                      "A failed testcase still covered its requirement")

    def test_origin_files_merge(self):
        # HLR-0001: several intermediate files, with and without origin, work together.
        evidence_workspace(self.root / "source")
        document = stamp(self.document(self.cli("extract", root=self.root / "source").stdout))
        definitions = dict(document, links=[], test_results=[])
        evidence = dict(document, requirements=[])
        isolated = self.root / "merge"
        put(isolated, "definitions.json", json.dumps(definitions))
        put(isolated, "evidence.json", json.dumps(evidence))
        report = self.document(self.cli("check", "--format", "json", "--intermediate",
                                        "definitions.json", "--intermediate", "evidence.json",
                                        root=isolated).stdout)
        self.assertTrue(all(r.get("covered") is True
                            for r in self.by_id(report, *ORIGINS).values()),
                        "Two intermediate files with origins did not cover the requirements")

    def test_origin_report_is_stable(self):
        # HLR-0007: bit-identical output across runs and checkout locations.
        evidence_workspace(self.root / "source")
        document = stamp(self.document(self.cli("extract", root=self.root / "source").stdout))
        outputs = []
        for name in ("alpha", "beta"):
            isolated = self.root / name / "deeper"
            put(isolated, "in.json", json.dumps(document))
            for _ in range(2):
                outputs.append(self.replay(isolated, "in.json").stdout)
        self.assertEqual(len(set(outputs)), 1,
                         "The check report with origins changed across runs or locations")
        self.assertNotIn(str(self.root).encode(), outputs[0], "The report contained an absolute path")

    def test_check_report_schema(self):
        covered_workspace(self.root)
        before = {p: p.read_bytes() for p in self.root.rglob("*") if p.is_file()}
        report = self.document(self.cli("check", "--format", "json").stdout)
        self.assertEqual(set(report), REPORT_KEYS, "The check JSON had the wrong top-level keys")
        self.assertEqual(report["schema_version"], 1, "The check JSON had the wrong schema version")
        self.assertEqual(report["status"], "pass", "A covered workspace did not pass")
        self.assertEqual(set(report["summary"]), SUMMARY_KEYS, "The check summary had wrong keys")
        rows = self.records(report, "requirements")
        self.assertEqual([r.get("id") for r in rows], sorted([PARENT, CHILD]),
                         "The check requirements were not sorted by ID")
        for row in rows:
            self.assertEqual(set(row), REQUIREMENT_KEYS,
                             "A check requirement had the wrong set of keys")
        child = self.by_id(report, PARENT, CHILD)[CHILD]
        self.assertEqual((child["title"], child["note"], child["attributes"], child["origin"]),
                         ("Recovery", "Local check", {"team": "tools"}, "workspace"),
                         "The check report lost the title, note, attributes or origin")
        self.assertEqual((child["parent_ids"], child["verification_state"]),
                         ([PARENT], "verified"), "The check report lost the refinement or state")
        markdown = self.cli("check", "--format", "markdown").stdout.decode()
        self.assertTrue(markdown.startswith("# Tracewerk Traceability Report"),
                        "The Markdown report lacked its heading")
        header = [line for line in markdown.splitlines() if line.startswith("| ID")]
        self.assertTrue(header and "| Title |" in header[0] and "| Note |" in header[0],
                        "The Markdown matrix lacked its columns")
        self.assertNotIn("origin", markdown.lower(), "The Markdown report showed an origin column")
        lines = self.cli("check").stdout.decode().splitlines()
        self.assertIn("status: pass", lines, "The terminal summary lacked its status line")
        self.assertIn("requirements: 2 (active=2, waived=0, deprecated=0)", lines,
                      "The terminal summary lacked its requirements line")
        self.assertTrue(any(re.match(r"coverage: 2/2 \(", line) for line in lines),
                        "The terminal summary lacked its coverage line")
        self.assertTrue({"violations: 0", "warnings: 0"} <= set(lines),
                        "The terminal summary lacked its violation and warning counts")
        after = {p: p.read_bytes() for p in self.root.rglob("*") if p.is_file()}
        self.assertEqual(before, after, "Check modified a source file")
