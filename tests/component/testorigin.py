import hashlib
import json

from helpers import CHILD, OTHER, PARENT, TracewerkTest, intermediate, link, requirement, source, testcase

ORIGIN_FILE_NAMES = ("origin",)


def contains_key(value, key):
    if isinstance(value, dict):
        return key in value or any(contains_key(item, key) for item in value.values())
    if isinstance(value, list):
        return any(contains_key(item, key) for item in value)
    return False


class OriginInCheckReport(TracewerkTest):
    def write_graph(self, name="graph.json"):
        records = [
            requirement(PARENT, "reqs/a.md", 1, origin="doors"),
            requirement(CHILD, "reqs/b.md", 1),
            requirement(OTHER, "reqs/c.md", 1, origin="unknownx"),
        ]
        links = [
            link("ARCH", PARENT, "arch/a.md", 3) | {"origin": "jama"},
            link("IMPL", PARENT, "src/a.txt", 4) | {"origin": "unknownx"},
            link("IMPL", CHILD, "src/b.txt", 5),
            link("VER", OTHER, "tests/c.txt", 6) | {"origin": "doors"},
        ]
        tests = [
            testcase("suite.a", "test_a", "passed", [PARENT], "reports/a.xml", 1) | {"origin": "jama"},
            testcase("suite.b", "test_b", "passed", [CHILD], "reports/b.xml", 1),
            testcase("suite.c", "test_c", "passed", [OTHER], "reports/c.xml", 1) | {"origin": "unknownx"},
        ]
        return self.workspace.write_json(name, intermediate(records, links, tests))

    def check_json(self):
        self.write_graph()
        self.workspace.manifest(coverage_threshold=0, gate_mode="advisory")
        result = self.run_cli(
            "check", "--manifest", "tracewerk.toml", "--intermediate", "graph.json",
            "--format", "json", code=0,
        )
        self.assertNotIn(b"E_PARSE", result.stderr)
        return self.read_json(result), result

    def test_origin_values_reported_in_check_json(self):
        """REQ-0159"""
        data, _ = self.check_json()
        by_id = {item["id"]: item for item in data["requirements"]}
        self.assertEqual(by_id[PARENT]["origin"], "doors")
        self.assertEqual(by_id[CHILD]["origin"], "workspace")
        self.assertEqual(by_id[OTHER]["origin"], "unknownx")
        self.assertEqual([(i["file"], i["line"], i["origin"]) for i in by_id[PARENT]["arch_links"]],
                         [("arch/a.md", 3, "jama")])
        self.assertEqual([i["origin"] for i in by_id[PARENT]["impl_links"]], ["unknownx"])
        self.assertEqual([i["origin"] for i in by_id[CHILD]["impl_links"]], ["workspace"])
        self.assertEqual([i["origin"] for i in by_id[OTHER]["ver_static_links"]], ["doors"])
        self.assertEqual([(i["classname"], i["name"], i["origin"]) for i in by_id[PARENT]["ver_tests"]],
                         [("suite.a", "test_a", "jama")])
        self.assertEqual([i["origin"] for i in by_id[CHILD]["ver_tests"]], ["workspace"])
        self.assertEqual([i["origin"] for i in by_id[OTHER]["ver_tests"]], ["unknownx"])

    def test_origin_does_not_change_markdown_or_terminal_layout(self):
        """REQ-0159"""
        self.write_graph()
        self.workspace.manifest(coverage_threshold=0, gate_mode="advisory")
        for fmt in ("markdown", "terminal"):
            with self.subTest(format=fmt):
                result = self.run_cli(
                    "check", "--manifest", "tracewerk.toml", "--intermediate", "graph.json",
                    "--format", fmt, code=0,
                )
                self.assertNotIn(b"origin", result.stdout)
                for value in (b"doors", b"jama", b"unknownx"):
                    self.assertNotIn(value, result.stdout)

    def test_origin_does_not_change_record_sort_order(self):
        """REQ-0159"""
        data, _ = self.check_json()
        ids = [item["id"] for item in data["requirements"]]
        self.assertEqual(ids, sorted(ids))

    def test_invalid_origin_values_exit_2_with_parse_error(self):
        """REQ-0159"""
        self.workspace.manifest(coverage_threshold=0, gate_mode="advisory")
        bad_values = ["DOORS", "1jama", "-jama", "ja_ma", "ja ma", "", "jama.x", "jamä"]
        for kind in ("requirements", "links", "test_results"):
            for value in bad_values:
                with self.subTest(kind=kind, value=value):
                    doc = intermediate(
                        [requirement(PARENT, "reqs/a.md", 1)],
                        [link("IMPL", PARENT, "src/a.txt", 2)],
                        [testcase("s", "t", "passed", [PARENT], "r.xml", 1)],
                    )
                    doc[kind][0]["origin"] = value
                    self.workspace.write_json("bad.json", doc)
                    result = self.run_cli(
                        "check", "--manifest", "tracewerk.toml", "--intermediate", "bad.json",
                        "--format", "json", code=2,
                    )
                    self.assert_diagnostic(result, "E_PARSE")

    def test_non_string_origin_exits_2_with_parse_error(self):
        """REQ-0159"""
        for value in (1, None, ["doors"], True):
            with self.subTest(value=value):
                doc = intermediate([requirement(PARENT, "reqs/a.md", 1, origin=value)])
                self.workspace.write_json("bad.json", doc)
                result = self.run_cli("check", "--intermediate", "bad.json", code=2)
                self.assert_diagnostic(result, "E_PARSE")

    def test_valid_origin_id_shapes_are_accepted(self):
        """REQ-0159"""
        for value in ("a", "workspace", "sharepoint", "a1-b2", "x--y", "a-"):
            with self.subTest(value=value):
                doc = intermediate([requirement(PARENT, "reqs/a.md", 1, origin=value)])
                self.workspace.write_json("ok.json", doc)
                result = self.run_cli(
                    "check", "--intermediate", "ok.json", "--format", "json", code=1,
                )
                self.assertNotIn(b"E_PARSE", result.stderr)
                self.assertEqual(self.read_json(result)["requirements"][0]["origin"], value)


