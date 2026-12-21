import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

from workspace import CHILD, OTHER, PARENT, Workspace, covered_workspace, manifest, put


class Release(Workspace):
    def git(self, root, *args):
        env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
        env.update(GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull, LC_ALL="C")
        result = subprocess.run(
            ["git", "-c", "user.name=Acceptance", "-c", "user.email=acceptance@example.invalid",
             "-c", "core.hooksPath=/dev/null", *args],
            cwd=root, env=env, capture_output=True, timeout=30, check=False,
        )
        self.assertEqual(result.returncode, 0, f"Git {args[0]} exited {result.returncode}")
        return result.stdout.strip()

    def test_parallel_merge(self):
        for collision in (False, True):
            root = self.root / ("duplicate" if collision else "distinct")
            manifest(root, "text", "markdown", settings="coverage_threshold = 0.0\n")
            self.git(root, "init", "-b", "base")
            self.git(root, "add", "tracewerk.toml")
            self.git(root, "commit", "-m", "Add manifest")
            locations = []
            for name, item, padding in (("alpha", CHILD, 2), ("beta", PARENT, 4)):
                self.git(root, "switch", "-c", name, "base")
                path = f"docs/{name}.md"
                body = f"# TW:DEF:{item} {name}\n"
                if collision:
                    body += "\n" * padding + f"# TW:DEF:{OTHER} Shared\n"
                    locations.append(f"{path}:{padding + 2}:")
                put(root, path, body)
                put(root, f"src/{name}.txt", f"TW:IMPL:{item}\n")
                put(root, f".tracewerk/policies/{item}.toml", f'note = "{name} policy"\n')
                self.cli("check", root=root)
                self.git(root, "add", "docs", "src", ".tracewerk")
                self.git(root, "commit", "-m", f"Add {name} requirement")
            self.git(root, "merge", "--no-ff", "--no-edit", "alpha")
            self.assertFalse(self.git(root, "ls-files", "-u"), "Git left unresolved merge entries")
            check = self.cli("check", "--format", "json", root=root, code=int(collision))
            if collision:
                errors = check.stderr.decode().splitlines()
                self.assertTrue(any(line.startswith("ERROR: E_DUPLICATE_DEF: " + loc)
                                    and OTHER in line for loc in locations for line in errors),
                                "Merged duplicate ID lacked its exact definition path and line")
            else:
                records = self.by_id(self.document(check.stdout), CHILD, PARENT)
                for name, item in (("alpha", CHILD), ("beta", PARENT)):
                    self.assertEqual(records[item].get("note"), f"{name} policy",
                                     "Merged check lost a branch policy")
                    links = self.records(records[item], "impl_links")
                    self.assertIn((f"src/{name}.txt", 1),
                                  [(i.get("file"), i.get("line")) for i in links],
                                  "Merged check lost a branch implementation link")

    def test_offline(self):
        covered_workspace(self.root)
        unshare = shutil.which("unshare")
        self.assertTrue(unshare, "Offline check requires Linux unshare")
        script = Path(__file__).with_name("offline.py").resolve()
        args = ["--net", "--pid", "--fork", "--kill-child", "--mount-proc",
                sys.executable, "-I", "-B", script, self.binary, os.readlink("/proc/self/ns/net")]
        for user_flags in (["--user", "--map-root-user"], []):
            result = subprocess.run([unshare, *user_flags, *args], cwd=self.root,
                                    capture_output=True, timeout=40, check=False)
            if not result.stderr.startswith(b"unshare:"):
                break
        reason = " ".join(result.stderr.decode(errors="replace").splitlines())
        self.assertEqual(result.returncode, 0, reason or "Offline check failed")
        report = self.document((self.root / "report.json").read_bytes())
        records = self.by_id(report, CHILD, PARENT)
        self.assertTrue(all(r.get("covered") is True for r in records.values()),
                        "Offline check lost requirement coverage")

    def test_linux_linkage(self):
        with self.binary.open("rb") as stream:
            header = stream.read(64)
        self.assertTrue(header.startswith(b"\x7fELF\x02\x01\x01") and len(header) == 64
                        and int.from_bytes(header[16:18], "little") in (2, 3)
                        and int.from_bytes(header[18:20], "little") == 62,
                        "Release file was not a native Linux x86_64 ELF executable")
        result = subprocess.run(["ldd", self.binary], capture_output=True, text=True, timeout=30,
                                env={**os.environ, "LC_ALL": "C"}, check=False)
        lines = (result.stdout + result.stderr).strip().splitlines()
        static = {"not a dynamic executable", "statically linked"}
        if len(lines) == 1 and lines[0].strip() in static:
            return
        self.assertEqual(result.returncode, 0, "ldd could not resolve the release dependencies")
        self.assertTrue(lines, "ldd returned no linkage information")
        library = re.compile(r"(?:linux-vdso|ld-linux-x86-64|lib(?:c|m|dl|pthread|gcc_s))"
                             r"\.so(?:\.\d+)*")
        for line in lines:
            fields = line.split()
            self.assertTrue(fields, "ldd produced an empty dependency record")
            name = Path(fields[0]).name
            self.assertTrue(library.fullmatch(name), f"Release requires a non-OS library: {name}")
            self.assertNotIn("not found", line, f"Release could not resolve {name}")
