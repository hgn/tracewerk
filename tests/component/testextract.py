import hashlib

from helpers import (
    CHILD,
    OTHER,
    PARENT,
    TracewerkTest,
    intermediate,
    link,
    requirement,
    source,
    testcase,
)


class MarkdownExtraction(TracewerkTest):
    def test_metadata_and_lf_description(self):
        """REQ-0001"""
        self.workspace.manifest(source("markdown", "docs", "*.md"))
        file = "docs/requirements.md"
        self.workspace.write(
            file,
            f"# TW:DEF:{PARENT} Entrée\r\n"
            "status: waived\r\n"
            "rationale: Verified by inspection\r\n"
            "coverage: any\r\n"
            "note: Local evidence\r\n"
            "attr.zone: edge\r\n"
            "attr.owner: operations\r\n"
            "First paragraph.\r\n"
            "Second line.",
        )
        data = self.read_json(self.stable_cli("extract"))
        self.assertEqual(data["requirements"], [
            requirement(
                PARENT, file, 1, title="Entrée", description="First paragraph.\nSecond line.",
                status="waived", rationale="Verified by inspection", coverage_rule="any",
                note="Local evidence", attributes={"owner": "operations", "zone": "edge"},
            ),
        ])
        self.assertEqual(list(data["requirements"][0]["attributes"]), ["owner", "zone"])
        self.assertEqual(data["malformed_tokens"], [])

    def test_link_locations_and_requirement_block_boundary(self):
        """REQ-0001"""
        self.workspace.manifest(source("markdown", "docs", "*.md"), coverage_threshold=0)
        file = "docs/links.md"
        self.workspace.write(
            file,
            f"# TW:DEF:{PARENT} Parent\n"
            f"# TW:DEF:{CHILD} Child\n"
            "## Lower heading\n"
            f"TW:REF:{PARENT}\n"
            f"TW:ARCH:{CHILD}\n"
            f"TW:IMPL:{CHILD}\n"
            f"TW:VER:{CHILD}\n"
            "# Same-level heading\n"
            f"TW:REF:{CHILD}\n"
            f"TW:BAD:{PARENT}\n",
        )
        data = self.read_json(self.stable_cli("extract", code=1))
        self.assertEqual([(r["id"], r["line"]) for r in data["requirements"]],
                         [(PARENT, 1), (CHILD, 2)])
        self.assertEqual([item for item in data["links"] if item["role"] != "DEF"], [
            link("ARCH", CHILD, file, 5),
            link("IMPL", CHILD, file, 6),
            link("REF", PARENT, file, 4, CHILD),
            link("REF", CHILD, file, 9),
            link("VER", CHILD, file, 7),
        ])
        self.assertEqual(data["malformed_tokens"], [
            {"raw": f"TW:BAD:{PARENT}", "file": file, "line": 10},
        ])
        checked = self.stable_cli("check", "--format", "json", code=1)
        self.assert_diagnostic(checked, "E_MALFORMED_TOKEN", file=file, line=10)
        parent, child = self.read_json(checked)["requirements"]
        self.assertEqual(parent["child_ids"], [CHILD])
        self.assertEqual(child["parent_ids"], [PARENT])
        self.assertEqual(child["child_ids"], [])

    def test_heading_without_title_or_body(self):
        """REQ-0001"""
        self.workspace.manifest(source("markdown", "docs", "*.md"))
        self.workspace.write("docs/empty.md", "")
        self.workspace.write("docs/titleless.md", f"###### TW:DEF:{PARENT}")
        data = self.read_json(self.stable_cli("extract"))
        self.assertEqual([(r["id"], r["title"], r["description"], r["line"])
                          for r in data["requirements"]], [(PARENT, "", "", 1)])


