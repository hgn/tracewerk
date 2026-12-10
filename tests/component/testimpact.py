import re

from helpers import (
    CHILD,
    OTHER,
    PARENT,
    UNKNOWN,
    TracewerkTest,
    intermediate,
    link,
    requirement,
    testcase,
)


LEAF = "A000000000000004"
TOP = "A000000000000005"
ISOLATED = "A000000000000006"


class ImpactQueries(TracewerkTest):
    def make_graph(self):
        records = [
            requirement(TOP, "docs/top.md", 1, title="Top"),
            requirement(PARENT, "docs/parent.md", 2, title="Parent"),
            requirement(CHILD, "docs/child.md", 3, title="Child"),
            requirement(OTHER, "docs/other.md", 4, title="Other"),
            requirement(LEAF, "docs/leaf.md", 5, title="Leaf"),
            requirement(ISOLATED, "docs/isolated.md", 6, title="Isolated"),
        ]
        self.requirements = {
            row["id"]: {key: row[key] for key in ("id", "title", "status", "file", "line")}
            for row in records
        }
        refinements = [
            link("REF", TOP, "docs/parent.md", 3, PARENT),
            link("REF", PARENT, "docs/child.md", 4, CHILD),
            link("REF", PARENT, "docs/other.md", 5, OTHER),
            link("REF", CHILD, "docs/leaf.md", 6, LEAF),
        ]
        links = refinements + [
            link("VER", CHILD, "src/test.txt", 6),
            link("IMPL", LEAF, "src/more.txt", 8),
            link("ARCH", ISOLATED, "src/unrelated.txt", 9),
            link("ARCH", TOP, "docs/top.md", 7),
            link("ARCH", PARENT, "docs/parent.md", 6),
            link("ARCH", PARENT, "docs/parent.md", 5),
            link("IMPL", CHILD, "src/main.txt", 2),
        ]
        tests = [
            testcase("Suite", "verification", "passed", [CHILD, LEAF], "reports/run.xml", 2),
        ]
        self.workspace.write_json("graph.json", intermediate(records, links, tests))

    def impact(self, *args, **kwargs):
        return self.stable_cli("impact", *args, "--intermediate", "graph.json", **kwargs)

    def test_upstream_downstream_and_both_have_exact_sorted_artifacts(self):
        """REQ-0027 REQ-0031"""
        self.make_graph()
        arch = [
            {"target_id": PARENT, "file": "docs/parent.md", "line": 5},
            {"target_id": PARENT, "file": "docs/parent.md", "line": 6},
            {"target_id": TOP, "file": "docs/top.md", "line": 7},
        ]
        impl = [
            {"target_id": CHILD, "file": "src/main.txt", "line": 2},
            {"target_id": LEAF, "file": "src/more.txt", "line": 8},
        ]
        junit = {"kind": "junit", "classname": "Suite", "name": "verification",
                 "outcome": "passed", "file": "reports/run.xml", "line": 2}
        ver = [
            junit | {"target_id": CHILD},
            {"target_id": CHILD, "kind": "static", "classname": None, "name": None,
             "outcome": None, "file": "src/test.txt", "line": 6},
            junit | {"target_id": LEAF},
        ]
        for direction, up, down, expected_arch, expected_impl, expected_ver in (
            ("upstream", [PARENT, TOP], [], arch, impl[:1], ver[:2]),
            ("downstream", [], [LEAF], [], impl, ver),
            ("both", [PARENT, TOP], [LEAF], arch, impl, ver),
        ):
            with self.subTest(direction=direction):
                result = self.impact(CHILD, "--format", "json", "--direction", direction)
                self.assertEqual(self.read_json(result), {
                    "schema_version": 1,
                    "query_ids": [CHILD],
                    "direction": direction,
                    "upstream": [self.requirements[req_id] for req_id in up],
                    "downstream": [self.requirements[req_id] for req_id in down],
                    "arch_links": expected_arch,
                    "impl_links": expected_impl,
                    "ver_links": expected_ver,
                })

    def test_multiple_ids_are_sorted_deduplicated_and_excluded_from_results(self):
        """REQ-0027"""
        self.make_graph()
        result = self.impact(CHILD, PARENT, CHILD, "--format", "json")
        data = self.read_json(result)
        self.assertEqual(data["direction"], "both")
        self.assertEqual(data["query_ids"], [PARENT, CHILD])
        self.assertEqual(data["upstream"], [self.requirements[TOP]])
        self.assertEqual(data["downstream"], [self.requirements[OTHER], self.requirements[LEAF]])
        self.assertEqual(
            [entry["target_id"] for entry in data["arch_links"]], [PARENT, PARENT, TOP],
        )
        self.assertEqual([entry["target_id"] for entry in data["impl_links"]], [CHILD, LEAF])

    def test_isolated_requirement_and_empty_traversals(self):
        """REQ-0027 REQ-0031"""
        self.make_graph()
        result = self.impact(ISOLATED, "--format", "json")
        self.assertEqual(self.read_json(result), {
            "schema_version": 1, "query_ids": [ISOLATED], "direction": "both",
            "upstream": [], "downstream": [], "impl_links": [], "ver_links": [],
            "arch_links": [{"target_id": ISOLATED, "file": "src/unrelated.txt", "line": 9}],
        })

    def test_junit_links_aggregate_by_classname_and_name(self):
        """REQ-0027 REQ-0031"""
        self.workspace.write_json(
            "graph.json",
            intermediate(
                [requirement(PARENT, "docs/parent.md", 1, title="Parent")],
                test_results=[
                    testcase("SuiteA", "run", "passed", [PARENT], "reports/run-a.xml", 2),
                    testcase("SuiteB", "run", "passed", [PARENT], "reports/run-b.xml", 3),
                    testcase("SuiteA", "run", "skipped", [PARENT], "reports/run-c.xml", 4),
                ],
            ),
        )
        result = self.impact(PARENT, "--format", "json")
        links = self.read_json(result)["ver_links"]
        self.assertEqual(len(links), 2)
        self.assertEqual(
            {(item["target_id"], item["kind"], item["classname"], item["name"], item["outcome"])
             for item in links},
            {(PARENT, "junit", "SuiteA", "run", "skipped"),
             (PARENT, "junit", "SuiteB", "run", "passed")},
        )
        locations = [(item["file"], item["line"]) for item in links]
        self.assertEqual(locations, sorted(locations))

    def test_unknown_and_malformed_queries_are_input_errors(self):
        """REQ-0015 REQ-0027 REQ-0031"""
        self.make_graph()
        for query in (UNKNOWN, f"TW:DEF:{CHILD}", CHILD.lower(), CHILD[:-1]):
            with self.subTest(query=query):
                result = self.impact(CHILD, query, "--format", "json", code=2)
                self.assertEqual(result.stdout, b"")
                self.assert_diagnostic(result, "E_UNKNOWN_ID", mentions=(query,))
        result = self.impact("--format", "json", code=2)
        self.assert_diagnostic(result, "E_CLI")

    def test_markdown_and_terminal_layout_and_single_output_file(self):
        """REQ-0029 REQ-0031"""
        self.make_graph()
        before = self.workspace.files()
        result = self.impact(CHILD, "--format", "markdown")
        markdown = result.stdout.decode("utf-8")
        self.assertEqual(markdown.splitlines()[0], "# Tracewerk Impact Report")
        self.assertRegex(markdown, rf"(?m)^[-*] .*Query IDs.*{CHILD}")
        self.assertRegex(markdown, r"(?m)^[-*] .*Direction.*both")
        headings = [
            "Upstream Requirements", "Downstream Requirements", "Architecture Links",
            "Implementation Links", "Verification Links",
        ]
        sections = re.split(r"(?m)^## (.+)$", markdown)
        self.assertEqual(sections[1::2], headings)
        for section, evidence in zip(sections[2::2], (
            (PARENT, TOP, "Parent", "Top"), (LEAF, "Leaf"), ("docs/parent.md", "docs/top.md"),
            ("src/main.txt", "src/more.txt"), ("src/test.txt", "reports/run.xml", "verification"),
        )):
            rows = [line for line in section.splitlines() if line.startswith("|")]
            self.assertGreaterEqual(len(rows), 3)
            for value in evidence:
                self.assertIn(value, "\n".join(rows))
        self.assertLess(sections[2].index(PARENT), sections[2].index(TOP))

        terminal = self.impact(CHILD)
        self.assertEqual(terminal.stdout, self.impact(CHILD, "--format", "terminal").stdout)
        lines = terminal.stdout.decode("utf-8").splitlines()
        self.assertEqual(lines[0], f"query: {CHILD} (direction=both)")
        bullets = [line for line in lines[1:] if line.lstrip().startswith(("- ", "* "))]
        for evidence in (PARENT, TOP, LEAF, "docs/top.md", "src/main.txt", "src/test.txt"):
            self.assertTrue(any(evidence in line for line in bullets), bullets)
        self.assertLess(next(i for i, line in enumerate(bullets) if PARENT in line),
                        next(i for i, line in enumerate(bullets) if TOP in line))
        self.assertEqual(self.workspace.files(), before)

        saved = self.impact(CHILD, "--format", "markdown", "--out", "impact.md")
        self.assertEqual(saved.stdout, b"")
        self.assertEqual(saved.stderr, result.stderr)
        self.assertEqual((self.workspace.path / "impact.md").read_bytes(), result.stdout)
