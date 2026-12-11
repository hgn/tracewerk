#!/usr/bin/env python3
"""Run the Linux x86_64 CLI benchmark for REQ-0036 against a release binary."""

import argparse
import os
import platform
import random
import statistics
import subprocess
import tempfile
import time
from pathlib import Path


def populate(workspace):
    randomizer = random.Random(20261210)
    ids = [f"{index + 1:016X}" for index in range(10_000)]
    randomizer.shuffle(ids)
    parents, leaves = ids[:2000], ids[2000:]
    manifest = []
    for kind, suffix in (("yaml", "yaml"), ("markdown", "md"),
                         ("text", "txt"), ("junit", "xml")):
        (workspace / kind).mkdir()
        manifest.append(
            f'[[sources]]\nname = "{kind}"\nkind = "{kind}"\nroot = "{kind}"\n'
            f'include = ["**/*.{suffix}"]\nexclude = []\n'
        )
    (workspace / "tracewerk.toml").write_text("\n".join(manifest), encoding="utf-8")

    def write(kind, index, suffix, text):
        (workspace / kind / f"{index:04}.{suffix}").write_text(text, encoding="utf-8")

    for batch in range(100):
        start = batch * 20
        write("yaml", batch, "yaml", "".join(
            f'- id: "{req_id}"\n  title: Parent {req_id}\n'
            for req_id in parents[start:start + 20]
        ))
    for batch in range(400):
        start = batch * 20
        write("markdown", batch, "md", "".join(
            f"# TW:DEF:{leaves[index]} Leaf {leaves[index]}\n"
            "The system records the measurement for each observation and keeps the original "
            "result available for later verification.\n"
            f"TW:REF:{parents[index % len(parents)]}\n\n"
            for index in range(start, start + 20)
        ))
    for index in range(4900):
        refs = leaves[index * 2:index * 2 + 2] if index < 4000 else randomizer.sample(leaves, 2)
        source = "".join(f"TW:IMPL:{req_id}\n" for req_id in refs)
        if index % 10 == 0:
            source += f"TW:ARCH:{randomizer.choice(parents)}\n"
        source += ("The source file implements the required measurement.\n" * 28)
        write("text", index, "txt", source)
    for batch in range(100):
        start = batch * 80
        tests = []
        for req_id in leaves[start:start + 80]:
            token = f"TW_VER_{req_id}"
            if len(tests) % 2 == 0:
                tests.append(f'<testcase classname="Reference" name="{token}"/>\n')
            else:
                tests.append(
                    f'<testcase classname="Reference" name="verifies_{req_id}">'
                    f'<properties><property name="trace" value="{token}"/></properties>'
                    '</testcase>\n'
                )
        write("junit", batch, "xml", "<testsuite>\n" + "".join(tests) + "</testsuite>\n")


def measure(binary, directory):
    workspace = directory / "workspace"
    workspace.mkdir()
    populate(workspace)
    reports = (directory / "report.json", directory / "report.md")
    args = [str(binary), "check", "--json-out", str(reports[0]), "--md-out", str(reports[1])]
    cpus = os.sched_getaffinity(0)
    if len(cpus) < 4:
        raise SystemExit("The reference benchmark requires at least four available CPUs")
    timings = {"one worker": [], "all cores": []}
    reference = None
    try:
        for run in range(6):
            for label, affinity in (("one worker", {min(cpus)}), ("all cores", cpus)):
                os.sched_setaffinity(0, affinity)
                start = time.perf_counter()
                subprocess.run(args, cwd=workspace, check=True, capture_output=True, timeout=30)
                elapsed = time.perf_counter() - start
                if run:
                    timings[label].append(elapsed)
                outputs = tuple(report.read_bytes() for report in reports)
                if reference is None:
                    reference = outputs
                elif outputs != reference:
                    raise SystemExit(f"Report bytes differ on {label}, run {run + 1}")
    finally:
        os.sched_setaffinity(0, cpus)

    medians = {label: statistics.median(times) for label, times in timings.items()}
    speedup = medians["one worker"] / medians["all cores"]
    print(f"One worker median {medians['one worker'] * 1000:.2f} ms")
    print(f"All {len(cpus)} cores median {medians['all cores'] * 1000:.2f} ms")
    print(f"Speedup {speedup:.2f}x with byte-identical JSON and Markdown reports")
    minimum_speedup = 1.5
    if speedup < minimum_speedup:
        raise SystemExit(f"Speedup is below {minimum_speedup:.1f}x")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path, help="Path to the release tracewerk executable")
    args = parser.parse_args()
    if platform.system() != "Linux" or platform.machine() != "x86_64":
        parser.error("The reference benchmark requires Linux x86_64")
    with tempfile.TemporaryDirectory(prefix="tracewerk-benchmark-") as temporary:
        measure(args.binary.resolve(strict=True), Path(temporary))


if __name__ == "__main__":
    main()