class YamlExtraction(TracewerkTest):
    def test_structured_mapping_and_root_sequence(self):
        """REQ-0002"""
        self.workspace.manifest(source("yaml", "specs", "*.yaml"))
        file = "specs/mapping.yaml"
        self.workspace.write(
            file,
            "requirements:\n"
            f"  - id: TW:DEF:{CHILD}\n"
            "    title: Child\n"
            "    description: |-\n"
            "      First line.\n"
            "      Second line.\n"
            "    refines:\n"
            f"      - TW:REF:{PARENT}\n"
            f"      - {OTHER}\n"
            "    status: waived\n"
            "    rationale: Manual evidence\n"
            "    coverage: any\n"
            "    note: |-\n"
            f"      TW:ARCH:{CHILD}\n"
            f"      TW:IMPL:{CHILD}\n"
            f"      TW:VER:{CHILD}\n"
            "    attributes:\n"
            '      z: "last"\n'
            '      a: "first"\n',
        )
        sequence = "specs/sequence.yaml"
        self.workspace.write(
            sequence,
            f"- id: {PARENT}\n  title: Parent\n- id: {OTHER}\n  title: Other\n",
        )
        data = self.read_json(self.stable_cli("extract"))
        self.assertEqual(data["requirements"][1], requirement(
            CHILD, file, 2, title="Child", description="First line.\nSecond line.",
            status="waived", rationale="Manual evidence", coverage_rule="any",
            note=f"TW:ARCH:{CHILD}\nTW:IMPL:{CHILD}\nTW:VER:{CHILD}",
            attributes={"a": "first", "z": "last"},
        ))
        self.assertEqual([(r["id"], r["title"], r["file"], r["line"])
                          for r in data["requirements"]], [
            (PARENT, "Parent", sequence, 1), (CHILD, "Child", file, 2),
            (OTHER, "Other", sequence, 3),
        ])
        self.assertEqual([item for item in data["links"] if item["role"] != "DEF"], [
            link("ARCH", CHILD, file, 14),
            link("IMPL", CHILD, file, 15),
            link("REF", PARENT, file, 8, CHILD),
            link("REF", OTHER, file, 9, CHILD),
            link("VER", CHILD, file, 16),
        ])

    def test_empty_sequence(self):
        """REQ-0002"""
        self.workspace.manifest(source("yaml", "specs", "*.yaml"))
        self.workspace.write("specs/empty.yaml", "requirements: []\n")
        data = self.read_json(self.stable_cli("extract"))
        self.assertEqual(data["requirements"], [])
        self.assertEqual(data["links"], [])

    def test_missing_fields_wrong_types_and_invalid_values(self):
        """REQ-0002"""
        self.workspace.manifest(source("yaml", "specs", "*.yaml"))
        for content in (
            "requirements: [\n",
            "- title: No identifier\n",
            f"- id: {PARENT}\n",
            f"- id: {PARENT}\n  title: []\n",
            "- id: X\n  title: Bad bare ID\n",
            f"- id: {PARENT}\n  title: Bad status\n  status: pending\n",
            f"- id: {PARENT}\n  title: Bad rule\n  coverage: some\n",
        ):
            with self.subTest(content=content):
                self.workspace.write("specs/invalid.yaml", content)
                result = self.stable_cli("extract", code=2)
                self.assert_diagnostic(result, "E_PARSE", file="specs/invalid.yaml")

    def test_malformed_trace_tokens_in_yaml_fields(self):
        """REQ-0002"""
        self.workspace.manifest(source("yaml", "specs", "*.yaml"), coverage_threshold=0)
        file = "specs/tokens.yaml"
        self.workspace.write(
            file,
            f"- id: {PARENT}\n"
            "  title: Parent\n"
            f"  refines: [TW:WRONG:{CHILD}]\n"
            f"  description: TW:WRONG:{PARENT}\n"
            "  note: TW:VER:short\n"
            f"- id: TW:WRONG:{OTHER}\n"
            "  title: Malformed definition\n",
        )
        result = self.stable_cli("extract", code=1)
        data = self.read_json(result)
        self.assertEqual(data["malformed_tokens"], [
            {"raw": f"TW:WRONG:{CHILD}", "file": file, "line": 3},
            {"raw": f"TW:WRONG:{PARENT}", "file": file, "line": 4},
            {"raw": "TW:VER:short", "file": file, "line": 5},
            {"raw": f"TW:WRONG:{OTHER}", "file": file, "line": 6},
        ])
        for line in (3, 4, 5, 6):
            self.assert_diagnostic(result, "E_MALFORMED_TOKEN", file=file, line=line)


