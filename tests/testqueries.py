import csv
import io
import json
import os
import time

from workspace import Workspace, manifest, put, suite

GP, P, C1, C2, C3, C4 = (f"B00000000000000{n}" for n in range(1, 7))
MISSING = "B0000000000000FF"
GROUP = "scheduling:dispatch:river-terminal"
QUOTED = 'Night "queue", late'
ARGS = ("--manifest", "tracewerk.toml", "--format", "json")


def walk(value):
    """Yield every dict inside a parsed JSON value."""
    if isinstance(value, dict):
        yield value
        for item in value.values():
            yield from walk(item)
    elif isinstance(value, list):
        for item in value:
            yield from walk(item)


def strings(value):
    """Return every string value inside a parsed JSON value."""
    if isinstance(value, str):
        return {value}
    if isinstance(value, dict):
        value = list(value.values())
    if isinstance(value, list):
        return set().union(*[strings(item) for item in value]) if value else set()
    return set()


def block(item, title, parent=None, group=None, **fields):
    lines = [f"# TW:DEF:{item} {title}"]
    if group:
        lines.append(f"attr.group: {group}")
    lines += [f"attr.{key}: {value}" for key, value in fields.items()]
    if parent:
        lines.append(f"TW:REF:{parent}")
    return "\n".join(lines) + "\n"


def grouped_workspace(root, settings=""):
    """Two parent levels, a tested leaf, a failing leaf, an untested leaf and a skipped leaf."""
    manifest(root, "markdown", "text", "junit", settings=settings)
    put(root, "docs/scheduling.md",
        block(GP, "Scheduling", group="scheduling")
        + block(P, "Dispatch", GP, "scheduling:dispatch", owner="ops-team", last_change="r12")
        + block(C1, "River terminal", P, GROUP)
        + block(C2, QUOTED, P, GROUP)
        + block(C3, "Billing export", group="billing")
        + block(C4, "Idle sweep"))
    put(root, "src/code.txt",
        "".join(f"TW:{role}:{C1}\n" for role in ("ARCH", "IMPL", "VER"))
        + f"TW:IMPL:{C2}\nTW:IMPL:{C4}\n")
    put(root, "results/c1.xml", suite(C1))
    put(root, "results/c2.xml", suite(C2, "<failure/>"))
    put(root, "results/c4.xml", suite(C4, "<skipped/>"))


