use std::collections::BTreeSet;
use std::path::PathBuf;

use tracewerk_core::check::check_workspace;
use tracewerk_core::manifest::load_manifest;
use tracewerk_core::overview::{OverviewQuery, query_overview, query_overview_workspace};
use tracewerk_core::report::build_check_report;

fn workspace_manifest(scenario: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join("tests/scenarios")
        .join(scenario)
        .join("workspace/tracewerk.toml")
}

#[test]
fn req_0129_req_0141_overview_matches_core_analysis_on_northline_and_market_bell() {
    for scenario in ["northline", "small-startup-minimal"] {
        let manifest_path = workspace_manifest(scenario);
        let root = manifest_path.parent().expect("workspace root");
        let manifest = load_manifest(&manifest_path).expect("load manifest");
        let outcome = check_workspace(root, &manifest);
        let report = build_check_report(&outcome).expect("check report");

        let overview_a = query_overview_workspace(&manifest_path, &OverviewQuery::default())
            .expect("query overview");
        let overview_b = query_overview(&report, &manifest.groups, &OverviewQuery::default());
        assert_eq!(
            overview_a, overview_b,
            "pure vs workspace query on {scenario}"
        );

        // Coverage matches core summary
        assert_eq!(overview_a.coverage.total, report.summary.total);
        assert_eq!(overview_a.coverage.active, report.summary.active);
        assert_eq!(overview_a.coverage.waived, report.summary.waived);
        assert_eq!(overview_a.coverage.deprecated, report.summary.deprecated);
        assert_eq!(overview_a.coverage.covered, report.summary.covered);
        assert_eq!(overview_a.coverage.uncovered, report.summary.uncovered);
        assert!(
            (overview_a.coverage.coverage_percent - report.summary.coverage_percent).abs() < 1e-9
        );

        // Distinct testcase totals match core ver_tests
        let mut passed = BTreeSet::new();
        let mut failed = BTreeSet::new();
        let mut skipped = BTreeSet::new();
        for req in &report.requirements {
            for tc in &req.ver_tests {
                let key = (tc.classname.as_str(), tc.name.as_str());
                match tc.outcome {
                    "passed" => {
                        passed.insert(key);
                    }
                    "failed" => {
                        failed.insert(key);
                    }
                    "skipped" => {
                        skipped.insert(key);
                    }
                    other => panic!("unexpected outcome {other}"),
                }
            }
        }
        assert_eq!(overview_a.testcases.passed, passed.len());
        assert_eq!(overview_a.testcases.failed, failed.len());
        assert_eq!(overview_a.testcases.skipped, skipped.len());
        assert_eq!(
            overview_a.testcases.total,
            passed.len() + failed.len() + skipped.len()
        );

        // Structural findings exclude E_TEST_FAILED testcase failures + include warnings
        let expected_structural = report
            .violations
            .iter()
            .filter(|v| v.code != tracewerk_core::error::E_TEST_FAILED)
            .count();
        assert_eq!(overview_a.findings.violations, expected_structural);
        assert_eq!(overview_a.findings.warnings, report.warnings.len());
        assert_eq!(
            overview_a.findings.total,
            expected_structural + report.warnings.len()
        );
        assert!(
            !overview_a
                .findings
                .by_code
                .contains_key(tracewerk_core::error::E_TEST_FAILED)
        );

        // 6-band flow covers requirements, ARCH/IMPL links, VER links, and JUnit outcomes
        assert_eq!(overview_a.flow.bands.len(), 6);
        assert_eq!(overview_a.flow.total_requirements, report.summary.total);
        let band_count = |key: &str| {
            overview_a
                .flow
                .bands
                .iter()
                .find(|b| b.key == key)
                .map(|b| b.count)
                .unwrap_or_else(|| panic!("missing flow band {key}"))
        };
        let expected_arch_impl = report
            .requirements
            .iter()
            .filter(|r| !r.arch_links.is_empty() || !r.impl_links.is_empty())
            .count();
        let expected_ver_links = report
            .requirements
            .iter()
            .filter(|r| !r.ver_static_links.is_empty() || !r.ver_tests.is_empty())
            .count();
        assert_eq!(band_count("requirements"), report.summary.total);
        assert_eq!(band_count("arch_impl_links"), expected_arch_impl);
        assert_eq!(band_count("ver_links"), expected_ver_links);
        assert_eq!(band_count("junit_passed"), passed.len());
        assert_eq!(band_count("junit_skipped"), skipped.len());
        assert_eq!(band_count("junit_failed"), failed.len());

        // Active context is populated when requirements exist
        assert!(overview_a.active_context.is_some());

        // Following junit_passed flow band filters requirements to those with passing JUnit tests
        let passed_band = overview_a
            .flow
            .bands
            .iter()
            .find(|b| b.key == "junit_passed")
            .expect("junit_passed band");
        let passed_categories = tracewerk_core::query_categories(
            &report,
            &manifest.groups,
            &tracewerk_core::CategoryQuery {
                health: passed_band.health_filter.clone(),
                ..Default::default()
            },
        );
        let expected_passed_reqs = report
            .requirements
            .iter()
            .filter(|r| r.ver_tests.iter().any(|tc| tc.outcome == "passed"))
            .count();
        assert_eq!(passed_categories.total_rows, expected_passed_reqs);
        if scenario == "northline" {
            assert_eq!(passed_categories.total_rows, passed_band.count);
        }
    }
}

