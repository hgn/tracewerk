use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;
use tracewerk_core::{MatrixOrder, MatrixQuery, query_matrix_workspace, render_matrix_csv};

fn tracewerk_bin() -> &'static str {
    env!("CARGO_BIN_EXE_tracewerk")
}

fn workspace_manifest(scenario: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join("tests/scenarios")
        .join(scenario)
        .join("workspace/tracewerk.toml")
}

fn run_cli(args: &[&str]) -> std::process::Output {
    Command::new(tracewerk_bin())
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(args)
        .output()
        .expect("run tracewerk cli")
}

#[test]
fn req_0141_req_0139_cli_query_matrix_headless_json_determinism_and_core_parity() {
    let northline = workspace_manifest("northline");
    let northline_str = northline.to_str().expect("utf8 path");
    let market_bell = workspace_manifest("small-startup-minimal");
    let market_bell_str = market_bell.to_str().expect("utf8 path");

    for (manifest_path, manifest_str, extra) in [
        (
            northline.as_path(),
            northline_str,
            vec![
                "--group",
                "records:delivery",
                "--descendants",
                "--failed-only",
            ],
        ),
        (market_bell.as_path(), market_bell_str, vec![]),
    ] {
        let mut args = vec![
            "query",
            "matrix",
            "--manifest",
            manifest_str,
            "--format",
            "json",
        ];
        args.extend(extra.iter().copied());

        let out1 = run_cli(&args);
        let out2 = run_cli(&args);
        assert!(
            out1.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&out1.stderr)
        );
        assert_eq!(
            out1.stdout, out2.stdout,
            "matrix JSON must be deterministic"
        );

        let cli_json: Value = serde_json::from_slice(&out1.stdout).expect("valid JSON");
        let core_query = if extra.is_empty() {
            MatrixQuery::default()
        } else {
            MatrixQuery {
                group: Some("records:delivery".to_string()),
                descendants: true,
                failed_only: true,
                order: MatrixOrder::Id,
                ..Default::default()
            }
        };
        let core_res = query_matrix_workspace(manifest_path, &core_query).expect("core matrix");
        let core_json = serde_json::to_value(&core_res).expect("serialize core result");
        assert_eq!(cli_json, core_json);
    }

    // Invalid --columns, --order, and --page must exit 2.
    let bad_col = run_cli(&[
        "query",
        "matrix",
        "--manifest",
        market_bell_str,
        "--columns",
        "arch,unknown_col",
    ]);
    assert_eq!(bad_col.status.code(), Some(2));

    let bad_order = run_cli(&[
        "query",
        "matrix",
        "--manifest",
        market_bell_str,
        "--order",
        "invalid",
    ]);
    assert_eq!(bad_order.status.code(), Some(2));

    let bad_page = run_cli(&[
        "query",
        "matrix",
        "--manifest",
        market_bell_str,
        "--page",
        "0",
    ]);
    assert_eq!(bad_page.status.code(), Some(2));
}

#[test]
fn req_0140_req_0141_cli_query_matrix_csv_contains_scoped_ids_and_visible_columns() {
    let northline = workspace_manifest("northline");
    let northline_str = northline.to_str().expect("utf8 path");

    let out = run_cli(&[
        "query",
        "matrix",
        "--manifest",
        northline_str,
        "--group",
        "records:delivery",
        "--descendants",
        "--columns",
        "arch,junit_run",
        "--format",
        "csv",
    ]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let csv = String::from_utf8(out.stdout).expect("utf8 csv");
    let core_res = query_matrix_workspace(
        &northline,
        &MatrixQuery {
            group: Some("records:delivery".to_string()),
            descendants: true,
            columns: Some(vec!["arch".to_string(), "junit_run".to_string()]),
            ..Default::default()
        },
    )
    .expect("core matrix");
    assert_eq!(csv, render_matrix_csv(&core_res));

    let header = csv.lines().next().expect("csv header");
    assert_eq!(header, "id,title,group,covered,readiness,arch,junit_run");
    for row in &core_res.rows {
        assert!(
            csv.lines()
                .skip(1)
                .any(|line| line.starts_with(&format!("{},", row.id))),
            "missing scoped row {} in CSV",
            row.id
        );
    }
}

#[test]
fn req_0141_cli_query_matrix_site_gaps_order_and_ungrouped_parity() {
    let northline = workspace_manifest("northline");
    let northline_str = northline.to_str().expect("utf8 path");
    let market_bell = workspace_manifest("small-startup-minimal");
    let market_bell_str = market_bell.to_str().expect("utf8 path");

    // Northline with a valid --site, --gaps-only, and --order gaps-first.
    let out_nl = run_cli(&[
        "query",
        "matrix",
        "--manifest",
        northline_str,
        "--site",
        "airport-hub",
        "--gaps-only",
        "--order",
        "gaps-first",
        "--format",
        "json",
    ]);
    assert!(
        out_nl.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_nl.stderr)
    );
    let cli_nl: Value = serde_json::from_slice(&out_nl.stdout).expect("valid JSON");
    let core_nl = query_matrix_workspace(
        &northline,
        &MatrixQuery {
            site: Some("airport-hub".to_string()),
            gaps_only: true,
            order: MatrixOrder::GapsFirst,
            ..Default::default()
        },
    )
    .expect("core northline site query");
    assert_eq!(cli_nl, serde_json::to_value(&core_nl).expect("core json"));
    assert!(
        core_nl.scoped_count > 0,
        "valid Northline site 'airport-hub' must return rows"
    );

    // A category name used as --site must yield no rows.
    let out_cat = run_cli(&[
        "query",
        "matrix",
        "--manifest",
        northline_str,
        "--site",
        "delivery",
        "--gaps-only",
        "--format",
        "json",
    ]);
    assert!(
        out_cat.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_cat.stderr)
    );
    let cli_cat: Value = serde_json::from_slice(&out_cat.stdout).expect("valid JSON");
    assert_eq!(
        cli_cat["scoped_count"], 0,
        "category segment 'delivery' must not match as a site"
    );

    // Market Bell (ungrouped) must emit empty category_rollups.
    let out_mb = run_cli(&[
        "query",
        "matrix",
        "--manifest",
        market_bell_str,
        "--format",
        "json",
    ]);
    assert!(
        out_mb.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_mb.stderr)
    );
    let cli_mb: Value = serde_json::from_slice(&out_mb.stdout).expect("valid JSON");
    let core_mb = query_matrix_workspace(&market_bell, &MatrixQuery::default())
        .expect("core market bell query");
    assert_eq!(cli_mb, serde_json::to_value(&core_mb).expect("core json"));
    assert_eq!(
        cli_mb["category_rollups"].as_array().map(Vec::len),
        Some(0),
        "ungrouped Market Bell must return empty category_rollups"
    );
}
