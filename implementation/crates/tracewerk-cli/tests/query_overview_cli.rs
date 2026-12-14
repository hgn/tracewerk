use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;
use tracewerk_core::overview::{OverviewQuery, query_overview_workspace};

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

fn run_overview_cli(manifest: &std::path::Path) -> std::process::Output {
    Command::new(tracewerk_bin())
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args([
            "query",
            "overview",
            "--manifest",
            manifest.to_str().expect("utf8 path"),
            "--format",
            "json",
        ])
        .output()
        .expect("run tracewerk query overview")
}

#[test]
fn req_0129_req_0141_cli_query_overview_json_headless_deterministic_and_matches_core() {
    for scenario in ["northline", "small-startup-minimal"] {
        let manifest = workspace_manifest(scenario);
        let out_a = run_overview_cli(&manifest);
        let out_b = run_overview_cli(&manifest);

        assert!(
            out_a.status.success(),
            "CLI exited with {:?}: {}",
            out_a.status.code(),
            String::from_utf8_lossy(&out_a.stderr)
        );
        assert_eq!(
            out_a.stdout, out_b.stdout,
            "overview JSON must be byte-identical across runs on {scenario}"
        );

        let cli_json: Value = serde_json::from_slice(&out_a.stdout).expect("valid JSON");
        let core_result =
            query_overview_workspace(&manifest, &OverviewQuery::default()).expect("core overview");
        let core_json = serde_json::to_value(&core_result).expect("serialize core overview");
        assert_eq!(
            cli_json, core_json,
            "CLI JSON must match core on {scenario}"
        );
    }

    let bad_manifest = PathBuf::from("/nonexistent/tracewerk.toml");
    let bad_out = run_overview_cli(&bad_manifest);
    assert_eq!(bad_out.status.code(), Some(2));
}

fn run_query_cli(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_tracewerk"))
        .args(args)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .expect("run tracewerk query")
}

#[test]
fn req_0141_cli_exposes_trace_repairs_and_matrix_queries_deterministically() {
    let manifest = workspace_manifest("northline");
    let manifest_str = manifest.to_str().expect("utf8 manifest path");

    // 1. matrix JSON + CSV
    let m1 = run_query_cli(&[
        "query",
        "matrix",
        "--manifest",
        manifest_str,
        "--format",
        "json",
        "--page",
        "1",
        "--page-size",
        "5",
    ]);
    let m2 = run_query_cli(&[
        "query",
        "matrix",
        "--manifest",
        manifest_str,
        "--format",
        "json",
        "--page",
        "1",
        "--page-size",
        "5",
    ]);
    assert_eq!(m1.status.code(), Some(0));
    assert_eq!(m1.stdout, m2.stdout);
    let m_json: serde_json::Value = serde_json::from_slice(&m1.stdout).expect("valid matrix json");
    assert_eq!(m_json["scoped_count"], 5000);
    assert_eq!(m_json["rows"].as_array().map(|a| a.len()), Some(5));

    let csv_out = run_query_cli(&[
        "query",
        "matrix",
        "--manifest",
        manifest_str,
        "--format",
        "csv",
        "--page",
        "1",
        "--page-size",
        "2",
    ]);
    assert_eq!(csv_out.status.code(), Some(0));
    let csv_text = String::from_utf8(csv_out.stdout).expect("utf8 csv");
    assert!(csv_text.starts_with("id,title,group,covered,readiness,"));

    // 2. repairs JSON
    let r1 = run_query_cli(&[
        "query",
        "repairs",
        "--manifest",
        manifest_str,
        "--format",
        "json",
    ]);
    assert_eq!(r1.status.code(), Some(0));
    let r_json: serde_json::Value = serde_json::from_slice(&r1.stdout).expect("valid repairs json");
    assert!(r_json["total_items"].as_u64().unwrap_or(0) > 0);
    assert!(
        r_json["counts_by_category"]["structural_finding"]
            .as_u64()
            .unwrap_or(0)
            > 0
    );

    // 3. trace JSON
    let t1 = run_query_cli(&[
        "query",
        "trace",
        "002072C6FE034A0E",
        "--manifest",
        manifest_str,
        "--format",
        "json",
        "--depth",
        "2",
    ]);
    assert_eq!(t1.status.code(), Some(0));
    let t_json: serde_json::Value = serde_json::from_slice(&t1.stdout).expect("valid trace json");
    assert_eq!(t_json["focus_id"], "002072C6FE034A0E");
    assert!(!t_json["nodes"].as_array().unwrap().is_empty());

    let bad_trace = run_query_cli(&[
        "query",
        "trace",
        "NONEXISTENT_ID",
        "--manifest",
        manifest_str,
        "--format",
        "json",
    ]);
    assert_eq!(bad_trace.status.code(), Some(2));
}

#[test]
fn req_0129_req_0141_cli_query_overview_active_id_and_priority_limit_match_core() {
    let manifest = workspace_manifest("northline");
    let manifest_str = manifest.to_str().expect("utf8 manifest path");

    let args = [
        "query",
        "overview",
        "--manifest",
        manifest_str,
        "--active-id",
        "002072C6FE034A0E",
        "--priority-limit",
        "5",
        "--format",
        "json",
    ];
    let out_a = run_query_cli(&args);
    let out_b = run_query_cli(&args);
    assert_eq!(out_a.status.code(), Some(0));
    assert_eq!(
        out_a.stdout, out_b.stdout,
        "overview JSON with active-id and priority-limit must be byte-identical across runs"
    );

    let cli_json: Value = serde_json::from_slice(&out_a.stdout).expect("valid overview JSON");
    let core_result = query_overview_workspace(
        &manifest,
        &OverviewQuery {
            active_id: Some("002072C6FE034A0E".to_string()),
            priority_limit: Some(5),
        },
    )
    .expect("core overview");
    let core_json = serde_json::to_value(&core_result).expect("serialize core overview");
    assert_eq!(cli_json, core_json);
    assert_eq!(
        cli_json["active_context"]["id"].as_str(),
        Some("002072C6FE034A0E")
    );
    assert!(cli_json["priority_queue"].as_array().map_or(0, Vec::len) <= 5);
}
