import tomllib

from helpers import HEX_ID, TracewerkTest, source


class GenerateIds(TracewerkTest):
    def test_default_and_role_title_note_formats(self):
        """REQ-0008"""
        result = self.run_cli("id")
        self.assertRegex(result.stdout.decode("utf-8"), rf"\A{HEX_ID}\n\Z")
        self.assertEqual(result.stderr, b"")
        for role in ("DEF", "REF", "ARCH", "IMPL", "VER"):
            for options, suffix in (
                ((), ""),
                (("--title", "Entrée"), " # Entrée"),
                (("--note", "CI evidence"), " # CI evidence"),
                (("--title", "Entrée", "--note", "CI evidence"), " # Entrée | CI evidence"),
                (("--title", ""), " # "),
            ):
                with self.subTest(role=role, options=options):
                    result = self.run_cli("id", "--count", "2", "--role", role, *options)
                    lines = result.stdout.decode("utf-8").splitlines()
                    self.assertEqual(len(lines), 2)
                    self.assertTrue(result.stdout.endswith(b"\n"))
                    self.assertEqual(result.stderr, b"")
                    for line in lines:
                        token = line.removesuffix(suffix)
                        self.assertRegex(token, rf"\ATW:{role}:{HEX_ID}\Z")
                        self.assertEqual(line, token + suffix)
        self.assertEqual(self.workspace.files(), {})

    def test_zero_count_and_invalid_role(self):
        """REQ-0008"""
        for options in (("--count", "0"), ("--role", "UNKNOWN")):
            with self.subTest(options=options):
                result = self.stable_cli("id", *options, code=2)
                self.assertEqual(result.stdout, b"")
                self.assert_diagnostic(result, "E_CLI")
        self.assertEqual(self.workspace.files(), {})


class InitializePolicy(TracewerkTest):
    def test_default_policy_path_and_metadata(self):
        """REQ-0009"""
        result = self.run_cli(
            "id", "--init-policy", "--title", "Portée", "--note", 'Evidence "A"',
        )
        req_id, comment = result.stdout.decode("utf-8").rstrip("\n").split(" # ")
        self.assertRegex(req_id, rf"\A{HEX_ID}\Z")
        self.assertEqual(comment, 'Portée | Evidence "A"')
        files = self.workspace.files()
        self.assertEqual(set(files), {f".tracewerk/policies/{req_id}.toml"})
        self.assertEqual(tomllib.loads(next(iter(files.values())).decode("utf-8")), {
            "title": "Portée", "note": 'Evidence "A"',
        })

    def test_manifest_policy_path_and_existing_files_survive(self):
        """REQ-0009"""
        self.workspace.manifest(
            source("text", "src", "*.txt"),
            name="custom.toml", policies_dir="metadata/policy",
        )
        self.workspace.write("src/empty.txt", "")
        existing = self.workspace.write("metadata/policy/AAAAAAAAAAAAAAAA.toml", "# Keep this\n")
        result = self.run_cli(
            "id", "--manifest", "custom.toml", "--init-policy", "--count", "3", "--role", "DEF",
            "--note", "Recorded",
        )
        lines = result.stdout.decode("utf-8").splitlines()
        self.assertEqual(len(lines), 3)
        for line in lines:
            self.assertRegex(line, rf"\ATW:DEF:{HEX_ID} # Recorded\Z")
        ids = {line.split(" # ", 1)[0].removeprefix("TW:DEF:") for line in lines}
        directory = existing.parent
        self.assertEqual({entry.stem for entry in directory.glob("*.toml")},
                         ids | {existing.stem})
        self.assertEqual(existing.read_bytes(), b"# Keep this\n")
        for req_id in ids:
            data = tomllib.loads((directory / f"{req_id}.toml").read_text(encoding="utf-8"))
            self.assertEqual(data["note"], "Recorded")
        self.assertEqual(len(ids), 3)
        self.assertFalse((self.workspace.path / ".tracewerk").exists())

    def test_blocked_policy_directory_and_zero_count_preserve_files(self):
        """REQ-0009"""
        self.workspace.manifest(
            source("text", "src", "*.txt"),
            name="custom.toml", policies_dir="metadata/policy",
        )
        self.workspace.write("src/empty.txt", "")
        self.workspace.write("metadata/policy", b"Existing file\n")
        before = self.workspace.files()
        result = self.run_cli("id", "--manifest", "custom.toml", "--init-policy", code=2)
        self.assert_diagnostic(result, "E_IO")
        self.assertEqual(self.workspace.files(), before)
        result = self.stable_cli("id", "--count", "0", "--init-policy", code=2)
        self.assert_diagnostic(result, "E_CLI")
        self.assertEqual(self.workspace.files(), before)
