import re

from helpers import CHILD, OTHER, PARENT, UNKNOWN, TracewerkTest, source


class ManifestAndPolicies(TracewerkTest):
    def test_manifest_defaults_and_explicit_gate_settings(self):
        """REQ-0011"""
        self.workspace.manifest(source("text", "src", "*.txt"))
        self.workspace.write("src/defs.txt", f"TW:DEF:{PARENT}\n")
        self.workspace.write(f".tracewerk/policies/{PARENT}.toml", 'title = "Default title"\n')
        result = self.stable_cli("check", "--format", "json", code=1)
        data = self.read_json(result)
        self.assertEqual((data["coverage_threshold"], data["gate_mode"]), (100, "strict"))
        self.assertEqual([(r["id"], r["title"]) for r in data["requirements"]],
                         [(PARENT, "Default title")])

        self.workspace.manifest(
            source("markdown", "docs", "*.md"), source("text", "src", "*.txt"),
            coverage_threshold=25.5, gate_mode="advisory", policies_dir="métadata",
            name="custom.toml",
        )
        self.workspace.write("docs/other.md", f"# TW:DEF:{OTHER} Other\n")
        self.workspace.write(f"métadata/{PARENT}.toml", 'title = "Custom title"\n')
        result = self.stable_cli("check", "--format", "json", "--manifest", "custom.toml")
        data = self.read_json(result)
        self.assertEqual((data["coverage_threshold"], data["gate_mode"]), (25.5, "advisory"))
        self.assertEqual([(r["id"], r["title"], r["file"]) for r in data["requirements"]], [
            (PARENT, "Custom title", "src/defs.txt"), (OTHER, "Other", "docs/other.md"),
        ])

    def test_merge_identical_fields_and_disjoint_attributes(self):
        """REQ-0012"""
        self.workspace.manifest(source("yaml", "specs", "*.yaml"))
        file = "specs/requirements.yaml"
        self.workspace.write(
            file,
            f"- id: {PARENT}\n"
            "  title: Parent\n"
            "  attributes:\n"
            "    owner: operations\n"
            f"- id: {CHILD}\n"
            "  title: Child\n",
        )
        self.workspace.write(
            f".tracewerk/policies/{PARENT}.toml",
            'title = "Parent"\nstatus = "waived"\nrationale = "Manual verification"\n'
            'coverage = "any"\nnote = "See evidence"\n'
            '[attributes]\nzone = "edge"\nowner = "operations"\n',
        )
        self.workspace.write(f".tracewerk/policies/{CHILD}.toml", "")
        result = self.stable_cli("extract")
        parent, child = self.read_json(result)["requirements"]
        self.assertEqual(parent["title"], "Parent")
        self.assertEqual(parent["status"], "waived")
        self.assertEqual(parent["rationale"], "Manual verification")
        self.assertEqual(parent["coverage_rule"], "any")
        self.assertEqual(parent["note"], "See evidence")
        self.assertEqual(parent["attributes"], {"owner": "operations", "zone": "edge"})
        self.assertEqual((parent["file"], parent["line"]), (file, 1))
        self.assertEqual((child["title"], child["status"], child["coverage_rule"]),
                         ("Child", "active", "all"))

    def test_conflicts_in_each_policy_field(self):
        """REQ-0012"""
        self.workspace.manifest(source("markdown", "docs", "*.md"))
        self.workspace.write(
            "docs/requirement.md",
            f"# TW:DEF:{PARENT} Parent\n"
            "status: active\nrationale: Retained\ncoverage: all\n"
            "note: Source note\nattr.owner: operations\n",
        )
        file = f".tracewerk/policies/{PARENT}.toml"
        for content in (
            'title = "Other title"\n', 'status = "waived"\n', 'rationale = "Policy rationale"\n',
            'coverage = "any"\n', 'note = "Policy note"\n', '[attributes]\nowner = "testing"\n',
        ):
            with self.subTest(content=content):
                policy = self.workspace.write(file, content)
                result = self.stable_cli("extract", code=2)
                self.assert_diagnostic(result, "E_POLICY_CONFLICT", mentions=(PARENT,))
                self.assertRegex(
                    result.stderr.decode("utf-8"),
                    rf"E_POLICY_CONFLICT: (docs/requirement\.md|{re.escape(file)})(:[0-9]+)?: ",
                )
                self.assertEqual(policy.read_bytes(), content.encode("utf-8"))

    def test_invalid_policy_file(self):
        """REQ-0012"""
        self.workspace.manifest(source("text", "src", "*.txt"), coverage_threshold=0)
        self.workspace.write("src/defs.txt", f"TW:DEF:{PARENT}\n")
        file = f".tracewerk/policies/{UNKNOWN}.toml"
        self.workspace.write(file, "note = [\n")
        invalid = self.stable_cli("extract", code=2)
        self.assert_diagnostic(invalid, "E_PARSE", file=file)

    def test_orphaned_policy_file(self):
        """REQ-0017"""
        self.workspace.manifest(source("text", "src", "*.txt"), coverage_threshold=0)
        self.workspace.write("src/defs.txt", f"TW:DEF:{PARENT}\n")
        file = f".tracewerk/policies/{UNKNOWN}.toml"
        self.workspace.write(file, 'note = "No matching definition"\n')
        orphan = self.stable_cli("check", code=1)
        self.assert_diagnostic(orphan, "E_UNRESOLVED_REF", file=file, mentions=(UNKNOWN,))


