"""Run as PID 1 so even a detached Tracewerk daemon stays observable until inspection."""

import os
from pathlib import Path
import subprocess
import sys


def main(binary, host_network):
    if os.getpid() != 1 or os.readlink("/proc/self/ns/net") == host_network:
        return "The offline check did not enter private PID and network namespaces"
    devices = [line.split(":")[0].strip() for line in Path("/proc/net/dev").read_text().splitlines()
               if ":" in line]
    if set(devices) - {"lo"}:
        return "The offline workspace had a network interface other than loopback"

    empty_path = Path("empty-path").resolve()
    empty_path.mkdir()
    env = {"PATH": str(empty_path), "HOME": os.getcwd(), "LC_ALL": "C"}
    with open("report.json", "wb") as output, open("diagnostics.txt", "wb") as errors:
        result = subprocess.run([binary, "check", "--format", "json"], env=env,
                                stdout=output, stderr=errors, timeout=30, check=False)
    if result.returncode:
        return f"Offline check with an empty PATH exited {result.returncode}"
    # A double-forked daemon is reparented to this namespace's init. Reap exited children.
    while True:
        try:
            if os.waitpid(-1, os.WNOHANG)[0] == 0:
                break
        except ChildProcessError:
            break
    if any(p.name.isdigit() and p.name != "1" for p in Path("/proc").iterdir()):
        return "Offline check left a child or daemon process running"
    return None


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:]))
