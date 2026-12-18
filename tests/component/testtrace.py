from helpers import REPO, TracewerkTest


class TraceQuery(TracewerkTest):
    def test_northline_focus_and_evidence(self):
        """REQ-0134"""
        focus = "002072C6FE034A0E"
        manifest = REPO / "tests/scenarios/northline/workspace/tracewerk.toml"
        result = self.run_cli(
            "query", "trace", focus, "--depth", "1", "--direction", "both",
            "--manifest", manifest,
        )
        trace = self.read_json(result)
        self.assertEqual(trace["focus_id"], focus)
        self.assertEqual(str(trace["depth"]), "1")
        edges = {(edge["role"], edge["source"], edge["target"]) for edge in trace["edges"]}
        for role, target in (
            ("REF", "E53F9644B39E4DF2"),
            ("ARCH", "ARCH:architecture/scheduler.md:3"),
            ("IMPL", "IMPL:src/dispatch.py:1"),
        ):
            self.assertIn((role, focus, target), edges)
        for role in ("VER", "JUNIT"):
            self.assertTrue(any(r == role and source == focus for r, source, _ in edges), edges)