class Queries(Workspace):
    def query(self, name, *extra, code=0, root=None):
        return self.cli("query", name, *extra, *ARGS, code=code, root=root)

    def query_doc(self, name, *extra):
        return self.document(self.query(name, *extra).stdout)

    def branch(self, document, path):
        for item in walk(self.records(document, "branches")):
            value = item.get("path")
            if (":".join(value) if isinstance(value, list) else value) == path:
                return item
        self.fail(f"The category query lacked the branch {path}")

    def test_group_attribute_and_description(self):
        manifest(self.root, "markdown", "yaml")
        put(self.root, "docs/a.md", block(C1, "From Markdown", group=GROUP))
        put(self.root, "requirements/a.yaml",
            f'requirements:\n  - id: "{C2}"\n    title: From YAML\n'
            f'    attributes:\n      group: "{GROUP}"\n')
        records = self.by_id(self.document(self.cli("extract").stdout), C1, C2)
        for item in (C1, C2):
            self.assertEqual(records[item].get("attributes"), {"group": GROUP},
                             "Extract did not keep the exact group string of a requirement")
        before = self.query_doc("categories")
        for path in (GROUP, "scheduling:dispatch"):
            self.assertIsNone(self.branch(before, path).get("description"),
                              "A branch without a manifest entry had a description")
        put(self.root, "tracewerk.toml", (self.root / "tracewerk.toml").read_text()
            .replace("[[sources]]", '[groups]\n"scheduling:dispatch" = "Dispatch work"\n\n'
                     "[[sources]]", 1))
        after = self.query_doc("categories")
        self.assertEqual(self.branch(after, "scheduling:dispatch").get("description"),
                         "Dispatch work", "The manifest entry did not supply the description")
        self.assertIsNone(self.branch(after, GROUP).get("description"),
                          "A branch got the description of another path")
        self.assertTrue(strings(self.branch(after, "scheduling")) >= {C1, C2},
                        "A prefix path without a manifest entry lost its descendants")

    def test_categories(self):
        grouped_workspace(self.root)
        document = self.query_doc("categories")
        leaf = self.branch(document, GROUP)
        self.assertEqual({C1, C2}, strings(leaf) & {GP, P, C1, C2, C3, C4},
                         "The river terminal branch listed the wrong member IDs")
        counts = next((d for d in walk(leaf) if "failed" in d or "verified" in d), {})
        self.assertEqual((counts.get("verified"), counts.get("failed")), (1, 1),
                         "The branch counted the wrong verification states")
        self.assertEqual(sum(v for v in counts.values() if isinstance(v, int)), 2,
                         "The state counts did not add up to the member count")
        self.assertTrue(strings(self.branch(document, "scheduling")) >= {C1, C2},
                        "The scheduling branch lost the members of its subtree")
        self.assertTrue(any("Uncategorized" in strings(d) and C4 in strings(d)
                            for d in walk(document["branches"])),
                        "The ungrouped requirement was not listed as Uncategorized")
        # Removing the group attributes changes no refinement and no coverage result.
        def outcome():
            report = self.document(self.cli("check", "--format", "json", code=1).stdout)
            return [(r["id"], r["covered"], r["verification_state"], r["parent_ids"],
                     r["child_ids"]) for r in self.records(report, "requirements")]

        grouped = outcome()
        path = self.root / "docs/scheduling.md"
        put(self.root, "docs/scheduling.md",
            "".join(line for line in path.read_text().splitlines(keepends=True)
                    if not line.startswith("attr.group")))
        self.assertEqual(outcome(), grouped, "Removing group attributes changed the check result")
        self.assertEqual(self.query_doc("categories").get("branches"), [],
                         "A workspace without groups returned category branches")

    def test_trace(self):
        grouped_workspace(self.root)

        def ids(*args):
            return strings(self.query_doc("trace", *args)) & {GP, P, C1, C2, C3, C4}

        self.assertEqual(ids(C1, "--direction", "upstream"), {C1, P},
                         "The default trace depth was not one edge")
        self.assertEqual(ids(C1, "--depth", "2", "--direction", "upstream"), {C1, P, GP},
                         "Depth 2 did not add the next ancestor")
        self.assertEqual(ids(C1, "--depth", "all", "--direction", "upstream"), {C1, P, GP},
                         "Depth all did not reach every ancestor")
        self.assertEqual(ids(GP), {GP, P}, "The default downstream trace was not one edge")
        self.assertEqual(ids(GP, "--depth", "all", "--direction", "downstream"),
                         {GP, P, C1, C2}, "Depth all did not reach every descendant")
        focus = strings(self.query_doc("trace", P))
        self.assertTrue({"ops-team", "r12"} <= focus,
                        "The trace node lacked the supplied owner or last change")
        evidence = strings(self.query_doc("trace", C1, "--depth", "all"))
        self.assertTrue({"src/code.txt", "editable", "generated"} <= evidence,
                        "The trace lacked editable and generated evidence locations")
        self.assertTrue(any(s.startswith("results/") for s in evidence),
                        "The trace lacked the JUnit report location")

    def repairs_workspace(self):
        grouped_workspace(self.root)
        put(self.root, "docs/extra.md",
            block(C1, "Duplicate") + block("B000000000000007", "Dangling", MISSING))

    def test_repairs(self):
        self.repairs_workspace()
        document = self.query_doc("repairs")
        items = self.records(document, "items")

        def find(code):
            found = [i for i in items if code in strings(i)]
            self.assertTrue(found, f"The repair list lacked a {code} item")
            return found[0]

        failed = find("E_TEST_FAILED")
        self.assertTrue(C2 in strings(failed)
                        and any(f"TW_VER_{C2}" in t for t in strings(failed)),
                        "The failed testcase repair omitted the requirement or testcase")
        self.assertNotIn(C4, strings(failed), "The failed repair mixed in the skipped testcase")
        skipped = [i for i in items if any(f"TW_VER_{C4}" in t for t in strings(i))]
        self.assertTrue(skipped and "E_TEST_FAILED" not in strings(skipped[0]),
                        "The skipped testcase had no repair item of its own")
        self.assertTrue({MISSING, "docs/extra.md"} <= strings(find("E_UNRESOLVED_REF")),
                        "The unresolved reference repair omitted the ID or token file")
        self.assertTrue({"docs/extra.md", "docs/scheduling.md"} <= strings(find("E_DUPLICATE_DEF")),
                        "The duplicate repair omitted a definition location")
        self.assertTrue(any(C3 in strings(i) for i in items),
                        "The requirement without evidence had no repair item")
        every = strings(document) & {C2, C4}
        filtered = strings(self.query_doc("repairs", "--search", "Night")) & {C2, C4}
        self.assertEqual((every, filtered), ({C2, C4}, {C2}),
                         "The repair search did not keep only the matching items")
        for grouping in ("cause-category", "source"):
            grouped = self.query_doc("repairs", "--group-by", grouping)
            self.assertEqual(len(self.records(grouped, "items")), len(items),
                             f"Grouping repairs by {grouping} changed the item count")
        self.query("repairs", "--group-by", "color", code=2)

    def test_matrix(self):
        grouped_workspace(self.root)
        document = self.query_doc("matrix")
        rows = {row.get("id"): row for row in self.records(document, "rows")}
        self.assertEqual(set(rows), {GP, P, C1, C2, C3, C4}, "The matrix listed the wrong rows")
        for item, word in ((C1, "ready"), (C2, "blocked"), (C4, "deferred")):
            self.assertIn(word, {s.lower() for s in strings(rows[item])},
                          f"The matrix row of {item} lacked the readiness {word}")
        self.assertFalse({"ready", "blocked", "deferred"} & {s.lower() for s in strings(rows[C3])},
                         "A row without evidence had a complete, blocked or deferred readiness")
        gaps = {r.get("id") for r in self.records(self.query_doc("matrix", "--gaps-only"), "rows")}
        self.assertEqual(gaps, {GP, P, C2, C3, C4}, "Gaps only did not return exactly the gap rows")
        scoped = {r.get("id") for r in self.records(self.query_doc("matrix", "--group", GROUP), "rows")}
        self.assertEqual(scoped, {C1, C2}, "The group scope returned the wrong rows")
        ordered = sorted(rows)
        for page, expected in ((1, ordered[:2]), (2, ordered[2:4]), (3, ordered[4:])):
            part = self.query_doc("matrix", "--page", str(page), "--page-size", "2")
            self.assertEqual([r.get("id") for r in self.records(part, "rows")], expected,
                             f"Page {page} of the matrix listed the wrong rows")
        self.query_doc("matrix", "--columns", "arch,impl")
        rows = self.records(document, "rows")
        result = self.cli("query", "matrix", "--manifest", "tracewerk.toml", "--format", "csv")
        table = list(csv.reader(io.StringIO(result.stdout.decode("utf-8"), newline="")))
        for row in rows:
            self.assertTrue(any(row["id"] in cells and row["title"] in cells for cells in table),
                            f"The CSV had no row with the ID and title of {row['id']}")
        self.assertTrue(any(QUOTED in cells for cells in table),
                        "The CSV did not quote a title with a comma and a quote")

    def test_headless_queries(self):
        grouped_workspace(self.root)
        env = {k: v for k, v in os.environ.items()
               if k not in ("DISPLAY", "WAYLAND_DISPLAY")} | {"LC_ALL": "C"}
        before = {p: p.read_bytes() for p in self.root.rglob("*") if p.is_file()}
        for name, extra in (("categories", ()), ("trace", (C1,)), ("repairs", ()), ("matrix", ())):
            runs = [self.cli("query", name, *extra, *ARGS, env=env).stdout for _ in range(2)]
            self.assertEqual(runs[0], runs[1], f"The {name} query changed between two runs")
            self.document(runs[0])
            self.assertNotIn(str(self.root).encode(), runs[0],
                             f"The {name} query printed an absolute path")
        self.cli("check", code=1)
        self.assertEqual(before, {p: p.read_bytes() for p in self.root.rglob("*") if p.is_file()},
                         "A query changed a workspace file")
        empty = self.root / "empty"
        empty.mkdir()
        for name in ("categories", "repairs", "matrix"):
            result = self.cli("query", name, "--format", "json", code=2, root=empty)
            self.assertTrue(result.stderr.strip() and not result.stdout,
                            f"The {name} query without a manifest did not fail on stderr only")


