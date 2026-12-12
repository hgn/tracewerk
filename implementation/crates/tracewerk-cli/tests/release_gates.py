#!/usr/bin/env python3
"""Run the release gates against the built Linux x86_64 tracewerk binary."""

import argparse
import json
import os
from pathlib import Path
import platform
import random
import re
import shutil
import socket
import statistics
import subprocess
import sys
import tempfile
import time


PARENT = "A000000000000001"
CHILD = "A000000000000002"


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def run(args, cwd, *, code=0, env=None):
    result = subprocess.run(args, cwd=cwd, env=env, capture_output=True, timeout=60)
    if result.returncode != code:
        raise RuntimeError(
            f"{args} exited {result.returncode} (expected {code})\n"
            f"{result.stdout.decode(errors='replace')}\n{result.stderr.decode(errors='replace')}"
        )
    return result


def write(workspace, path, text):
    target = workspace / path
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(text, encoding="utf-8", newline="\n")


def manifest(workspace, *sources):
    write(workspace, "tracewerk.toml", "".join(
        f'[[sources]]\nname = "{root}"\nkind = "{kind}"\nroot = "{root}"\n'
        f'include = ["{pattern}"]\n'
        for kind, root, pattern in sources
    ))


def report_fixture(workspace):
    manifest(workspace, ("markdown", "requirements", "**/*.md"), ("junit", "tests", "*.xml"))
    write(workspace, "requirements/parent.md", f"# TW:DEF:{PARENT} Parent\n")
    write(workspace, "requirements/nested/child.md",
          f"# TW:DEF:{CHILD} Child\nTW:REF:{PARENT}\nTW:IMPL:{CHILD}\n")
    write(workspace, "tests/pass.xml",
          f'<testsuite>\n<testcase name="TW_VER_{CHILD}"/>\n</testsuite>\n')


def verify_reports(binary, workspace):
    """REQ-0034, REQ-0035. Verify the file output and report paths and metadata."""
    report_fixture(workspace)
    extracted = run([binary, "extract"], workspace)
    saved = run([binary, "extract", "--out", "intermediate.json"], workspace)
    require(not saved.stdout and not saved.stderr, "unexpected extract --out output")
    require((workspace / "intermediate.json").read_bytes() == extracted.stdout,
            "extract --out bytes differ from stdout")
    checked = run([binary, "check", "--format", "json"], workspace)
    impact = run([binary, "impact", CHILD, "--format", "json"], workspace)
    hostname = json.dumps(socket.gethostname()).encode()
    for result, keys in (
        (extracted, "schema_version requirements links test_results malformed_tokens warnings"),
        (checked, "schema_version status gate_mode coverage_threshold summary "
                  "requirements violations warnings"),
        (impact, "schema_version query_ids direction upstream downstream "
                 "arch_links impl_links ver_links"),
    ):
        report = json.loads(result.stdout)
        require(set(report) == set(keys.split()) and report["schema_version"] == 1,
                "unexpected report metadata")
        require(not result.stderr and str(workspace).encode() not in result.stdout
                and hostname not in result.stdout,
                "unexpected diagnostic or machine-specific report data")
    locations = [(PARENT, "requirements/parent.md", 1),
                 (CHILD, "requirements/nested/child.md", 1)]
    for result in (extracted, checked):
        requirements = json.loads(result.stdout)["requirements"]
        require([(row["id"], row["file"], row["line"]) for row in requirements] == locations,
                "unexpected requirement locations")
    report = json.loads(impact.stdout)
    require(report["query_ids"] == [CHILD] and report["direction"] == "both"
            and report["upstream"] == [dict(id=PARENT, title="Parent", status="active",
                                            file="requirements/parent.md", line=1)]
            and [(row["file"], row["line"]) for row in report["ver_links"]]
            == [("tests/pass.xml", 2)], "unexpected impact report locations")
    print("REQ-0034/REQ-0035 report paths, metadata, and extract --out passed", flush=True)


