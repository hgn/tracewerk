use std::collections::BTreeMap;
use std::path::PathBuf;

use tracewerk_core::coverage::VerTest;
use tracewerk_core::report::{CheckReport, ReportRequirement, ReportSummary};
use tracewerk_core::verdict::VerificationState;
use tracewerk_core::{
    MatrixOrder, MatrixQuery, UNCATEGORIZED_PATH, format_matrix_citation, query_matrix,
    query_matrix_workspace,
};

fn scenario_manifest(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join("tests/scenarios")
        .join(name)
        .join("workspace/tracewerk.toml")
}

#[test]
fn req_0139_matrix_query_reports_direct_evidence_junit_outcome_readiness_and_category_rollups() {
    let manifest = scenario_manifest("northline");
    let result = query_matrix_workspace(
        &manifest,
        &MatrixQuery {
            group: Some("records:delivery".to_string()),
            descendants: true,
            order: MatrixOrder::Id,
            ..Default::default()
        },
    )
    .expect("northline matrix query");

    assert_eq!(result.scoped_count, result.rows.len());
    assert!(!result.rows.is_empty());
    assert!(!result.category_rollups.is_empty());

    // OPS-000100 (6E6981A35D3D9E56) is in scheduling:dispatch with failed JUnit run.
    let ops_100 = result
        .rows
        .iter()
        .find(|r| r.id == "6E6981A35D3D9E56")
        .expect("OPS-000100 row");
    assert_eq!(ops_100.arch.state, "present");
    assert_eq!(ops_100.impl_cell.state, "present");
    assert_eq!(ops_100.ver_link.state, "present");
    assert_eq!(ops_100.junit_run.state, "failed");
    assert_eq!(ops_100.readiness, "blocked");
    assert!(!ops_100.has_gap);

    let impl_loc = ops_100
        .impl_cell
        .locations
        .iter()
        .find(|l| l.file == "src/delivery.py")
        .expect("impl location");
    assert_eq!(impl_loc.editability, "editable");
    assert_eq!(impl_loc.role, "IMPL");

    // JUnit cell must expose report reason, generated report location, and editable test location.
    assert_eq!(
        ops_100.junit_run.message.as_deref(),
        Some("Shipment missed the dispatch window")
    );
    assert!(
        ops_100
            .junit_run
            .locations
            .iter()
            .any(|l| l.editability == "generated" && l.file.ends_with(".xml")),
        "expected generated JUnit report location, got {:?}",
        ops_100.junit_run.locations
    );
    assert!(
        ops_100
            .junit_run
            .locations
            .iter()
            .any(|l| l.editability == "editable" && l.file == "tests/test_dispatch.py"),
        "expected editable test source location, got {:?}",
        ops_100.junit_run.locations
    );
}

#[test]
fn req_0139_branch_rollups_match_qualifying_numerators_and_n_denominator() {
    let manifest = scenario_manifest("northline");
    // Page size 1 so we prove rollups are computed over all scoped rows before paging.
    let paged = query_matrix_workspace(
        &manifest,
        &MatrixQuery {
            page: Some(1),
            page_size: Some(1),
            ..Default::default()
        },
    )
    .expect("paged northline matrix");
    let full = query_matrix_workspace(&manifest, &MatrixQuery::default()).expect("full northline");

    assert_eq!(paged.rows.len(), 1);
    assert_eq!(paged.scoped_count, full.scoped_count);
    assert_eq!(paged.category_rollups, full.category_rollups);

    for branch in ["scheduling", "scheduling:dispatch", UNCATEGORIZED_PATH] {
        let rollup = full
            .category_rollups
            .iter()
            .find(|r| r.path == branch)
            .unwrap_or_else(|| panic!("missing rollup for {branch}"));

        let matching_rows: Vec<_> = full
            .rows
            .iter()
            .filter(|r| {
                if branch == UNCATEGORIZED_PATH {
                    r.group.is_none()
                } else {
                    r.group.as_deref().is_some_and(|g| {
                        g == branch
                            || g.strip_prefix(branch)
                                .is_some_and(|rest| rest.starts_with(':'))
                    })
                }
            })
            .collect();

        let n = matching_rows.len();
        assert_eq!(rollup.total, n, "denominator mismatch for {branch}");
        assert_eq!(
            rollup.column_totals.get("arch").copied(),
            Some(
                matching_rows
                    .iter()
                    .filter(|r| r.arch.state == "present")
                    .count()
            )
        );
        assert_eq!(
            rollup.column_totals.get("impl").copied(),
            Some(
                matching_rows
                    .iter()
                    .filter(|r| r.impl_cell.state == "present")
                    .count()
            )
        );
        assert_eq!(
            rollup.column_totals.get("ver_link").copied(),
            Some(
                matching_rows
                    .iter()
                    .filter(|r| r.ver_link.state == "present")
                    .count()
            )
        );
        assert_eq!(
            rollup.column_totals.get("junit_run").copied(),
            Some(
                matching_rows
                    .iter()
                    .filter(|r| r.junit_run.state == "passed")
                    .count()
            )
        );
        assert_eq!(
            rollup.gap_count,
            matching_rows.iter().filter(|r| r.has_gap).count()
        );
        assert_eq!(
            rollup.failed_count,
            matching_rows
                .iter()
                .filter(|r| r.junit_run.state == "failed")
                .count()
        );
        assert_eq!(
            rollup.ready_count,
            matching_rows
                .iter()
                .filter(|r| r.readiness == "ready")
                .count()
        );
    }
}