class NewId(Workspace):
    def draft(self, request, *extra, code=0, root=None):
        return self.cli("new-id", "--format", "json", *extra, code=code, root=root,
                        stdin=json.dumps(request).encode())

    def test_requirement_draft(self):
        request = {"mode": "requirement", "format": "markdown", "title": "Dispatch audit",
                   "description": "Audit every dispatch.", "category": "scheduling:dispatch"}
        before = int((time.time() - 1577836800) // 3600)
        result = self.document(self.draft(request).stdout)
        after = int((time.time() - 1577836800) // 3600)
        self.assertTrue({"ids", "matches", "snippet", "paste_target"} <= set(result),
                        "The new ID result lacked ids, matches, snippet or paste_target")
        self.assertEqual(len(result["ids"]), 1, "A requirement draft did not give exactly one ID")
        item = result["ids"][0]
        self.assertRegex(item, r"^[0-9A-F]{16}$", "The draft ID was not 16 uppercase hex digits")
        self.assertTrue(before <= int(item[:5], 16) <= after,
                        "The draft ID did not start with the current UTC hour")
        self.assertEqual((result["matches"], result["paste_target"]), ([], None),
                         "A standalone draft had matches or a paste target")
        self.assertNotEqual(item, self.document(self.draft(request).stdout)["ids"][0],
                            "Two drafts got the same ID")
        formats = {"markdown": ("docs/new.md", "markdown"),
                   "yaml": ("requirements/new.yaml", "yaml")}
        for fmt, (name, kind) in formats.items():
            root = self.root / fmt
            manifest(root, kind)
            snippet = self.document(self.draft({**request, "format": fmt}, root=root).stdout)
            put(root, name, snippet["snippet"])
            extracted = self.by_id(self.document(self.cli("extract", root=root).stdout),
                                   snippet["ids"][0])[snippet["ids"][0]]
            self.assertEqual((extracted.get("title"), extracted.get("attributes")),
                             ("Dispatch audit", {"group": "scheduling:dispatch"}),
                             f"The {fmt} snippet lost the title or category after extract")
            self.assertIn("Audit every dispatch.", extracted.get("description", ""),
                          f"The {fmt} snippet lost the description after extract")
        bare = self.document(self.draft({**request, "format": "id"}).stdout)
        self.assertEqual(bare["snippet"].strip(), bare["ids"][0],
                         "The ID only snippet was not the bare ID")

    def test_matches_and_target(self):
        manifest(self.root, "markdown")
        put(self.root, "docs/existing.md", block(C1, "Night shift"))
        request = {"mode": "requirement", "format": "markdown"}
        kinds = {}
        for title in ("Night shift", "Night shift handover", "Quarterly tax filing"):
            result = self.document(self.draft({**request, "title": title},
                                              "--manifest", "tracewerk.toml").stdout)
            matches = self.records(result, "matches")
            kinds[title] = [(m.get("kind"), C1 in strings(m)) for m in matches]
            target = result["paste_target"]
            if target is not None:
                self.assertTrue(isinstance(target, dict) and
                                any(isinstance(v, int) and v >= 1 for v in target.values()) and
                                not any(s.startswith("/") for s in strings(target)),
                                "The paste target was not a relative path with a line")
        self.assertEqual(kinds["Night shift"][:1], [("exact", True)],
                         "An identical title was not an exact match with the existing ID")
        self.assertEqual(kinds["Night shift handover"][:1], [("similar", True)],
                         "A longer title was not a similar match with the existing ID")
        self.assertEqual(kinds["Quarterly tax filing"], [], "An unrelated title had a match")

    def test_invalid_requests(self):
        for stdin in (b"not json", json.dumps({"mode": "bogus", "format": "markdown"}).encode()):
            result = self.cli("new-id", "--format", "json", stdin=stdin, code=2)
            self.assertTrue(result.stderr.strip() and not result.stdout,
                            "An invalid draft request did not fail with a stderr diagnostic")
