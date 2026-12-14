use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;
use tracewerk_core::{
    ProvenanceQuery, RepairGroupBy, RepairsQuery, query_evidence_provenance_workspace,
    query_repairs_workspace,
};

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
fn req_0141_req_0135_req_0138_cli_query_repairs_and_provenance_headless_json_determinism_and_core_parity()
 {
    let northline = workspace_manifest("northline");
    let northline_str = northline.to_str().expect("utf8 path");
    let market_bell = workspace_manifest("small-startup-minimal");
    let market_bell_str = market_bell.to_str().expect("utf8 path");

    for (manifest_path, manifest_str) in [
        (northline.as_path(), northline_str),
        (market_bell.as_path(), market_bell_str),
    ] {
        let r1 = run_cli(&[
            "query",
            "repairs",
            "--manifest",
            manifest_str,
            "--format",
            "json",
        ]);
        let r2 = run_cli(&[
            "query",
            "repairs",
            "--manifest",
            manifest_str,
            "--format",
            "json",
        ]);
        assert_eq!(r1.status.code(), Some(0));
        assert_eq!(r1.stdout, r2.stdout, "repairs JSON must be deterministic");
        let cli_repairs: Value = serde_json::from_slice(&r1.stdout).expect("parse repairs json");
        let core_repairs =
            query_repairs_workspace(manifest_path, &RepairsQuery::default()).expect("core repairs");
        let core_val = serde_json::to_value(core_repairs).expect("core to json");
        assert_eq!(cli_repairs, core_val);
    }

    let p1 = run_cli(&[
        "query",
        "provenance",
        "--id",
        "6E6981A35D3D9E56",
        "--manifest",
        northline_str,
        "--format",
        "json",
    ]);
    let p2 = run_cli(&[
        "query",
        "provenance",
        "--id",
        "6E6981A35D3D9E56",
        "--manifest",
        northline_str,
        "--format",
        "json",
    ]);
    assert_eq!(p1.status.code(), Some(0));
    assert_eq!(
        p1.stdout, p2.stdout,
        "provenance JSON must be deterministic"
    );
    let cli_prov: Value = serde_json::from_slice(&p1.stdout).expect("parse provenance json");
    let core_prov = query_evidence_provenance_workspace(
        &northline,
        &ProvenanceQuery {
            id: Some("6E6981A35D3D9E56".to_string()),
        },
    )
    .expect("core provenance");
    assert_eq!(
        cli_prov,
        serde_json::to_value(core_prov).expect("core provenance json")
    );
}

#[test]
fn req_0141_cli_query_repairs_category_search_and_group_by_flags() {
    let northline = workspace_manifest("northline");
    let northline_str = northline.to_str().expect("utf8 path");
    let out = run_cli(&[
        "query",
        "repairs",
        "--manifest",
        northline_str,
        "--category",
        "skipped",
        "--search",
        "test_dispatch.py",
        "--group-by",
        "source",
        "--format",
        "json",
    ]);
    assert_eq!(out.status.code(), Some(0));
    let cli_json: Value = serde_json::from_slice(&out.stdout).expect("parse json");
    let core = query_repairs_workspace(
        &northline,
        &RepairsQuery {
            search: Some("test_dispatch.py".to_string()),
            category: Some("skipped".to_string()),
            group_by: RepairGroupBy::Source,
            page: None,
            page_size: None,
        },
    )
    .expect("core repairs");
    assert_eq!(cli_json, serde_json::to_value(core).expect("core json"));
}