#[test]
fn req_0139_market_bell_transitively_covered_parent_has_absent_direct_junit() {
    let manifest = scenario_manifest("small-startup-minimal");
    let result = query_matrix_workspace(&manifest, &MatrixQuery::default()).expect("market bell");

    assert_eq!(result.scoped_count, 5);
    let parent = result
        .rows
        .iter()
        .find(|r| r.id == "0EDC0D4A91B7062F")
        .expect("Support prepaid pickup parent");
    assert!(parent.covered, "parent is transitively covered");
    assert_eq!(parent.junit_run.state, "absent");
    assert_eq!(parent.junit_run.outcome, None);
    assert_eq!(parent.junit_run.testcase, None);
    assert!(parent.has_gap);
}

#[test]
fn req_0139_gaps_and_failed_filters_return_exact_expected_rows() {
    let manifest = scenario_manifest("northline");
    let all = query_matrix_workspace(&manifest, &MatrixQuery::default()).expect("all rows");
    let gaps = query_matrix_workspace(
        &manifest,
        &MatrixQuery {
            gaps_only: true,
            ..Default::default()
        },
    )
    .expect("gaps_only rows");
    let failed = query_matrix_workspace(
        &manifest,
        &MatrixQuery {
            failed_only: true,
            ..Default::default()
        },
    )
    .expect("failed_only rows");

    let expected_gap_ids: Vec<_> = all
        .rows
        .iter()
        .filter(|r| r.has_gap)
        .map(|r| r.id.clone())
        .collect();
    let actual_gap_ids: Vec<_> = gaps.rows.iter().map(|r| r.id.clone()).collect();
    assert_eq!(actual_gap_ids, expected_gap_ids);

    let expected_failed_ids: Vec<_> = all
        .rows
        .iter()
        .filter(|r| r.junit_run.state == "failed")
        .map(|r| r.id.clone())
        .collect();
    let actual_failed_ids: Vec<_> = failed.rows.iter().map(|r| r.id.clone()).collect();
    assert_eq!(actual_failed_ids, expected_failed_ids);
    assert!(actual_failed_ids.contains(&"6E6981A35D3D9E56".to_string()));

    let ops_100 = failed
        .rows
        .iter()
        .find(|r| r.id == "6E6981A35D3D9E56")
        .expect("OPS-000100 in failed rows");
    let loc = ops_100
        .junit_run
        .locations
        .iter()
        .find(|l| l.editability == "editable")
        .expect("editable test location");
    let citation = format_matrix_citation(&ops_100.id, "junit_run", loc);
    assert!(citation.contains("6E6981A35D3D9E56"));
    assert!(citation.contains(&loc.file));
    assert!(citation.contains(&loc.line.to_string()));
}

