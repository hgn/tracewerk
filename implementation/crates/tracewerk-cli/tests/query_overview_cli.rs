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
