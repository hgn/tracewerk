//! REQ-0064 & REQ-0098: headless offline ID generation and failure/retry tests.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};
use tempfile::TempDir;
use tracewerk_core::GeneratedId;
use tracewerk_core::LinkRole;

use super::*;

fn market_bell_workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace")
}

fn copy_dir_all(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).expect("create temp workspace dir");
    for entry in fs::read_dir(src).expect("read src dir") {
        let entry = entry.expect("dir entry");
        let target = dst.join(entry.file_name());
        if entry.file_type().expect("file type").is_dir() {
            copy_dir_all(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).expect("copy file");
        }
    }
}

fn workspace_digests(root: &Path) -> BTreeMap<PathBuf, [u8; 32]> {
    fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, [u8; 32]>) {
        for entry in fs::read_dir(dir).expect("read dir") {
            let entry = entry.expect("dir entry");
            let path = entry.path();
            if entry.file_type().expect("file type").is_dir() {
                walk(base, &path, out);
            } else {
                let bytes = fs::read(&path).expect("read file for digest");
                let digest: [u8; 32] = Sha256::digest(&bytes).into();
                let rel = path
                    .strip_prefix(base)
                    .expect("relative path")
                    .to_path_buf();
                out.insert(rel, digest);
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn assert_valid_adr_0002_id(id: &str) {
    assert_eq!(id.len(), 16, "ID must be 16 chars, got {id}");
    assert!(
        id.bytes()
            .all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b)),
        "ID must match ^[0-9A-F]{{16}}$, got {id}"
    );
    let hour = u64::from_str_radix(&id[..5], 16).expect("5-hex UTC hour prefix");
    assert!(hour <= 0xF_FFFF, "hour {hour} exceeds 20-bit limit");
    let current = (SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock after Unix epoch")
        .as_secs()
        - 1_577_836_800)
        / 3600;
    assert!(
        hour == current || hour == current + 1,
        "decoded hour {hour} should match current hour {current}"
    );
}

struct ScriptedIdGenerator {
    outcomes: std::collections::VecDeque<Result<GeneratedId, String>>,
}

impl ScriptedIdGenerator {
    fn new(outcomes: Vec<Result<GeneratedId, String>>) -> Self {
        Self {
            outcomes: outcomes.into(),
        }
    }
}

impl IdGenerator for ScriptedIdGenerator {
    fn generate(&mut self, role: LinkRole) -> Result<GeneratedId, String> {
        let outcome = self
            .outcomes
            .pop_front()
            .expect("scripted generator has remaining outcome")?;
        assert_eq!(outcome.role, role);
        Ok(outcome)
    }
}

fn fake_id(hex: &str) -> GeneratedId {
    GeneratedId {
        id: hex.to_string(),
        role: LinkRole::Def,
        token: format!("TW:DEF:{hex}"),
    }
}

#[test]
fn req_0064_new_id_generates_valid_distinct_ids_without_workspace_writes() {
    let temp = TempDir::new().expect("temp dir");
    copy_dir_all(&market_bell_workspace(), temp.path());
    let before = workspace_digests(temp.path());

    let mut model = ViewModel::open(&temp.path().join("tracewerk.toml"));
    assert_eq!(model.workspace_state(), WorkspaceState::Ready);

    model.new_id().expect("first New ID succeeds");
    let first = model
        .active_draft()
        .expect("active draft exists")
        .id
        .clone();
    assert_valid_adr_0002_id(&first);

    let mut ids = BTreeSet::new();
    ids.insert(first);
    for _ in 0..19 {
        model.new_id().expect("subsequent New ID succeeds");
        let id = model.active_draft().expect("active draft").id.clone();
        assert_valid_adr_0002_id(&id);
        ids.insert(id);
    }
    assert_eq!(ids.len(), 20);
    assert_eq!(model.drafts().len(), 20);

    let after = workspace_digests(temp.path());
    assert_eq!(before, after, "workspace file digests must stay identical");
}

#[test]
fn req_0064_new_id_regenerates_on_workspace_and_open_draft_collision() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);

    // Seed one open draft first.
    let mut seed_gen = ScriptedIdGenerator::new(vec![Ok(fake_id("00000000000000AA"))]);
    model.new_id_with(&mut seed_gen).expect("seed open draft");

    // Next New ID collides with Market Bell workspace ID 0EDC04B9D2F718AC,
    // then collides with open draft ID 00000000000000AA, then succeeds with a fresh ID.
    let mut collision_gen = ScriptedIdGenerator::new(vec![
        Ok(fake_id("0EDC04B9D2F718AC")),
        Ok(fake_id("00000000000000AA")),
        Ok(fake_id("00000000000000BB")),
    ]);
    model
        .new_id_with(&mut collision_gen)
        .expect("collision redraws to fresh ID");

    assert_eq!(model.drafts().len(), 2);
    assert_eq!(
        model.active_draft().expect("active draft").id,
        "00000000000000BB"
    );
}

#[test]
fn req_0098_failed_generation_shows_error_and_retry_without_altering_drafts() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);

    // Create one existing draft first.
    let mut seed_gen = ScriptedIdGenerator::new(vec![Ok(fake_id("00000000000000CC"))]);
    model.new_id_with(&mut seed_gen).expect("initial draft");
    let existing_before = model.drafts().to_vec();

    let mut failing_then_ok = ScriptedIdGenerator::new(vec![
        Err("OS entropy unavailable".to_string()),
        Ok(fake_id("00000000000000DD")),
    ]);

    // 1 New ID fails: error and Retry shown, draft count unchanged, no new/placeholder ID.
    assert!(model.new_id_with(&mut failing_then_ok).is_err());
    assert_eq!(model.id_generation_error(), Some("OS entropy unavailable"));
    assert!(model.can_retry_new_id());
    assert_eq!(model.drafts(), existing_before.as_slice());
    assert_eq!(
        model.active_draft().expect("existing active draft").id,
        "00000000000000CC"
    );

    // 1 Retry succeeds: error cleared, 1 new draft added, existing drafts equal.
    model
        .retry_new_id_with(&mut failing_then_ok)
        .expect("retry succeeds");
    assert_eq!(model.id_generation_error(), None);
    assert!(!model.can_retry_new_id());
    assert_eq!(model.drafts().len(), 2);
    assert_eq!(model.drafts()[0], existing_before[0]);
    assert_eq!(
        model.active_draft().expect("retried draft").id,
        "00000000000000DD"
    );
}

#[test]
fn req_0064_dispatch_new_id_opens_draft_only_when_workspace_ready() {
    let mut empty = ViewModel::empty();
    assert!(!empty.dispatch(AppCommand::NewId));
    assert!(empty.drafts().is_empty());
    assert!(empty.active_draft().is_none());

    let mut ready = ViewModel::open(&market_bell_workspace().join("tracewerk.toml"));
    assert!(ready.dispatch(AppCommand::NewId));
    assert_eq!(ready.drafts().len(), 1);
    let id = &ready.active_draft().expect("active draft").id;
    assert_valid_adr_0002_id(id);
}
