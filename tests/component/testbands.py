import json
import re
import unittest

from helpers import REPO

TOKENS = {t["name"]: t["value"] for t in
          json.loads((REPO / "specs/design/tokens.json").read_text())["color"]["tokens"]}
BANDS = ["band-l0", "band-l1", "band-l2", "band-l3", "band-l4"]
LIGHT = ["#f6f9fc", "#eff4fa", "#e8eff8", "#e1eaf5", "#dae5f2"]
DARK = ["#0a1b33", "#08182e", "#071529", "#061224", "#050f1f"]
PICKUP = REPO / "tests/scenarios/small-startup-showcase/workspace/requirements/pickup.yaml"


def luminance(color):
    channels = []
    for i in (1, 3, 5):
        c = int(color[i:i + 2], 16) / 255
        channels.append(c / 12.92 if c <= 0.03928 else ((c + 0.055) / 1.055) ** 2.4)
    return 0.2126 * channels[0] + 0.7152 * channels[1] + 0.0722 * channels[2]


def contrast(a, b):
    hi, lo = sorted((luminance(a), luminance(b)), reverse=True)
    return (hi + 0.05) / (lo + 0.05)


def depths():
    """Map requirement ID to depth, from the refines links of the showcase."""
    parents = {}
    current = None
    for line in PICKUP.read_text().splitlines():
        found = re.search(r'TW:DEF:([0-9A-F]{16})', line)
        if found:
            current = found.group(1)
            parents[current] = []
        found = re.search(r'TW:REF:([0-9A-F]{16})', line)
        if found and current:
            parents[current].append(found.group(1))

    def depth(req):
        return 0 if not parents[req] else 1 + depth(parents[req][0])
    return {req: depth(req) for req in parents}


class LevelBandTokens(unittest.TestCase):
    def test_band_tokens_values(self):
        """REQ-0158 REQ-0105"""
        for theme, expected in (("light", LIGHT), ("dark", DARK)):
            self.assertEqual([TOKENS[n][theme] for n in BANDS], expected)
        self.assertEqual(TOKENS["band-divider"], {"light": "#a9b6c8", "dark": "#3a5578"})
        self.assertEqual(TOKENS["band-evidence"], {"light": "#fbf4e6", "dark": "#221c0f"})
        self.assertEqual(TOKENS["band-ver"], {"light": "#e8f6ef", "dark": "#082320"})

    def test_connector_tokens(self):
        """REQ-0158 REQ-0105"""
        self.assertEqual(TOKENS["ink-faint"]["light"], "#6e7e93")
        self.assertEqual(TOKENS["line-strong"]["dark"], "#4f709c")

    def test_connector_contrast_on_every_band(self):
        """REQ-0089"""
        bands = BANDS + ["band-evidence", "band-ver"]
        for theme, connector in (("light", "ink-faint"), ("dark", "line-strong")):
            for band in bands:
                ratio = contrast(TOKENS[connector][theme], TOKENS[band][theme])
                self.assertGreaterEqual(ratio, 3.0, f"{theme} {connector} on {band}: {ratio:.2f}")

    def test_label_contrast_on_every_band(self):
        """REQ-0089"""
        bands = BANDS + ["band-evidence", "band-ver"]
        for theme in ("light", "dark"):
            for band in bands:
                ratio = contrast(TOKENS["ink-muted"][theme], TOKENS[band][theme])
                self.assertGreaterEqual(ratio, 4.5, f"{theme} ink-muted on {band}: {ratio:.2f}")
            for tone, band in (("partial", "band-evidence"), ("covered", "band-ver")):
                ratio = contrast(TOKENS[tone][theme], TOKENS[band][theme])
                self.assertGreaterEqual(ratio, 4.5, f"{theme} {tone} on {band}: {ratio:.2f}")

    def test_bands_are_distinct_per_theme(self):
        """REQ-0158"""
        for theme in ("light", "dark"):
            values = [TOKENS[n][theme] for n in BANDS]
            self.assertEqual(len(set(values)), 5)


class ShowcaseFoci(unittest.TestCase):
    def test_deep_branch_levels(self):
        """REQ-0158"""
        d = depths()
        self.assertEqual(d["0EEBBF2D5BE49791"], 0)
        self.assertEqual(d["0EEBBD5014F36CE7"], 4)
        self.assertEqual(sorted(set(v for k, v in d.items()
                                    if k in {"0EEBBF2D5BE49791", "0EEBB9E4108ECF73",
                                             "0EEBBFEED40DBBBA", "0EEBB99610151CC3",
                                             "0EEBBD5014F36CE7"})), [0, 1, 2, 3, 4])

    def test_flat_branch_is_single_level(self):
        """REQ-0158"""
        d = depths()
        self.assertEqual(d["0EEBB73723D936DE"], 0)
        self.assertFalse(any("0EEBB73723D936DE" in line and "REF" in line
                             for line in PICKUP.read_text().splitlines()))

    def test_pickup_deadline_focus_exists(self):
        """REQ-0158"""
        found = [p for p in (REPO / "tests/scenarios/small-startup-showcase/workspace").rglob("*")
                 if p.is_file() and "0EE2923BB5AEF289" in p.read_text(errors="ignore")]
        self.assertTrue(found)


if __name__ == "__main__":
    unittest.main()