#[test]
fn req_0139_junit_cell_aggregates_passed_over_skipped_matching_verdict_rule() {
    let req = ReportRequirement {
        id: "AAA1111111111111".to_string(),
        title: "Requirement with skipped and passed testcases".to_string(),
        status: "active".to_string(),
        coverage_rule: "direct".to_string(),
        covered: true,
        verification_state: VerificationState::Verified,
        note: String::new(),
        attributes: BTreeMap::new(),
        file: "reqs/sample.md".to_string(),
        line: 10,
        origin: "workspace".to_string(),
        parent_ids: Vec::new(),
        child_ids: Vec::new(),
        arch_links: Vec::new(),
        impl_links: Vec::new(),
        ver_static_links: Vec::new(),
        ver_tests: vec![
            VerTest {
                classname: "tests.test_sample".to_string(),
                name: "test_skipped_variant".to_string(),
                outcome: "skipped",
                origin: "workspace".to_string(),
            },
            VerTest {
                classname: "tests.test_sample".to_string(),
                name: "test_passed_variant".to_string(),
                outcome: "passed",
                origin: "workspace".to_string(),
            },
        ],
    };
    let report = CheckReport {
        schema_version: 1,
        status: "pass",
        gate_mode: "strict",
        coverage_threshold: 100.0,
        summary: ReportSummary {
            total: 1,
            active: 1,
            waived: 0,
            deprecated: 0,
            covered: 1,
            uncovered: 0,
            coverage_percent: 100.0,
        },
        requirements: vec![req],
        violations: Vec::new(),
        warnings: Vec::new(),
    };

    let result = query_matrix(&report, &MatrixQuery::default());
    assert_eq!(result.scoped_count, 1);
    let row = &result.rows[0];
    assert_eq!(row.junit_run.state, "passed");
    assert_eq!(row.junit_run.outcome.as_deref(), Some("passed"));
    assert_eq!(result.column_totals.get("junit_run").copied(), Some(1));
}

#[test]
fn req_0139_ungrouped_market_bell_returns_empty_category_rollups() {
    let manifest = scenario_manifest("small-startup-minimal");
    let result = query_matrix_workspace(&manifest, &MatrixQuery::default()).expect("market bell");

    assert_eq!(result.scoped_count, 5);
    assert!(
        result.category_rollups.is_empty(),
        "ungrouped workspace must return empty category_rollups, got {:?}",
        result.category_rollups
    );
    assert!(
        result.category_totals.is_empty(),
        "ungrouped workspace must return empty category_totals, got {:?}",
        result.category_totals
    );
    let parent = result
        .rows
        .iter()
        .find(|r| r.id == "0EDC0D4A91B7062F")
        .expect("Support prepaid pickup parent");
    assert!(parent.covered);
    assert_eq!(parent.junit_run.state, "absent");
}

#[test]
fn req_0139_failed_junit_with_complete_direct_links_is_blocked_not_gap() {
    let manifest = scenario_manifest("northline");
    let gaps = query_matrix_workspace(
        &manifest,
        &MatrixQuery {
            group: Some("records:delivery".to_string()),
            descendants: true,
            gaps_only: true,
            ..Default::default()
        },
    )
    .expect("gaps query");
    assert!(
        !gaps.rows.iter().any(|r| r.id == "6E6981A35D3D9E56"),
        "OPS-000100 has complete direct links and must not be reported as a gap"
    );

    let failed = query_matrix_workspace(
        &manifest,
        &MatrixQuery {
            group: Some("records:delivery".to_string()),
            descendants: true,
            failed_only: true,
            ..Default::default()
        },
    )
    .expect("failed query");
    let ops_100 = failed
        .rows
        .iter()
        .find(|r| r.id == "6E6981A35D3D9E56")
        .expect("OPS-000100 in failed rows");
    assert_eq!(ops_100.readiness, "blocked");
    assert!(!ops_100.has_gap);
}

#[test]
fn req_0139_site_filter_matches_only_the_third_group_segment() {
    let manifest = scenario_manifest("northline");

    let valid_site = query_matrix_workspace(
        &manifest,
        &MatrixQuery {
            site: Some("airport-hub".to_string()),
            ..Default::default()
        },
    )
    .expect("valid site query");
    assert!(valid_site.scoped_count > 0);
    assert!(valid_site.rows.iter().all(|row| {
        row.group.as_deref().and_then(|g| g.split(':').nth(2)) == Some("airport-hub")
    }));

    let category_as_site = query_matrix_workspace(
        &manifest,
        &MatrixQuery {
            site: Some("delivery".to_string()),
            gaps_only: true,
            ..Default::default()
        },
    )
    .expect("category name used as site query");
    assert_eq!(
        category_as_site.scoped_count, 0,
        "category segment 'delivery' must not match as a site"
    );
    assert!(category_as_site.rows.is_empty());
}
