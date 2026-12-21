import csv
import io
import re

from helpers import HEX_ID, TracewerkTest, source


# Fixture IDs are written to the source out of ID order.
HUB_GAP_LATE = "C000000000000004"
HUB_READY = "C000000000000002"
HUB_GAP_EARLY = "C000000000000001"
DEPOT_GAP = "C000000000000003"

GROUPS = (
    (HUB_GAP_LATE, "operations:delivery:airport-hub"),
    (HUB_READY, "operations:delivery:airport-hub"),
    (HUB_GAP_EARLY, "records:pickup:airport-hub"),
    (DEPOT_GAP, "tracking:delivery:north-depot"),
)


class MatrixSiteFilter(TracewerkTest):
    def setUp(self):
        super().setUp()
        self.workspace.write("requirements.md", "\n".join(
            f"## TW:DEF:{req_id} Delivery {req_id}\nattr.group: {group}\n"
            for req_id, group in GROUPS
        ))
        # Only HUB_READY has complete direct evidence.
        self.workspace.write("design.md", f"TW:ARCH:{HUB_READY}\n")
        self.workspace.write("delivery.py", f"# TW:IMPL:{HUB_READY}\n")
        self.workspace.write("test_delivery.py", (
            f"# TW:VER:{HUB_READY}\n"
            f"def test_delivery_TW_VER_{HUB_READY}():\n"
            "    assert True\n"
        ))
        self.workspace.write("results.xml", (
            '<testsuite name="delivery" tests="1">\n'
            f'  <testcase classname="test_delivery" name="test_delivery_TW_VER_{HUB_READY}" />\n'
            "</testsuite>\n"
        ))
        self.workspace.manifest(
            source("markdown", ".", "requirements.md"),
            source("text", ".", "design.md", "delivery.py", "test_delivery.py")
            | {"name": "evidence"},
            source("junit", ".", "results.xml") | {"name": "junit"},
            gate_mode="advisory",
        )

    def query(self, *args, output="json"):
        return self.stable_cli(
            "query", "matrix", "--manifest", "tracewerk.toml", "--format", output, *args,
        )

    def row_ids(self, *args):
        return [row["id"] for row in self.read_json(self.query(*args))["rows"]]

    def csv_ids(self, *args):
        text = self.query(*args, output="csv").stdout.decode("utf-8")
        ids = []
        for number, record in enumerate(csv.reader(io.StringIO(text, newline=""))):
            found = [field for field in record if re.fullmatch(HEX_ID, field)]
            if number or found:
                self.assertTrue(found, f"CSV row without a requirement ID: {record!r}")
                ids.append(found[0])
        return list(dict.fromkeys(ids))

    def test_REQ_0141_site_matches_only_the_third_group_segment(self):
        """REQ-0139, REQ-0141: the site is the third segment of the group path."""
        self.assertEqual(
            self.row_ids("--site", "airport-hub"),
            [HUB_GAP_EARLY, HUB_READY, HUB_GAP_LATE],
        )
        self.assertEqual(self.row_ids("--site", "north-depot"), [DEPOT_GAP])

    def test_REQ_0141_category_name_in_another_segment_selects_no_rows(self):
        """REQ-0141: first and second segment names are not sites."""
        for name in ("operations", "delivery", "pickup"):
            with self.subTest(site=name):
                self.assertEqual(self.row_ids("--site", name), [])

    def test_REQ_0139_gaps_only_keeps_id_order(self):
        """REQ-0139, REQ-0141: gap rows of the site stay in stable ID order."""
        for order in ((), ("--order", "id")):
            with self.subTest(order=order):
                self.assertEqual(
                    self.row_ids("--site", "airport-hub", "--gaps-only", *order),
                    [HUB_GAP_EARLY, HUB_GAP_LATE],
                )

    def test_REQ_0140_csv_export_has_the_json_row_ids(self):
        """REQ-0140, REQ-0141: Export Audit CSV has the scoped matrix row IDs."""
        for args in (
            ("--site", "airport-hub"),
            ("--site", "airport-hub", "--gaps-only"),
        ):
            with self.subTest(args=args):
                expected = self.row_ids(*args)
                self.assertTrue(expected)
                self.assertEqual(self.csv_ids(*args), expected)
