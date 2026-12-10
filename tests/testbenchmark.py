import hashlib
import os
import random
import statistics
import subprocess
import time

from workspace import Workspace, manifest, put


def reference_workspace(root):
    rng = random.Random(20261210)
    ids = [f"0A001{value:011X}" for value in rng.sample(range(1 << 44), 10_000)]
    parents, leaves = ids[:2000], ids[2000:]
    manifest(root, "yaml", "markdown", "text", "junit")
    for start in range(0, len(parents), 20):
        entries = [f'  - id: "{item}"\n    title: System {item}\n'
                   for item in parents[start:start + 20]]
        put(root, f"requirements/system-{start}.yaml", "requirements:\n" + "".join(entries))
    for start in range(0, len(leaves), 20):
        blocks = []
        for offset, item in enumerate(leaves[start:start + 20], start=start):
            parent = parents[offset % len(parents)]
            blocks.append(f"# TW:DEF:{item} Recovery {item}\n"
                          "The workspace supports local recovery. "
                          "A check records the result for each requirement in the report.\n"
                          f"TW:REF:{parent}\n")
        put(root, f"docs/recovery-{start}.md", "".join(blocks))

    implementations = leaves + rng.sample(leaves, 1800)
    rng.shuffle(implementations)
    architecture = set(rng.sample(range(4900), 490))
    for index in range(4900):
        first, second = implementations[2 * index:2 * index + 2]
        tokens = f"TW:IMPL:{first}\nTW:IMPL:{second}\n"
        if index in architecture:
            tokens += f"TW:ARCH:{rng.choice(parents)}\n"
        put(root, f"src/file-{index}.txt", tokens + "Local implementation.\n" * 70)
    for start in range(0, len(leaves), 80):
        cases = [f'<testcase classname="Recovery" name="TW_VER_{item}"/>\n'
                 for item in leaves[start:start + 80]]
        put(root, f"results/suite-{start}.xml", "<testsuite>\n" + "".join(cases) + "</testsuite>\n")
    return ids


class Benchmark(Workspace):
    def test_reference_workspace(self):
        workspace = self.root / "workspace"
        ids = reference_workspace(workspace)
        sources = set(workspace.rglob("*"))
        expected = None
        elapsed = []
        for run in range(6):
            output = self.root / f"run-{run}"
            output.mkdir()
            env = dict(os.environ, HOME=str(output), XDG_CACHE_HOME=str(output),
                       TMPDIR=str(output), LC_ALL="C")
            json_path = output / "report.json"
            md_path = output / "report.md"
            command = [self.binary, "check", "--json-out", json_path, "--md-out", md_path]
            start = time.perf_counter()
            result = subprocess.run(command, cwd=workspace, capture_output=True, env=env,
                                    timeout=60, check=False)
            duration = time.perf_counter() - start
            self.assertEqual(result.returncode, 0,
                             f"Reference workspace check exited {result.returncode} on run {run}")
            self.assertEqual(set(workspace.rglob("*")), sources,
                             "Reference workspace gained or lost files during the check")
            self.assertTrue(json_path.is_file() and md_path.is_file(),
                            "Reference workspace check did not create both reports")
            json_bytes, markdown = json_path.read_bytes(), md_path.read_bytes()
            hashes = (hashlib.sha256(json_bytes).digest(), hashlib.sha256(markdown).digest())
            if run == 0:
                document = self.document(json_bytes)
                records = self.by_id(document, *ids)
                self.assertTrue(all(row.get("covered") is True for row in records.values()),
                                "The reference workspace report lost requirement coverage")
                self.assertEqual(document.get("summary", {}).get("covered"), len(ids),
                                 "The reference workspace summary lost covered requirements")
                self.assertTrue(b"# Tracewerk Traceability Report" in markdown and
                                ids[0].encode() in markdown and ids[-1].encode() in markdown,
                                "Reference workspace Markdown omitted its requirement matrix")
                expected = hashes
            else:
                self.assertEqual(hashes, expected, f"Reference reports changed on warm run {run}")
                elapsed.append(duration)
        median = statistics.median(elapsed)
        self.assertLess(median, 3.0, f"Reference workspace median was {median:.6f}s, limit < 3.0s")