def verify_linkage(binary, workspace):
    """REQ-0033. Inspect the ELF platform and resolved dynamic dependencies."""
    require(platform.system() == "Linux" and platform.machine() == "x86_64",
            "release gates require a Linux x86_64 host")
    with binary.open("rb") as artifact:
        header = artifact.read(20)
    require(header[:6] == b"\x7fELF\x02\x01" and header[18:20] == b"\x3e\x00",
            "release binary is not ELF64 x86_64")
    result = subprocess.run(["ldd", binary], cwd=workspace, capture_output=True,
                            env=dict(os.environ, LC_ALL="C"), text=True, timeout=60)
    linkage = (result.stdout + result.stderr).strip()
    if linkage not in ("not a dynamic executable", "statically linked"):
        require(result.returncode == 0 and bool(linkage), f"ldd failed\n{linkage}")
        allowed = re.compile(
            r"(?:linux-vdso\.so\.1|ld-linux-x86-64\.so\.2|"
            r"lib(?:c|m|dl|pthread)\.so\.[0-9]+|libgcc_s\.so\.1)"
        )
        entry = re.compile(r"(\S+)(?:\s+=>\s+(/\S+))?\s+\(0x[0-9a-fA-F]+\)")
        for line in linkage.splitlines():
            match = entry.fullmatch(line.strip())
            require(match is not None, f"unresolved or invalid ldd entry {line!r}")
            name, resolved = match.groups()
            library = Path(resolved or name)
            require(allowed.fullmatch(Path(name).name) and (
                (resolved is None and name == "linux-vdso.so.1")
                or (allowed.fullmatch(library.name) and library.is_file())
            ), f"unexpected runtime library {line!r}")
    print(f"REQ-0033 linkage passed\n{linkage}", flush=True)


def verify_offline(binary, workspace):
    """REQ-0032. Keep the namespace's PID 1 alive while checking for leftover processes."""
    unshare = shutil.which("unshare")
    require(unshare is not None, "offline gate requires unshare")
    inspect = """
        export PATH=
        if command -v git >/dev/null 2>&1; then exit 1; fi
        "$1" check || exit "$?"
        set -- /proc/[0-9]*
        if [ "$#" -ne 1 ] || [ "$1" != /proc/1 ]; then
            printf 'Unexpected PID namespace contents: %s\\n' "$@" >&2
            exit 1
        fi
    """
    run([unshare, "--user", "--map-root-user", "--net", "--pid", "--fork",
         "--mount-proc", "/bin/sh", "-c", inspect, "offline-gate", binary], workspace)
    print("REQ-0032 offline check passed with empty PATH and zero residual processes", flush=True)


def verify_git_merge(binary, workspace, *, collision):
    """REQ-0013. Merges are textual; the check identifies the second definition."""
    workspace.mkdir()
    git_env = dict(os.environ, GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull,
                   GIT_AUTHOR_NAME="Tracewerk", GIT_AUTHOR_EMAIL="tracewerk@example.invalid",
                   GIT_COMMITTER_NAME="Tracewerk", GIT_COMMITTER_EMAIL="tracewerk@example.invalid")

    def git(*args):
        return run(["git", *args], workspace, env=git_env).stdout

    git("init", "-q", "-b", "main")
    manifest(workspace, ("markdown", "requirements", "*.md"), ("text", "src", "*.txt"),
             ("junit", "tests", "*.xml"))
    git("add", "tracewerk.toml")
    git("commit", "-qm", "Add manifest")
    base = git("rev-parse", "HEAD").decode().strip()
    for branch, identifier in (("left", PARENT), ("right", CHILD)):
        git("switch", "-qc", branch, base)
        document = f"# TW:DEF:{identifier} {branch}\n"
        tokens = f"TW:IMPL:{identifier}\nTW:VER:{identifier}\n"
        if collision and branch == "right":
            document += f"\n# TW:DEF:{PARENT} Duplicate\n"
        write(workspace, f"requirements/{branch}.md", document)
        write(workspace, f"src/{branch}.txt", tokens)
        write(workspace, f"tests/{branch}.xml",
              f'<testsuite><testcase name="TW_VER_{identifier}"/></testsuite>\n')
        write(workspace, f".tracewerk/policies/{identifier}.toml", f'note = "{branch}"\n')
        git("add", ".")
        git("commit", "-qm", f"Add {branch} requirement")
    git("switch", "-q", "left")
    git("merge", "-q", "--no-ff", "--no-edit", "right")
    require(not git("status", "--porcelain"), "merge left a conflicted or dirty workspace")
    result = run([binary, "check", "--format", "json"], workspace, code=int(collision))
    report = json.loads(result.stdout)
    if collision:
        require([(row["code"], row["file"], row["line"], row["target_id"])
                 for row in report["violations"]]
                == [("E_DUPLICATE_DEF", "requirements/right.md", 3, PARENT)],
                "unexpected post-merge violations")
        require(result.stderr.startswith(b"ERROR: E_DUPLICATE_DEF: requirements/right.md:3: "),
                "duplicate ID diagnostic did not name the exact file and line")
    else:
        require(report["status"] == "pass" and not result.stderr, "merged workspace did not pass")