class TextExtraction(TracewerkTest):
    def test_all_roles_and_malformed_tokens_without_writes(self):
        """REQ-0003"""
        self.workspace.manifest(source("text", "src", "**/*.txt"))
        first = "src/deep/source.txt"
        second = "src/empty.txt"
        self.workspace.write(
            first,
            f"TW:DEF:{PARENT}\n\n"
            f"TW:REF:{PARENT}\nTW_ARCH_{PARENT}\n"
            f"TW:IMPL:{PARENT}\n_TW_VER_{PARENT}\n"
            f"TW_TIMEOUT TW:BAD:{PARENT}\nTW_IMPL_short\n",
        )
        self.workspace.write(second, "")
        before = {name: hashlib.sha256(data).digest()
                  for name, data in self.workspace.files().items()}
        data = self.read_json(self.stable_cli("extract", code=1))
        self.assertEqual([(r["id"], r["title"], r["description"], r["file"], r["line"])
                          for r in data["requirements"]], [(PARENT, "", "", first, 1)])
        self.assertEqual([item for item in data["links"] if item["role"] != "DEF"], [
            link("ARCH", PARENT, first, 4),
            link("IMPL", PARENT, first, 5),
            link("REF", PARENT, first, 3),
            link("VER", PARENT, first, 6),
        ])
        self.assertEqual(data["malformed_tokens"], [
            {"raw": f"TW:BAD:{PARENT}", "file": first, "line": 7},
            {"raw": "TW_IMPL_short", "file": first, "line": 8},
        ])
        self.assertEqual({name: hashlib.sha256(data).digest()
                          for name, data in self.workspace.files().items()}, before)


class JunitExtraction(TracewerkTest):
    def test_nested_and_single_suites_with_all_outcomes_and_token_carriers(self):
        """REQ-0004"""
        self.workspace.manifest(source("junit", "reports", "*.xml"))
        nested = "reports/nested.xml"
        single = "reports/single.xml"
        name = f"pass_TW_VER_{CHILD}"
        self.workspace.write(
            nested,
            "<testsuites>\n<testsuites><testsuite>\n"
            f'<testcase classname="b" name="{name}"><properties>'
            f'<property name="TW:VER:{PARENT}" value="TW:VER:{CHILD}"/>'
            "</properties></testcase>\n"
            f'<testcase classname="a" name="skipped"><skipped/><system-out>'
            f"TW:VER:{OTHER}</system-out></testcase>\n"
            f'<testcase classname="a" name="failed"><failure/><properties>'
            f'<property name="verification" value="TW:VER:{PARENT}"/>'
            "</properties></testcase>\n"
            "</testsuite></testsuites>\n</testsuites>\n",
        )
        self.workspace.write(
            single,
            "<testsuite>\n"
            f'<testcase name="errored"><error/><system-out>TW:VER:{CHILD}'
            "</system-out></testcase>\n"
            "</testsuite>\n",
        )
        data = self.read_json(self.stable_cli("extract"))
        self.assertEqual(data["test_results"], [
            testcase("", "errored", "errored", [CHILD], single, 2),
            testcase("a", "failed", "failed", [PARENT], nested, 5),
            testcase("a", "skipped", "skipped", [OTHER], nested, 4),
            testcase("b", name, "passed", [PARENT, CHILD], nested, 3),
        ])
        self.assertEqual(data["malformed_tokens"], [])

    def test_malformed_tokens_in_junit_carriers(self):
        """REQ-0004"""
        self.workspace.manifest(source("junit", "reports", "*.xml"))
        file = "reports/tokens.xml"
        self.workspace.write(
            file,
            "<testsuite>\n"
            '<testcase name="TW_VER_short"/>\n'
            '<testcase name="properties"><properties>'
            '<property name="verification" value="TW:VER:short"/>'
            '</properties></testcase>\n'
            f'<testcase name="output"><system-out>TW:WRONG:{PARENT}'
            "</system-out></testcase>\n"
            "</testsuite>\n",
        )
        result = self.stable_cli("extract", code=1)
        self.assertEqual(self.read_json(result)["malformed_tokens"], [
            {"raw": "TW_VER_short", "file": file, "line": 2},
            {"raw": "TW:VER:short", "file": file, "line": 3},
            {"raw": f"TW:WRONG:{PARENT}", "file": file, "line": 4},
        ])
        for line in (2, 3, 4):
            self.assert_diagnostic(result, "E_MALFORMED_TOKEN", file=file, line=line)