class ExtractOmitsOrigin(TracewerkTest):
    def test_extract_output_contains_no_origin_key_and_is_stable(self):
        """REQ-0159 REQ-0034"""
        self.workspace.manifest(
            source("markdown", "docs", "*.md"), source("text", "src", "*.txt"),
            source("yaml", "yaml", "*.yaml"), source("junit", "reports", "*.xml"),
        )
        self.workspace.write("docs/a.md", f"# TW:DEF:{PARENT} Parent\n")
        self.workspace.write("src/a.txt", f"TW:IMPL:{PARENT}\nTW:VER:{PARENT}\n")
        self.workspace.write("yaml/r.yaml", f"requirements:\n  - id: {CHILD}\n    title: Child\n")
        self.workspace.write(
            "reports/r.xml",
            '<testsuite><testcase classname="s" name="t"/></testsuite>\n',
        )
        first = self.run_cli("extract")
        second = self.run_cli("extract")
        data = self.read_json(first)
        self.assertTrue(data["requirements"] and data["links"])
        self.assertFalse(contains_key(data, "origin"))
        self.assertNotIn(b'"origin"', first.stdout)
        self.assertEqual(hashlib.sha256(first.stdout).hexdigest(),
                         hashlib.sha256(second.stdout).hexdigest())

    def test_extract_passthrough_of_intermediate_keeps_origin_out_of_builtin_records(self):
        """REQ-0159"""
        self.workspace.manifest(source("text", "src", "*.txt"))
        self.workspace.write("src/a.txt", f"TW:DEF:{PARENT}\nTW:IMPL:{PARENT}\n")
        data = self.read_json(self.run_cli("extract"))
        for kind in ("requirements", "links", "test_results"):
            for record in data[kind]:
                self.assertNotIn("origin", record)
