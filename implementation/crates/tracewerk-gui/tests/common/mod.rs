#![allow(dead_code)]
use std::fs;
use std::path::{Path, PathBuf};

pub fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

pub fn repo_root() -> PathBuf {
    crate_dir()
        .join("../../..")
        .canonicalize()
        .expect("repo root")
}

pub fn market_bell_manifest() -> PathBuf {
    repo_root().join("tests/scenarios/small-startup-minimal/workspace/tracewerk.toml")
}

/// Every fixture manifest: `tests/scenarios/<name>/workspace/tracewerk.toml`.
pub fn fixture_manifests() -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(repo_root().join("tests/scenarios"))
        .expect("scenarios dir")
        .filter_map(|e| e.ok())
        .map(|e| e.path().join("workspace/tracewerk.toml"))
        .filter(|p| p.is_file())
        .collect();
    found.sort();
    assert!(!found.is_empty(), "no fixture workspaces found");
    found
}

pub fn copy_dir(from: &Path, to: &Path) {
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
