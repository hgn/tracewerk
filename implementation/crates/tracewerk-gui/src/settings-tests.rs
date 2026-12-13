//! REQ-0114: headless session-only Settings model tests.

use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::*;
use crate::tokens::Theme;

fn market_bell_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace")
}

fn copy_dir_recursive(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).expect("create temp dir");
    for entry in fs::read_dir(src).expect("read src dir") {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            copy_dir_recursive(&path, &target);
        } else {
            fs::copy(&path, &target).expect("copy file");
        }
    }
}

fn snapshot_tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(dir).expect("read dir") {
            let entry = entry.expect("entry");
            let path = entry.path();
            if path.is_dir() {
                walk(base, &path, out);
            } else {
                let rel = path.strip_prefix(base).expect("strip prefix").to_path_buf();
                let bytes = fs::read(&path).expect("read file");
                let digest = Sha256::digest(&bytes).to_vec();
                out.insert(rel, digest);
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

#[test]
fn settings_open_close_and_esc_preserves_active_draft() {
    let mut model = ViewModel::open(&market_bell_dir().join("tracewerk.toml"));
    model.set_draft_state(true, true, true, false);
    assert!(!model.settings_open());

    model.open_settings();
    assert!(model.settings_open());
    assert!(model.settings().open);

    // Esc closes Settings without discarding the active/dirty draft.
    model.handle_escape();
    assert!(!model.settings_open());
    assert!(model.has_active_draft());
    assert!(model.has_dirty_draft());
    assert_eq!(model.workspace_state(), WorkspaceState::Ready);
}

#[test]
fn settings_theme_switch_and_reduced_motion_os_floor() {
    let mut model = ViewModel::empty();
    assert_eq!(model.theme(), Theme::Light);

    model.open_settings();
    model.set_theme(Theme::Dark);
    assert_eq!(model.theme(), Theme::Dark);
    assert_eq!(model.settings().theme, Theme::Dark);

    model.set_theme(Theme::Light);
    assert_eq!(model.theme(), Theme::Light);

    // All 4 (os_reduced_motion, session_reduced_motion) combinations: OS acts as floor.
    let cases = [
        (false, false, false),
        (false, true, true),
        (true, false, true),
        (true, true, true),
    ];
    for (os_rm, session_rm, expected_effective) in cases {
        model.set_os_reduced_motion(os_rm);
        model.set_session_reduced_motion(session_rm);
        assert_eq!(
            model.effective_reduced_motion(),
            expected_effective,
            "os={os_rm}, session={session_rm}"
        );
        assert_eq!(
            model.settings().effective_reduced_motion,
            expected_effective
        );
    }
}

#[test]
fn settings_modifies_zero_workspace_bytes() {
    let temp = tempfile::tempdir().expect("tempdir");
    copy_dir_recursive(&market_bell_dir(), temp.path());
    let before = snapshot_tree(temp.path());

    let mut model = ViewModel::open(&temp.path().join("tracewerk.toml"));
    model.open_settings();
    model.set_theme(Theme::Dark);
    model.set_session_reduced_motion(true);
    model.set_os_reduced_motion(true);
    model.handle_escape();
    model.close_settings();

    let after = snapshot_tree(temp.path());
    assert_eq!(
        before, after,
        "Settings must write 0 bytes to the workspace"
    );
}
