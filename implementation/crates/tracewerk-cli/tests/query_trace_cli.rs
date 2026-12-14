use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;
use tracewerk_core::{TraceDepth, TraceDirection, TraceQuery, query_trace_workspace};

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

fn run_trace_cli(args: &[&str]) -> std::process::Output {
    Command::new(tracewerk_bin())
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(args)
        .output()
        .expect("run tracewerk query trace")
}

#[test]
fn req_0133_req_0141_cli_query_trace_headless_json_determinism_and_core_parity() {
    let northline = workspace_manifest("northline");
    let northline_str = northline.to_str().expect("utf8 path");
    let market_bell = workspace_manifest("small-startup-minimal");
    let market_bell_str = market_bell.to_str().expect("utf8 path");

    let cases = [
        (
            northline.as_path(),
            northline_str,
            "002072C6FE034A0E",
            TraceDepth::One,
            TraceDirection::Both,
        ),
        (
            northline.as_path(),
            northline_str,
            "002072C6FE034A0E",
            TraceDepth::Two,
            TraceDirection::Upstream,
        ),
        (
            northline.as_path(),
            northline_str,
            "E53F9644B39E4DF2",
            TraceDepth::All,
            TraceDirection::Downstream,
        ),
        (
            market_bell.as_path(),
            market_bell_str,
            "0EDC04B9D2F718AC",
            TraceDepth::Two,
            TraceDirection::Both,
        ),
    ];

    for (manifest, manifest_str, id, depth, direction) in cases {
        let args = [
            "query",
            "trace",
            id,
            "--manifest",
            manifest_str,
            "--format",
            "json",
            "--depth",
            depth.as_str(),
            "--direction",
            direction.as_str(),
        ];
        let out_a = run_trace_cli(&args);
        let out_b = run_trace_cli(&args);
        assert!(
            out_a.status.success(),
            "CLI exited with {:?}: {}",
            out_a.status.code(),
            String::from_utf8_lossy(&out_a.stderr)
        );
        assert_eq!(
            out_a.stdout, out_b.stdout,
            "trace JSON must be byte-identical across runs"
        );

        let cli_json: Value = serde_json::from_slice(&out_a.stdout).expect("valid JSON");
        let core_result = query_trace_workspace(
            manifest,
            &TraceQuery {
                focus_id: id.to_string(),
                depth,
                direction,
            },
        )
        .expect("core trace");
        let core_json = serde_json::to_value(&core_result).expect("serialize core trace");
        assert_eq!(cli_json, core_json, "CLI JSON must match core");
    }

    // Invalid depth, invalid direction, and unknown ID exit 2.
    let bad_depth = run_trace_cli(&[
        "query",
        "trace",
        "002072C6FE034A0E",
        "--manifest",
        northline_str,
        "--depth",
        "3",
    ]);
    assert_eq!(bad_depth.status.code(), Some(2));

    let bad_dir = run_trace_cli(&[
        "query",
        "trace",
        "002072C6FE034A0E",
        "--manifest",
        northline_str,
        "--direction",
        "sideways",
    ]);
    assert_eq!(bad_dir.status.code(), Some(2));

    let unknown_id = run_trace_cli(&[
        "query",
        "trace",
        "FFFFFFFFFFFFFFFF",
        "--manifest",
        northline_str,
    ]);
    assert_eq!(unknown_id.status.code(), Some(2));
}