def reference_workspace(workspace):
    """REQ-0036. Build the fixture defined in specs/spec.md."""
    rng = random.Random(20261210)
    ids = [f"A{number:015X}" for number in rng.sample(range(1, 1 << 40), 10_000)]
    parents, leaves = ids[:2000], ids[2000:]
    manifest(workspace, ("yaml", "parents", "*.yaml"), ("markdown", "leaves", "*.md"),
             ("text", "src", "*.txt"), ("junit", "tests", "*.xml"))
    for start in range(0, len(parents), 20):
        write(workspace, f"parents/{start:04}.yaml", "".join(
            f"- id: {identifier}\n  title: Parent requirement {index}\n"
            for index, identifier in enumerate(parents[start:start + 20], start)
        ))
    for start in range(0, len(leaves), 20):
        write(workspace, f"leaves/{start:04}.md", "".join(
            f"# TW:DEF:{identifier} Leaf requirement {index}\n\n"
            "The implementation records the outcome of each request and makes the "
            "result available for review.\n\n"
            f"TW:REF:{parents[index % len(parents)]}\n\n"
            for index, identifier in enumerate(leaves[start:start + 20], start)
        ))
    architecture_files = set(rng.sample(range(4900), 490))
    implementations = rng.sample(leaves, len(leaves))
    for index in range(4900):
        pair = implementations[index * 2:index * 2 + 2]
        first, second = pair or rng.sample(leaves, 2)
        tokens = f"TW:IMPL:{first}\nTW:IMPL:{second}\n"
        if index in architecture_files:
            tokens += f"TW:ARCH:{rng.choice(ids)}\n"
        body = "Read the request and record the result for later review.\n" * 27
        write(workspace, f"src/{index:04}.txt", tokens + body)
    for start in range(0, len(leaves), 80):
        cases = "".join(f'  <testcase classname="Reference" name="TW_VER_{identifier}"/>\n'
                        for identifier in leaves[start:start + 80])
        write(workspace, f"tests/{start:04}.xml", f"<testsuite>\n{cases}</testsuite>\n")


def verify_speed(binary, workspace):
    """REQ-0036. Measure warm end-to-end report generation under both affinities."""
    cpus = os.sched_getaffinity(0)
    require(len(cpus) >= 4, f"speed gate requires at least 4 available CPUs, found {len(cpus)}")
    reference_workspace(workspace)
    reports = (workspace / "report.json", workspace / "report.md")
    command = [binary, "check", "--json-out", reports[0], "--md-out", reports[1]]
    commands = {"one": ["taskset", "-c", str(min(cpus)), *command], "all": command}
    timings = {name: [] for name in commands}
    baseline = None
    for iteration in range(6):
        for name, args in commands.items():
            for path in reports:
                path.unlink(missing_ok=True)
            started = time.monotonic()
            run(args, workspace)
            elapsed = time.monotonic() - started
            output = tuple(path.read_bytes() for path in reports)
            if baseline is None:
                baseline = output
                require(json.loads(output[0])["summary"]["total"] == 10_000,
                        "benchmark report does not contain 10,000 requirements")
            require(output == baseline, f"benchmark report bytes differ with {name} CPUs")
            if iteration:
                timings[name].append(elapsed)
    one = statistics.median(timings["one"])
    all_cores = statistics.median(timings["all"])
    speedup = one / all_cores
    print(f"REQ-0036 medians of 5 warm runs: one CPU {one:.3f}s, "
          f"all {len(cpus)} CPUs {all_cores:.3f}s, speedup {speedup:.2f}x", flush=True)
    require(speedup >= 1.5, "parallel speedup falls below 1.5x")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, required=True)
    args = parser.parse_args()
    binary = args.bin.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="tracewerk-release-") as temporary:
        root = Path(temporary)
        workspace = root / "fixture"
        verify_reports(binary, workspace)
        verify_linkage(binary, workspace)
        verify_offline(binary, workspace)
        verify_git_merge(binary, root / "distinct", collision=False)
        verify_git_merge(binary, root / "collision", collision=True)
        print("REQ-0013 clean merges and duplicate ID location passed", flush=True)
        verify_speed(binary, root / "benchmark")


if __name__ == "__main__":
    try:
        main()
    except (OSError, RuntimeError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