class GraphIntegrity(TracewerkTest):
    def test_collects_and_sorts_all_structural_violations(self):
        """REQ-0017"""
        self.workspace.manifest(
            source("markdown", "docs", "*.md"), source("text", "src", "*.txt"),
            coverage_threshold=0,
        )
        duplicate = "docs/duplicate.md"
        cycle = "docs/cycle.md"
        code = "src/code.txt"
        self.workspace.write(duplicate, f"# TW:DEF:{CHILD} Child\n# TW:DEF:{CHILD} Child\n")
        self.workspace.write(cycle, f"# TW:DEF:{PARENT} Parent\nTW:REF:{PARENT}\n")
        self.workspace.write(
            code, f"TW:VER:{UNKNOWN}\nTW:BAD:{PARENT}\n" + "\n" * 7
            + f"TW:BAD:{CHILD}\n",
        )
        result = self.stable_cli("check", "--format", "json", code=1)
        for error, file, line, mentions in (
            ("E_DUPLICATE_DEF", duplicate, 2, (CHILD, '("Child")')),
            ("E_MALFORMED_TOKEN", code, 2, (PARENT,)),
            ("E_MALFORMED_TOKEN", code, 10, (CHILD,)),
            ("E_REFINEMENT_CYCLE", cycle, 2, (PARENT, '("Parent")')),
            ("E_UNRESOLVED_REF", code, 1, (UNKNOWN,)),
        ):
            self.assert_diagnostic(result, error, file=file, line=line, mentions=mentions)
        report = self.read_json(result)
        keys = [
            (v["code"], v["file"], v["line"], v["target_id"] or "", v["message"])
            for v in report["violations"]
        ]
        self.assertEqual(keys, sorted(keys))
        self.assertEqual({key[0] for key in keys}, {
            "E_DUPLICATE_DEF", "E_MALFORMED_TOKEN", "E_REFINEMENT_CYCLE", "E_UNRESOLVED_REF",
        })
        lines = [line for line in result.stderr.decode("utf-8").splitlines()
                 if line.startswith("ERROR: ")]
        self.assertEqual(lines, [
            f"ERROR: {error}: {file}:{line}: {message}" for error, file, line, _, message in keys
        ])

    def test_missing_targets_across_nondefinition_roles(self):
        """REQ-0017"""
        self.workspace.manifest(
            source("text", "src", "*.txt"), source("yaml", "docs", "*.yaml"),
            source("junit", "reports", "*.xml"), coverage_threshold=0,
        )
        self.workspace.write(
            "src/links.txt", "".join(f"TW:{role}:{UNKNOWN}\n"
                                     for role in ("REF", "ARCH", "IMPL", "VER")),
        )
        self.workspace.write(
            "docs/requirement.yaml",
            f"- id: {PARENT}\n  title: Parent\n  refines:\n    - {UNKNOWN}\n",
        )
        self.workspace.write(
            "reports/test.xml",
            f'<testsuite>\n<testcase name="TW_VER_{UNKNOWN}"/>\n</testsuite>\n',
        )
        result = self.stable_cli("check", "--format", "json", code=1)
        self.assertEqual(
            [(v["code"], v["file"], v["line"], v["target_id"])
             for v in self.read_json(result)["violations"]],
            [("E_UNRESOLVED_REF", file, line, UNKNOWN)
             for file, line in (
                 ("docs/requirement.yaml", 4), ("reports/test.xml", 2),
                 ("src/links.txt", 1), ("src/links.txt", 2),
                 ("src/links.txt", 3), ("src/links.txt", 4),
             )],
        )

    def test_deprecated_targets_require_deprecated_sources(self):
        """REQ-0018"""
        self.workspace.manifest(
            source("markdown", "docs", "*.md"), source("text", "src", "*.txt"),
            source("junit", "reports", "*.xml"), coverage_threshold=0,
        )
        self.workspace.write(
            "docs/deprecated.md",
            f"# TW:DEF:{PARENT} Parent\nstatus: deprecated\nrationale: Superseded\n"
            f"# TW:DEF:{OTHER} Other\nstatus: deprecated\nrationale: Superseded\nTW:REF:{PARENT}\n",
        )
        req = self.workspace.write("docs/child.md", "")
        code = self.workspace.write("src/links.txt", "")
        report = self.workspace.write("reports/test.xml", "<testsuite/>\n")
        baseline = self.stable_cli("check", "--format", "json")
        self.assertEqual(self.read_json(baseline)["violations"], [])
        for status in ("active", "waived"):
            with self.subTest(status=status):
                req.write_text(
                    f"# TW:DEF:{CHILD} Child\nstatus: {status}\nrationale: Recorded\n"
                    f"TW:REF:{PARENT}\n", encoding="utf-8",
                )
                code.write_text(f"TW:IMPL:{PARENT}\n", encoding="utf-8")
                report.write_text(
                    f'<testsuite>\n<testcase name="TW_VER_{PARENT}"/>\n</testsuite>\n',
                    encoding="utf-8",
                )
                result = self.stable_cli("check", "--format", "json", code=1)
                expected = [("docs/child.md", 4), ("reports/test.xml", 2), ("src/links.txt", 1)]
                for file, line in expected:
                    self.assert_diagnostic(
                        result, "E_DEPRECATED_REF", file=file, line=line,
                        mentions=(PARENT, '("Parent")'),
                    )
                self.assertEqual(
                    [(v["code"], v["file"], v["line"], v["target_id"])
                     for v in self.read_json(result)["violations"]],
                    [("E_DEPRECATED_REF", file, line, PARENT) for file, line in expected],
                )

    def test_failed_or_errored_linked_testcases_on_active_and_waived_requirements(self):
        """REQ-0019"""
        self.workspace.manifest(
            source("markdown", "docs", "*.md"), source("junit", "reports", "*.xml"),
            gate_mode="advisory", coverage_threshold=0,
        )
        self.workspace.write(
            "docs/reqs.md",
            f"# TW:DEF:{PARENT} Parent\n"
            f"# TW:DEF:{CHILD} Child\nstatus: waived\nrationale: Manual evidence\n",
        )
        file = "reports/tests.xml"
        outcomes = [
            ("failure", PARENT, "active-failure"), ("error", PARENT, "active-error"),
            ("failure", CHILD, "waived-failure"), ("error", CHILD, "waived-error"),
        ]
        harmless = (
            '<testcase classname="Suite" name="unlinked"><failure/></testcase>\n'
            f'<testcase classname="Suite" name="TW_VER_{CHILD}"><skipped/></testcase>\n'
        )
        self.workspace.write(file, f"<testsuite>\n{harmless}</testsuite>\n")
        result = self.stable_cli("check", "--format", "json")
        self.assertEqual(self.read_json(result)["violations"], [])
        self.workspace.write(
            file, "<testsuite>\n" + harmless + "".join(
                f'<testcase classname="Suite" name="{name} TW_VER_{target}">'
                f'<{outcome}/></testcase>\n'
                for outcome, target, name in outcomes
            ) + "</testsuite>\n",
        )
        result = self.stable_cli("check", "--format", "json", code=1)
        for line, (_, target, name) in enumerate(outcomes, 4):
            self.assert_diagnostic(
                result, "E_TEST_FAILED", file=file, line=line, mentions=(target, name),
            )
        report = self.read_json(result)
        self.assertEqual([(r["id"], r["verification_state"]) for r in report["requirements"]],
                         [(PARENT, "failed"), (CHILD, "failed")])
        self.assertTrue(report["requirements"][1]["covered"])
        self.assertEqual([(v["code"], v["line"]) for v in report["violations"]],
                         [("E_TEST_FAILED", line) for line in range(4, 8)])


