//! CLI acceptance tests for REQ-0131 and REQ-0141: `tracewerk query categories`.

use std::path::PathBuf;
use std::process::Command;

use tracewerk_core::{CategoryQuery, query_categories_workspace};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_tracewerk")
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap()
}

fn northline_manifest() -> PathBuf {
    repo_root().join("tests/scenarios/northline/workspace/tracewerk.toml")
}

fn market_bell_manifest() -> PathBuf {
    repo_root().join("tests/scenarios/small-startup-minimal/workspace/tracewerk.toml")
}

#[test]
fn req_0131_req_0141_cli_query_categories_json_headless_deterministic_and_matches_core() {
    let manifest = northline_manifest();
    let manifest_str = manifest.to_str().unwrap();

    let out1 = Command::new(bin())
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args([
            "query",
            "categories",
            "--manifest",
            manifest_str,
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out1.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out1.stderr)
    );
    let out2 = Command::new(bin())
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args([
            "query",
            "categories",
            "--manifest",
            manifest_str,
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert_eq!(out2.status.code(), Some(0));
    assert_eq!(
        out1.stdout, out2.stdout,
        "stdout must be byte-identical across runs"
    );

    let json: serde_json::Value = serde_json::from_slice(&out1.stdout).unwrap();
    let core = query_categories_workspace(&manifest, &CategoryQuery::default()).unwrap();
    let core_json = serde_json::to_value(&core).unwrap();
    assert_eq!(json, core_json);

    let scoped = Command::new(bin())
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args([
            "query",
            "categories",
            "--manifest",
            manifest_str,
            "--format",
            "json",
            "--group",
            "scheduling:dispatch",
            "--descendants",
            "--search",
            "OPS",
            "--health",
            "verified",
            "--kind",
            "REQ",
            "--page",
            "1",
            "--page-size",
            "10",
        ])
        .output()
        .unwrap();
    assert_eq!(
        scoped.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&scoped.stderr)
    );
    let scoped_json: serde_json::Value = serde_json::from_slice(&scoped.stdout).unwrap();
    let scoped_core = query_categories_workspace(
        &manifest,
        &CategoryQuery {
            group: Some("scheduling:dispatch".to_string()),
            descendants: true,
            search: Some("OPS".to_string()),
            health: Some("verified".to_string()),
            kind: Some("REQ".to_string()),
            page: Some(1),
            page_size: Some(10),
        },
    )
    .unwrap();
    assert_eq!(scoped_json, serde_json::to_value(&scoped_core).unwrap());

    let market = market_bell_manifest();
    let market_out = Command::new(bin())
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args([
            "query",
            "categories",
            "--manifest",
            market.to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert_eq!(market_out.status.code(), Some(0));
    let market_json: serde_json::Value = serde_json::from_slice(&market_out.stdout).unwrap();
    let market_core = query_categories_workspace(&market, &CategoryQuery::default()).unwrap();
    assert_eq!(market_json, serde_json::to_value(&market_core).unwrap());

    let bad_page = Command::new(bin())
        .args([
            "query",
            "categories",
            "--manifest",
            manifest_str,
            "--format",
            "json",
            "--page",
            "0",
        ])
        .output()
        .unwrap();
    assert_eq!(bad_page.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad_page.stderr).contains("E_CLI"));

    let missing_manifest = Command::new(bin())
        .args([
            "query",
            "categories",
            "--manifest",
            "/nonexistent/tracewerk.toml",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert_eq!(missing_manifest.status.code(), Some(2));
    assert!(!String::from_utf8_lossy(&missing_manifest.stderr).is_empty());
}
