import json
import re
import unittest

from helpers import CHILD, OTHER, PARENT, REPO, TracewerkTest, intermediate, link, requirement, testcase

GUI = REPO / "implementation/crates/tracewerk-gui"
TOKENS = REPO / "specs/design/tokens.json"
ORIGIN_ICONS = ("document", "code", "test", "jama", "sharepoint", "github", "doors", "default")
CARD_FILLS = ("bg-0", "bg-1", "bg-2", "bg-3", "accent-soft",
              "band-l0", "band-l1", "band-l2", "band-l3", "band-l4", "band-evidence", "band-ver")
VENDORS = ("jama", "sharepoint", "github", "doors", "microsoft", "ibm", "atlassian")
FOREIGN_FAMILIES = ("fontawesome", "font-awesome", "material-icons", "material-symbols",
                    "heroicons", "feather", "bootstrap-icons", "phosphor", "tabler", "octicons",
                    "ionicons", "remixicon")


def origin_svgs():
    return {path.stem: path for path in GUI.rglob("origin-*.svg")}


def luminance(hex_color):
    channels = [int(hex_color[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    lin = [c / 12.92 if c <= 0.03928 else ((c + 0.055) / 1.055) ** 2.4 for c in channels]
    return 0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2]


def contrast(a, b):
    high, low = sorted((luminance(a), luminance(b)), reverse=True)
    return (high + 0.05) / (low + 0.05)


class OriginIconData(TracewerkTest):
    """The check JSON is the source of truth for the origin shown on each card."""

    def test_card_origins_for_fixture(self):
        """REQ-0160 REQ-0158 REQ-0134"""
        records = [
            requirement(PARENT, "reqs/a.md", 1, origin="doors"),
            requirement(CHILD, "reqs/b.md", 1, origin="jama"),
            requirement(OTHER, "reqs/c.md", 1, origin="unknownx"),
        ]
        links = [
            link("ARCH", PARENT, "arch/a.md", 3),
            link("IMPL", CHILD, "src/b.txt", 5) | {"origin": "jama"},
            link("VER", OTHER, "tests/c.txt", 6) | {"origin": "unknownx"},
        ]
        tests = [testcase("suite.a", "test_a", "passed", [PARENT], "reports/a.xml", 1)]
        self.workspace.write_json("graph.json", intermediate(records, links, tests))
        self.workspace.manifest(coverage_threshold=0, gate_mode="advisory")
        result = self.run_cli("check", "--manifest", "tracewerk.toml", "--intermediate",
                              "graph.json", "--format", "json", code=0)
        by_id = {item["id"]: item for item in self.read_json(result)["requirements"]}
        self.assertEqual(by_id[PARENT]["origin"], "doors")
        self.assertEqual(by_id[CHILD]["origin"], "jama")
        self.assertEqual(by_id[OTHER]["origin"], "unknownx")
        self.assertEqual(by_id[PARENT]["arch_links"][0]["origin"], "workspace")
        self.assertEqual(by_id[PARENT]["ver_tests"][0]["origin"], "workspace")
        self.assertEqual(by_id[CHILD]["impl_links"][0]["origin"], "jama")


class OriginIconAssets(unittest.TestCase):
    def test_all_origin_icon_assets_exist(self):
        """REQ-0160 REQ-0108"""
        found = origin_svgs()
        for name in ORIGIN_ICONS:
            self.assertIn(f"origin-{name}", found, f"missing origin-{name}.svg under {GUI}")

    def test_origin_icons_are_one_monochrome_line_set(self):
        """REQ-0108 REQ-0160"""
        found = origin_svgs()
        self.assertTrue(found, "no origin icons found")
        for stem, path in found.items():
            text = path.read_text(encoding="utf-8")
            self.assertIn("<svg", text, stem)
            self.assertNotRegex(text, r"<image|data:image|\.png|\.jpg", stem)
            self.assertNotRegex(text, r"#[0-9a-fA-F]{3,8}\b", f"{stem} has a fixed color")
            self.assertNotRegex(text, r"rgb\(|hsl\(", stem)
            self.assertRegex(text, r'viewBox="0 0 24 24"', stem)
            self.assertRegex(text, r'stroke="currentColor"|stroke:\s*currentColor', stem)
            self.assertRegex(text, r'stroke-linecap="round"', stem)
            self.assertRegex(text, r'stroke-linejoin="round"', stem)
            self.assertRegex(text, r'fill="none"|fill:\s*none', stem)

    def test_no_vendor_logos_or_foreign_icon_family(self):
        """REQ-0108"""
        found = origin_svgs()
        for stem, path in found.items():
            text = path.read_text(encoding="utf-8").lower()
            for vendor in VENDORS:
                if stem != f"origin-{vendor}":
                    self.assertNotIn(f"{vendor} logo", text, stem)
            self.assertNotRegex(text, r"logo|trademark|brand", stem)
        sources = [p for p in GUI.rglob("*") if p.is_file() and p.suffix in (".rs", ".toml", ".svg")]
        self.assertTrue(sources, "no gui sources found")
        for path in sources:
            text = path.read_text(encoding="utf-8", errors="ignore").lower()
            for family in FOREIGN_FAMILIES:
                self.assertNotIn(family, text, f"{path} references {family}")

    def test_control_icons_use_lucide(self):
        """REQ-0108"""
        sources = [p for p in GUI.rglob("*.rs") if p.is_file()]
        self.assertTrue(any("lucide" in p.read_text(encoding="utf-8", errors="ignore").lower()
                            for p in sources), "no Lucide reference in the GUI sources")

    def test_origin_icons_named_for_display(self):
        """REQ-0160"""
        text = "\n".join(p.read_text(encoding="utf-8", errors="ignore")
                         for p in GUI.rglob("*.rs"))
        for name in ("Workspace", "Jama", "SharePoint", "GitHub", "DOORS"):
            self.assertIn(f'"{name}"', text, f"display name {name} missing in GUI sources")


class OriginIconContrast(unittest.TestCase):
    def tokens(self):
        data = json.loads(TOKENS.read_text(encoding="utf-8"))
        return {t["name"]: t["value"] for t in data["color"]["tokens"]}

    def test_ink_muted_contrast_against_card_fills(self):
        """REQ-0089 REQ-0160"""
        tokens = self.tokens()
        for theme in ("light", "dark"):
            for fill in CARD_FILLS:
                ratio = contrast(tokens["ink-muted"][theme], tokens[fill][theme])
                self.assertGreaterEqual(ratio, 3.0, f"{theme} ink-muted on {fill}: {ratio:.2f}")


if __name__ == "__main__":
    unittest.main()
