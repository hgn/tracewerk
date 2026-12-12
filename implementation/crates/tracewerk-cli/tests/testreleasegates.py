"""Regression tests for the release gates."""

import os
import unittest
from pathlib import Path
from subprocess import CompletedProcess
from tempfile import TemporaryDirectory
from unittest.mock import patch

from release_gates import verify_speed


class VerifySpeedTests(unittest.TestCase):
    def test_one_cpu_run_missing_json(self):
        """REQ-0036. Reject a timed one-CPU run that omits its JSON report."""
        self.assert_missing_report(3, "report.json")

    def test_all_core_run_missing_markdown(self):
        """REQ-0036. Reject a timed all-core run that omits its Markdown report."""
        self.assert_missing_report(4, "report.md")

    def assert_missing_report(self, omitted_run, omitted_report):
        reports = {
            "--json-out": b'{"summary": {"total": 10000}}',
            "--md-out": b"# Benchmark report\n",
        }
        run_number = 0

        def run(args, workspace):
            nonlocal run_number
            run_number += 1
            for flag, content in reports.items():
                path = workspace / args[args.index(flag) + 1]
                if run_number != omitted_run or path.name != omitted_report:
                    path.write_bytes(content)
            return CompletedProcess(args, 0)

        with (
            TemporaryDirectory() as temporary,
            patch("release_gates.reference_workspace"),
            patch("release_gates.os.sched_getaffinity", return_value={0, 1, 2, 3}),
            patch("release_gates.run", side_effect=run),
            patch("release_gates.time.monotonic", side_effect=[0, 2, 2, 3] * 6),
        ):
            workspace = Path(temporary)
            with self.assertRaises(FileNotFoundError) as raised:
                verify_speed(Path("tracewerk"), workspace)
            self.assertEqual(raised.exception.filename, os.fspath(workspace / omitted_report))
            self.assertEqual(run_number, omitted_run)
