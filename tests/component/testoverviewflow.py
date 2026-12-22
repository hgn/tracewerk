from helpers import TracewerkTest, source


STATIC_ONLY = "B000000000000001"
JUNIT_ONLY = "B000000000000002"
BOTH = "B000000000000003"
NEITHER = "B000000000000004"


def band_counts(document, band):
    """Find a band as an object key or as a keyed record, at any depth."""
    found = []
    if isinstance(document, dict):
        if band in document:
            value = document[band]
            if isinstance(value, dict):
                value = value.get("count", value.get("weight"))
            found.append(value)
        if band in (document.get("key"), document.get("id"), document.get("band")):
            found.append(document.get("count", document.get("weight")))
        for child in document.values():
            found += band_counts(child, band)
    elif isinstance(document, list):
        for child in document:
            found += band_counts(child, band)
    return found


class OverviewFlow(TracewerkTest):
    def overview(self):
        self.workspace.write(
            "docs/requirements.md",
            "".join(
                f"## TW:DEF:{req_id} {title}\nThe system records {title}.\n\n"
                for req_id, title in (
                    (STATIC_ONLY, "static only"),
                    (JUNIT_ONLY, "JUnit only"),
                    (BOTH, "both kinds"),
                    (NEITHER, "no evidence"),
                )
            ),
        )
        # ARCH only, IMPL only, ARCH and IMPL, neither.
        self.workspace.write(
            "src/links.txt",
            f"TW:ARCH:{STATIC_ONLY}\n"
            f"TW:IMPL:{JUNIT_ONLY}\n"
            f"TW:ARCH:{BOTH}\n"
            f"TW:IMPL:{BOTH}\n"
            f"TW:VER:{STATIC_ONLY}\n"
            f"TW:VER:{BOTH}\n",
        )
        self.workspace.write(
            "reports/junit.xml",
            '<testsuite name="suite">\n'
            f'<testcase classname="suite" name="second_TW_VER_{JUNIT_ONLY}"/>\n'
            f'<testcase classname="suite" name="third_TW_VER_{BOTH}"/>\n'
            "</testsuite>\n",
        )
        self.workspace.manifest(
            source("markdown", "docs", "requirements.md"),
            source("text", "src", "links.txt"),
            source("junit", "reports", "junit.xml"),
        )
        result = self.stable_cli(
            "query", "overview", "--manifest", "tracewerk.toml", "--format", "json",
        )
        return self.read_json(result)

    def assert_band(self, document, band, expected):
        counts = band_counts(document, band)
        self.assertEqual(counts, [expected], f"band {band!r} in {document!r}")

    def test_req_0129_ver_links_counts_each_verified_requirement_once(self):
        """REQ-0129"""
        self.assert_band(self.overview(), "ver_links", 3)

    def test_req_0129_arch_impl_links_counts_each_linked_requirement_once(self):
        """REQ-0129"""
        self.assert_band(self.overview(), "arch_impl_links", 3)