class CoverageGate(TracewerkTest):
    def test_strict_advisory_empty_and_exact_threshold_cases(self):
        """REQ-0026"""
        self.workspace.write(
            "docs/requirements.md",
            f"# TW:DEF:{PARENT} Parent\nstatus: waived\nrationale: Manual evidence\n"
            f"# TW:DEF:{CHILD} Child\n"
            f"# TW:DEF:{OTHER} Other\n",
        )
        for mode, threshold, code in (
            ("strict", 33.33, 0), ("strict", 33.333, 0), ("strict", 33.3334, 1),
            ("strict", 0, 0), ("strict", 100, 1), ("advisory", 100, 0),
        ):
            with self.subTest(mode=mode, threshold=threshold):
                self.workspace.manifest(
                    source("markdown", "docs", "*.md"),
                    gate_mode=mode, coverage_threshold=threshold,
                )
                result = self.stable_cli("check", "--format", "json", code=code)
                data = self.read_json(result)
                self.assertEqual(data["status"], "fail" if code else "pass")
                self.assertEqual(data["summary"]["covered"], 1)
                self.assertEqual(data["summary"]["coverage_percent"], 33.33)
                self.assertEqual(data["violations"], [])
                if mode == "advisory":
                    self.assert_diagnostic(result, "W_COVERAGE_ADVISORY", mentions=("33.33",))
                else:
                    self.assertNotIn(b"W_COVERAGE_ADVISORY", result.stderr)
        self.workspace.write("docs/requirements.md", "")
        self.workspace.manifest(source("markdown", "docs", "*.md"))
        result = self.stable_cli("check", "--format", "json")
        self.assertEqual(self.read_json(result)["summary"]["coverage_percent"], 100)
        self.assert_diagnostic(result, "W_EMPTY_REQUIREMENTS")

    def test_advisory_does_not_allow_graph_or_input_errors(self):
        """REQ-0026"""
        self.workspace.manifest(
            source("text", "src", "*.txt"), gate_mode="advisory", coverage_threshold=100,
        )
        self.workspace.write("src/main.txt", f"TW:DEF:{PARENT}\nTW:ARCH:{UNKNOWN}\n")
        result = self.stable_cli("check", "--format", "json", code=1)
        self.assertEqual(self.read_json(result)["status"], "fail")
        self.assert_diagnostic(result, "E_UNRESOLVED_REF", file="src/main.txt", line=2)
        self.workspace.write("src/bad.txt", b"\xff")
        result = self.stable_cli("check", "--format", "json", code=2)
        self.assert_diagnostic(result, "E_UTF8", file="src/bad.txt")
        self.assertNotIn(b"E_UNRESOLVED_REF", result.stderr)
