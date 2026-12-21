use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use tracewerk_core::{NewIdFormat, NewIdMode, NewIdRequest, NewIdResult, prepare_new_id_workspace};

static NEXT_TEMP_ID: AtomicUsize = AtomicUsize::new(0);
const PARENT_ID: &str = "A000000000000001";

fn temp_dir() -> PathBuf {
    let n = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "tracewerk-new-id-cli-test-{}-{n}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn write_file(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent dirs");
    }
    fs::write(path, content).expect("write test file");
}

fn run_cli(args: &[&str], stdin_body: &str) -> std::process::Output {
    let bin = env!("CARGO_BIN_EXE_tracewerk");
    let mut child = Command::new(bin)
        .args(args)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn tracewerk");
    child
        .stdin
        .as_mut()
        .expect("stdin")
        .write_all(stdin_body.as_bytes())
        .expect("write stdin");
    child.wait_with_output().expect("wait tracewerk")
}

#[test]
fn req_0154_cli_new_id_headless_json_matches_core_and_gui_and_rejects_invalid() {
    let root = temp_dir();
    let manifest = root.join("tracewerk.toml");
    write_file(
        &manifest,
        r#"
coverage_threshold = 0.0
gate_mode = "advisory"

[[sources]]
name = "reqs"
kind = "markdown"
root = "docs"
include = ["*.md"]
"#,
    );
    write_file(
        &root.join("docs/reqs.md"),
        &format!("# TW:DEF:{PARENT_ID} Print a pickup label\n\nBody text.\n"),
    );

    let draft_id = "B000000000000009".to_string();
    let request = NewIdRequest {
        mode: NewIdMode::Requirement,
        format: NewIdFormat::Markdown,
        title: "Print a pickup label".to_string(),
        description: "Child description.".to_string(),
        category: Some("fulfillment".to_string()),
        parent_id: Some(PARENT_ID.to_string()),
        draft_ids: vec![draft_id.clone()],
        ..Default::default()
    };

    let core_result = prepare_new_id_workspace(Some(&manifest), &request).expect("core prepare");
    let stdin_json = serde_json::to_string(&request).expect("serialize request");
    let output = run_cli(
        &[
            "new-id",
            "--manifest",
            manifest.to_str().expect("utf8 path"),
            "--format",
            "json",
        ],
        &stdin_json,
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let cli_result: NewIdResult = serde_json::from_slice(&output.stdout).expect("parse cli json");
    assert_eq!(cli_result, core_result);

    // Standalone without --manifest works without a display.
    let standalone_req = NewIdRequest {
        mode: NewIdMode::Batch,
        format: NewIdFormat::Id,
        batch_count: Some(2),
        ..Default::default()
    };
    let standalone_out = run_cli(
        &["new-id", "--format", "json"],
        &serde_json::to_string(&standalone_req).expect("serialize standalone"),
    );
    assert_eq!(standalone_out.status.code(), Some(0));
    let standalone_res: NewIdResult =
        serde_json::from_slice(&standalone_out.stdout).expect("parse standalone");
    assert_eq!(standalone_res.ids.len(), 2);
    assert!(standalone_res.paste_target.is_none());

    // Malformed JSON and invalid request exit 2 with stderr diagnostic.
    let bad_json = run_cli(&["new-id", "--format", "json"], "{not-json");
    assert_eq!(bad_json.status.code(), Some(2));
    assert!(!bad_json.stderr.is_empty());

    let bad_batch = run_cli(
        &["new-id", "--format", "json"],
        r#"{"mode":"batch","format":"id","batch_count":1}"#,
    );
    assert_eq!(bad_batch.status.code(), Some(2));
    assert!(!bad_batch.stderr.is_empty());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn req_0154_cli_new_id_rejects_unknown_json_keys_and_documents_them_in_help() {
    let unknown = run_cli(&["new-id", "--format", "json"], r#"{"count": 3}"#);
    assert_eq!(
        unknown.status.code(),
        Some(2),
        "expected exit 2 for unknown key, got {:?}; stdout: {}; stderr: {}",
        unknown.status.code(),
        String::from_utf8_lossy(&unknown.stdout),
        String::from_utf8_lossy(&unknown.stderr),
    );
    let stderr = String::from_utf8_lossy(&unknown.stderr);
    assert!(
        stderr.contains("unknown field") && stderr.contains("count"),
        "expected unknown field diagnostic mentioning `count`, got: {stderr}"
    );

    let help = run_cli(&["new-id", "--help"], "");
    assert_eq!(
        help.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&help.stderr)
    );
    let stdout = String::from_utf8_lossy(&help.stdout);
    for key in [
        "mode",
        "format",
        "title",
        "description",
        "category",
        "parent_id",
        "evidence_target_id",
        "evidence_role",
        "batch_count",
        "draft_ids",
        "excluded_ids",
    ] {
        assert!(
            stdout.contains(key),
            "expected --help to document stdin JSON key `{key}`, got:\n{stdout}"
        );
    }
}