class IntermediateFiles(TracewerkTest):
    def test_extract_roundtrip_and_file_output(self):
        """REQ-0006"""
        manifest = self.workspace.manifest(source("text", "src", "*.txt"))
        self.workspace.write("src/defs.txt", f"TW:DEF:{CHILD}\nTW:DEF:{PARENT}\n")
        before = self.workspace.files()
        extracted = self.stable_cli("extract")
        data = self.read_json(extracted)
        self.assertEqual(set(data), set(intermediate(malformed_tokens=[], warnings=[])))
        self.assertEqual(data["schema_version"], 1)
        self.assertEqual([(r["id"], r["file"], r["line"]) for r in data["requirements"]], [
            (PARENT, "src/defs.txt", 2), (CHILD, "src/defs.txt", 1),
        ])
        output = self.run_cli("extract", "--out", "intermediate.json")
        self.assertEqual(output.stdout, b"")
        self.assertEqual((self.workspace.path / "intermediate.json").read_bytes(),
                         extracted.stdout)
        commands = [
            (("check", "--format", "json"), 1),
            (("impact", PARENT, "--format", "json"), 0),
        ]
        direct = [self.run_cli(*args, code=code) for args, code in commands]
        self.assertEqual(self.workspace.files(), before | {"intermediate.json": extracted.stdout})
        manifest.unlink()
        self.workspace.write("src/defs.txt", b"\xff")
        for (args, code), expected in zip(commands, direct):
            with self.subTest(command=args[0]):
                result = self.stable_cli(*args, "--intermediate", "intermediate.json", code=code)
                self.assertEqual((result.stdout, result.stderr),
                                 (expected.stdout, expected.stderr))

    def test_merge_external_files_without_diagnostic_arrays(self):
        """REQ-0006"""
        self.workspace.write_json(
            "child.json", intermediate(
                [requirement(CHILD, "reqs/child.md", 2, title="Child")],
                [link("REF", PARENT, "reqs/child.md", 3, CHILD)],
            ),
        )
        self.workspace.write_json(
            "parent.json", intermediate([requirement(PARENT, "reqs/parent.md", 1, title="Parent")]),
        )
        inputs = ("--intermediate", "child.json", "--intermediate", "parent.json")
        reverse_inputs = (*inputs[2:], *inputs[:2])
        for command, code in ((("check",), 1), (("impact", PARENT), 0)):
            with self.subTest(command=command[0]):
                first = self.run_cli(*command, "--format", "json", *inputs, code=code)
                reverse = self.run_cli(*command, "--format", "json", *reverse_inputs, code=code)
                self.assertEqual((first.stdout, first.stderr), (reverse.stdout, reverse.stderr))
                data = self.read_json(first)
                if command[0] == "check":
                    self.assertEqual([r["id"] for r in data["requirements"]], [PARENT, CHILD])
                    self.assertEqual(data["warnings"], [])
                    self.assertEqual(data["violations"], [])
                else:
                    self.assertEqual([r["id"] for r in data["downstream"]], [CHILD])
        self.workspace.manifest(
            source("yaml", "missing", "*.yaml"), coverage_threshold=1, gate_mode="advisory",
            policies_dir="policies", name="settings.toml",
        )
        self.workspace.write(f"policies/{PARENT}.toml", b"\xff")
        result = self.stable_cli(
            "check", "--format", "json", *inputs, "--manifest", "settings.toml",
        )
        report = self.read_json(result)
        self.assertEqual((report["coverage_threshold"], report["gate_mode"]), (1, "advisory"))
        self.assertEqual(report["requirements"][0]["title"], "Parent")
        self.assert_diagnostic(result, "W_COVERAGE_ADVISORY")

    def test_empty_and_duplicate_intermediate_files(self):
        """REQ-0006"""
        self.workspace.write_json("empty.json", intermediate())
        result = self.stable_cli("check", "--intermediate", "empty.json", "--format", "json")
        self.assertEqual(self.read_json(result)["requirements"], [])
        self.assert_diagnostic(result, "W_EMPTY_REQUIREMENTS")

        for file in ("a", "b"):
            self.workspace.write_json(
                f"{file}.json", intermediate([
                    requirement(PARENT, f"docs/{file}.md", 1, title="Parent"),
                ]),
            )
        result = self.stable_cli(
            "check", "--intermediate", "a.json", "--intermediate", "b.json", code=1,
        )
        self.assert_diagnostic(result, "E_DUPLICATE_DEF", mentions=(PARENT, '("Parent")'))

    def test_each_external_file_requires_supported_schema(self):
        """REQ-0006 REQ-0014"""
        self.workspace.write_json("good.json", intermediate())
        for data in (
            intermediate() | {"schema_version": 2},
            *({key: value for key, value in intermediate().items() if key != missing}
              for missing in ("schema_version", "requirements", "links", "test_results")),
        ):
            with self.subTest(document=data):
                self.workspace.write_json("bad.json", data)
                result = self.stable_cli(
                    "check", "--intermediate", "good.json", "--intermediate", "bad.json", code=2,
                )
                self.assert_diagnostic(result, "E_PARSE", file="bad.json")
