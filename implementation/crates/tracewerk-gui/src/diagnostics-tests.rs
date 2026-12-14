use super::*;

use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::SystemTime;

const LABELS: [&str; 8] = [
    "deprecated",
    "failed",
    "waived",
    "transitive",
    "verified",
    "skipped",
    "static_only",
    "unverified",
];

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// A private copy of the sample workspace. Returns the folder and the manifest path.
fn fixture() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace");
    copy_dir(&source, dir.path());
    let manifest = dir.path().join("tracewerk.toml");
    (dir, manifest)
}

const BROKEN: &str = "requirements: [unclosed\n  - : :\n";

#[test]
fn broken_input_lists_every_error_line_in_cli_order() {
    let (dir, manifest) = fixture();
    fs::write(dir.path().join("requirements/pickup.yaml"), BROKEN).unwrap();
    fs::write(dir.path().join("reports/junit.xml"), "<testsuite><oops>").unwrap();
    let model = ViewModel::open(&manifest);
    // The real command line tool, run as a process: exit code 2 and its stderr lines.
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = std::process::Command::new(env!("CARGO"))
        .current_dir(workspace)
        .args([
            "run",
            "-q",
            "-p",
            "tracewerk-cli",
            "--",
            "check",
            "--manifest",
        ])
        .arg(&manifest)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let expected: Vec<String> = String::from_utf8(output.stderr)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect();
    assert!(expected.len() >= 2, "{expected:?}");
    assert_eq!(model.diagnostics(), expected.as_slice());
    assert!(model.requirements().is_empty());
    assert!(model.tree_rows().is_empty());
}

#[test]
fn retry_after_fix_replaces_errors_with_tree() {
    let (dir, manifest) = fixture();
    let good = fs::read_to_string(dir.path().join("requirements/pickup.yaml")).unwrap();
    fs::write(dir.path().join("requirements/pickup.yaml"), BROKEN).unwrap();
    let mut model = ViewModel::open(&manifest);
    assert!(!model.diagnostics().is_empty());
    fs::write(dir.path().join("requirements/pickup.yaml"), good).unwrap();
    model.retry();
    assert!(model.diagnostics().is_empty());
    assert_eq!(model.error(), None);
    assert!(!model.tree_rows().is_empty());
}

#[test]
fn violations_keep_tree_and_every_requirement_selectable() {
    let (dir, manifest) = fixture();
    // A link to an unknown requirement is a violation, not an input error.
    let source = dir.path().join("src/pickup.py");
    let mut text = fs::read_to_string(&source).unwrap();
    text.push_str("\n# TW:IMPL:0EDC0E932C45A199\n");
    fs::write(&source, text).unwrap();
    let mut model = ViewModel::open(&manifest);
    assert!(model.diagnostics().is_empty());
    assert!(!model.violations().is_empty());
    let ids: Vec<String> = model.requirements().iter().map(|r| r.id.clone()).collect();
    assert!(!ids.is_empty());
    for id in &ids {
        model.select(id);
        assert_eq!(model.selected_id(), Some(id.as_str()));
        assert!(model.inspector().is_some());
    }
    drop(dir);
}

#[test]
fn ui_text_has_no_placeholder_ids_or_foreign_state_labels() {
    let (_dir, manifest) = fixture();
    let model = ViewModel::open(&manifest);
    assert!(!model.tree_rows().is_empty());
    for row in model.tree_rows() {
        assert!(LABELS.contains(&row.verification_state.as_str()), "{row:?}");
        assert!(
            row.id.len() == 16 && row.id.chars().all(|c| c.is_ascii_hexdigit()),
            "{}",
            row.id
        );
    }
    for (label, _) in model.overview().unwrap().states {
        assert!(LABELS.contains(&label), "{label}");
    }
    for source in [
        include_str!("window.rs"),
        include_str!("diagnostics.rs"),
        include_str!("overview.rs"),
        include_str!("toolbar.rs"),
        include_str!("explorer.rs"),
        include_str!("inspector.rs"),
    ] {
        for word in ["TBD", "XXXX", "lorem", "REQ-0"] {
            assert!(!source.contains(word), "placeholder {word}");
        }
    }
}

fn snapshot(dir: &Path) -> BTreeMap<PathBuf, (Vec<u8>, SystemTime)> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(folder) = stack.pop() {
        for entry in fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let digest = Sha256::digest(fs::read(&path).unwrap()).to_vec();
                let mtime = fs::metadata(&path).unwrap().modified().unwrap();
                out.insert(path, (digest, mtime));
            }
        }
    }
    out
}

#[test]
fn workspace_files_unchanged_by_open_reload_and_selection() {
    let (dir, manifest) = fixture();
    let before = snapshot(dir.path());
    let mut model = ViewModel::open(&manifest);
    let opened = snapshot(dir.path());
    model.reload();
    let reloaded = snapshot(dir.path());
    let ids: Vec<String> = model.requirements().iter().map(|r| r.id.clone()).collect();
    for i in 0..10 {
        model.select(&ids[i % ids.len()]);
    }
    let selected = snapshot(dir.path());
    assert_eq!(before, opened);
    assert_eq!(before, reloaded);
    assert_eq!(before, selected);
}

#[test]
fn window_type_is_tracewerk_window() {
    for source in [
        include_str!("window.rs"),
        include_str!("diagnostics.rs"),
        include_str!("overview.rs"),
        include_str!("toolbar.rs"),
        include_str!("explorer.rs"),
        include_str!("inspector.rs"),
        include_str!("graph.rs"),
        include_str!("widgets.rs"),
    ] {
        assert!(!source.contains(&["Market", "Bell"].concat()));
        assert!(!source.contains("Market Bell"));
    }
}
