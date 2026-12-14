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

        // Structural findings match violations + warnings
        assert_eq!(overview_a.findings.violations, report.violations.len());
        assert_eq!(overview_a.findings.warnings, report.warnings.len());
        assert_eq!(
            overview_a.findings.total,
            report.violations.len() + report.warnings.len()
        );

        // 4-group flow bands sum to total requirements
        assert_eq!(overview_a.flow.bands.len(), 4);
        let flow_sum: usize = overview_a.flow.bands.iter().map(|b| b.count).sum();
        assert_eq!(flow_sum, report.summary.total);
        assert_eq!(overview_a.flow.total_requirements, report.summary.total);

        // Active context is populated when requirements exist
        assert!(overview_a.active_context.is_some());
    }
}