#[test]
fn req_0141_repairs_category_filter_runs_in_core_before_paging() {
    let manifest_path = workspace_manifest("northline");
    let overview = query_overview_workspace(&manifest_path, &OverviewQuery::default())
        .expect("query overview");

    let cases = [
        ("failed", overview.testcases.failed),
        ("skipped", overview.testcases.skipped),
        ("structural_finding", overview.findings.total),
    ];

    for (cat, expected_total) in cases {
        let paged = tracewerk_core::repairs::query_repairs_workspace(
            &manifest_path,
            &tracewerk_core::repairs::RepairsQuery {
                search: None,
                category: Some(cat.to_string()),
                group_by: tracewerk_core::repairs::RepairGroupBy::CauseCategory,
                page: Some(1),
                page_size: Some(2),
            },
        )
        .expect("query repairs by category");

        assert_eq!(
            paged.total_items, expected_total,
            "total_items for category {cat} must reflect all matching items before paging"
        );
        assert!(paged.items.len() <= 2);
        assert!(
            paged.items.iter().all(|item| item.category == cat),
            "all returned items must match category {cat}"
        );
    }
}

fn stub_location(file: &str, line: u32) -> tracewerk_core::coverage::Location {
    tracewerk_core::coverage::Location {
        file: file.to_string(),
        line,
        origin: "default".to_string(),
    }
}

fn stub_requirement(
    id: &str,
    arch_links: Vec<tracewerk_core::coverage::Location>,
    impl_links: Vec<tracewerk_core::coverage::Location>,
) -> tracewerk_core::report::ReportRequirement {
    tracewerk_core::report::ReportRequirement {
        id: id.to_string(),
        title: format!("Requirement {id}"),
        status: "active".to_string(),
        coverage_rule: "any".to_string(),
        covered: !arch_links.is_empty() || !impl_links.is_empty(),
        verification_state: tracewerk_core::verdict::VerificationState::Unverified,
        note: String::new(),
        attributes: std::collections::BTreeMap::new(),
        file: "specs/requirements.md".to_string(),
        line: 1,
        origin: "default".to_string(),
        parent_ids: Vec::new(),
        child_ids: Vec::new(),
        arch_links,
        impl_links,
        ver_static_links: Vec::new(),
        ver_tests: Vec::new(),
    }
}

#[test]
fn arch_impl_links_counts_requirements_with_either_role() {
    // 3 ARCH links and 4 IMPL links across 6 requirements (plus 1 unlinked):
    // REQ-0001 has both ARCH and IMPL; REQ-0002..0003 have ARCH only;
    // REQ-0004..0006 have IMPL only; REQ-0007 has neither.
    let requirements = vec![
        stub_requirement(
            "REQ-0001",
            vec![stub_location("docs/arch.md", 10)],
            vec![stub_location("src/a.rs", 1)],
        ),
        stub_requirement("REQ-0002", vec![stub_location("docs/arch.md", 20)], vec![]),
        stub_requirement("REQ-0003", vec![stub_location("docs/arch.md", 30)], vec![]),
        stub_requirement("REQ-0004", vec![], vec![stub_location("src/b.rs", 1)]),
        stub_requirement("REQ-0005", vec![], vec![stub_location("src/c.rs", 1)]),
        stub_requirement("REQ-0006", vec![], vec![stub_location("src/d.rs", 1)]),
        stub_requirement("REQ-0007", vec![], vec![]),
    ];
    let report = tracewerk_core::report::CheckReport {
        schema_version: tracewerk_core::report::REPORT_SCHEMA_VERSION,
        status: "fail",
        gate_mode: "strict",
        coverage_threshold: 0.0,
        summary: tracewerk_core::report::ReportSummary {
            total: 7,
            active: 7,
            waived: 0,
            deprecated: 0,
            covered: 6,
            uncovered: 1,
            coverage_percent: 600.0 / 7.0,
        },
        requirements,
        violations: Vec::new(),
        warnings: Vec::new(),
    };

    let overview = query_overview(
        &report,
        &std::collections::BTreeMap::new(),
        &OverviewQuery::default(),
    );
    let band = overview
        .flow
        .bands
        .iter()
        .find(|b| b.key == "arch_impl_links")
        .expect("arch_impl_links band");
    assert_eq!(band.count, 6);
    assert_eq!(band.sample_id.as_deref(), Some("REQ-0001"));
}

#[test]
fn req_0129_ver_links_counts_requirements_with_static_ver_or_junit_testcase() {
    let mut junit_only = stub_requirement("REQ-0001", vec![], vec![stub_location("src/a.rs", 1)]);
    junit_only.covered = true;
    junit_only.verification_state = tracewerk_core::verdict::VerificationState::Verified;
    junit_only
        .ver_tests
        .push(tracewerk_core::coverage::VerTest {
            classname: "tests::smoke".to_string(),
            name: "TW_VER_REQ_0001_passes".to_string(),
            outcome: "passed",
            origin: "default".to_string(),
        });

    let report = tracewerk_core::report::CheckReport {
        schema_version: tracewerk_core::report::REPORT_SCHEMA_VERSION,
        status: "pass",
        gate_mode: "strict",
        coverage_threshold: 0.0,
        summary: tracewerk_core::report::ReportSummary {
            total: 1,
            active: 1,
            waived: 0,
            deprecated: 0,
            covered: 1,
            uncovered: 0,
            coverage_percent: 100.0,
        },
        requirements: vec![junit_only],
        violations: Vec::new(),
        warnings: Vec::new(),
    };

    let overview = query_overview(
        &report,
        &std::collections::BTreeMap::new(),
        &OverviewQuery::default(),
    );
    let band = overview
        .flow
        .bands
        .iter()
        .find(|b| b.key == "ver_links")
        .expect("ver_links band");
    assert_eq!(band.count, 1);
    assert_eq!(band.sample_id.as_deref(), Some("REQ-0001"));
}
