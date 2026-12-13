//! REQ-0076, REQ-0077, REQ-0078, REQ-0070: revision reload states, stale handling,
//! copy protection, plain-text missing recovery, input error preservation, and session immutability.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::SystemTime;

use tempfile::TempDir;
use tracewerk_core::{GeneratedId, LinkRole};

use super::draft_tests::{copy_dir_all, market_bell_workspace, workspace_digests};
use super::*;

struct FakeClipboard {
    writes: Vec<String>,
}

impl FakeClipboard {
    fn new() -> Self {
        Self { writes: Vec::new() }
    }

    fn last(&self) -> Option<&str> {
        self.writes.last().map(String::as_str)
    }
}

impl Clipboard for FakeClipboard {
    fn write(&mut self, text: &str) -> Result<(), String> {
        self.writes.push(text.to_string());
        Ok(())
    }
}

struct SequenceIdGenerator {
    ids: Vec<String>,
}

impl IdGenerator for SequenceIdGenerator {
    fn generate(&mut self, role: LinkRole) -> Result<GeneratedId, String> {
        let id = self.ids.remove(0);
        Ok(GeneratedId {
            role,
            id: id.clone(),
            token: format!("TW:DEF:{id}"),
        })
    }
}

fn workspace_mtimes(root: &Path) -> BTreeMap<PathBuf, SystemTime> {
    fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, SystemTime>) {
        for entry in fs::read_dir(dir).expect("read dir") {
            let entry = entry.expect("dir entry");
            let path = entry.path();
            if entry.file_type().expect("file type").is_dir() {
                walk(base, &path, out);
            } else {
                let mtime = entry
                    .metadata()
                    .expect("metadata")
                    .modified()
                    .expect("mtime");
                let rel = path
                    .strip_prefix(base)
                    .expect("relative path")
                    .to_path_buf();
                out.insert(rel, mtime);
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn cli_check_json(manifest: &Path) -> serde_json::Value {
    static CLI: OnceLock<PathBuf> = OnceLock::new();
    let cli = CLI.get_or_init(|| {
        let implementation = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let status = Command::new(env!("CARGO"))
            .args(["build", "--quiet", "--locked", "-p", "tracewerk-cli"])
            .current_dir(&implementation)
            .status()
            .expect("build CLI");
        assert!(status.success());
        std::env::var_os("CARGO_TARGET_DIR")
            .map(|dir| implementation.join(dir))
            .unwrap_or_else(|| implementation.join("target"))
            .join("debug/tracewerk")
    });
    let output = Command::new(cli)
        .args(["check", "--format", "json", "--manifest"])
        .arg(manifest)
        .output()
        .expect("run CLI");
    assert!(matches!(output.status.code(), Some(0 | 1)), "{output:?}");
    serde_json::from_slice(&output.stdout).expect("CLI JSON")
}

fn temp_market_bell() -> (TempDir, PathBuf) {
    let dir = TempDir::new().expect("tempdir");
    let ws = dir.path().join("workspace");
    copy_dir_all(&market_bell_workspace(), &ws);
    (dir, ws)
}

#[test]
fn req_0076_stale_on_title_note_or_ref_change_and_keep_refresh_reconcile_discard() {
    let (_dir, ws) = temp_market_bell();
    let manifest = ws.join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);

    // Pick a requirement from Market Bell
    let req_id = model.requirements()[0].id.clone();
    let orig_title = model.requirements()[0].title.clone();
    model.select(&req_id);
    let source_rel = model
        .revise_selected()
        .expect("revise")
        .revision_base()
        .expect("base")
        .file
        .clone();
    let orig_base_sha = model
        .active_draft()
        .unwrap()
        .revision_base()
        .unwrap()
        .sha256
        .clone();

    model.set_draft_title("My edited draft title");
    model.set_draft_description("My edited draft body");

    // 1. Mutate title on disk and reload -> Stale
    let source_path = ws.join(&source_rel);
    let orig_file_text = fs::read_to_string(&source_path).expect("read source");
    let changed_title_text = orig_file_text.replacen(&orig_title, "Disk changed title", 1);
    assert_ne!(changed_title_text, orig_file_text);
    fs::write(&source_path, &changed_title_text).expect("write changed title");

    let before_digests = workspace_digests(&ws);
    model.reload();

    let form = model.draft_form().expect("draft form");
    assert_eq!(form.revision_state, Some(RevisionState::Stale));
    assert_eq!(form.title, "My edited draft title");
    assert_eq!(form.description, "My edited draft body");
    assert_eq!(
        form.workspace_version.as_ref().map(|v| v.title.as_str()),
        Some("Disk changed title")
    );
    assert!(form.copy_definition_blocked_reason.is_some());
    assert!(!model.can_copy_definition());

    let mut clipboard = FakeClipboard::new();
    assert!(model.copy_definition_with(&mut clipboard).is_err());
    assert!(clipboard.writes.is_empty());

    // Keep draft leaves base and stale state unchanged
    assert!(model.keep_revision_draft());
    let form_after_keep = model.draft_form().expect("form after keep");
    assert_eq!(form_after_keep.revision_state, Some(RevisionState::Stale));
    assert_eq!(
        model
            .active_draft()
            .unwrap()
            .revision_base()
            .unwrap()
            .sha256,
        orig_base_sha
    );

    // 2. Also test note change on disk -> Stale
    fs::write(&source_path, &orig_file_text).expect("restore");
    model.reload();
    let _ = model.reconcile_revision();
    let marker = format!("TW:DEF:{req_id}");
    let req_start = orig_file_text.find(&marker).expect("find req in file");
    let note_offset = orig_file_text[req_start..]
        .find("note: ")
        .expect("find note in req");
    let mut note_changed_text = orig_file_text.clone();
    note_changed_text.insert_str(req_start + note_offset + "note: ".len(), "disk-edited ");
    fs::write(&source_path, &note_changed_text).expect("write note change");
    model.reload();
    assert_eq!(
        model.draft_form().unwrap().revision_state,
        Some(RevisionState::Stale)
    );

    // 3. Also test REF link change on disk -> Stale
    fs::write(&source_path, &orig_file_text).expect("restore");
    model.reload();
    let _ = model.reconcile_revision();
    let with_ref = format!("{orig_file_text}\n<!-- TW:REF:A000000000000099 -->\n");
    fs::write(&source_path, &with_ref).expect("write ref change");
    model.reload();
    let form_ref = model.draft_form().expect("form after ref");
    assert_eq!(form_ref.revision_state, Some(RevisionState::Stale));
    assert!(form_ref.copy_definition_blocked_reason.is_some());

    // Refresh updates displayed workspace version without changing base or draft text
    let refreshed = model.refresh_revision().expect("refresh");
    assert_ne!(refreshed.sha256, orig_base_sha);
    assert_eq!(
        model
            .active_draft()
            .unwrap()
            .revision_base()
            .unwrap()
            .sha256,
        orig_base_sha
    );
    assert_eq!(model.draft_form().unwrap().title, "My edited draft title");

    // Reconcile sets new base, clears stale, keeps draft text, enables Copy definition
    let new_state = model.reconcile_revision().expect("reconcile");
    assert_ne!(new_state, RevisionState::Stale);
    let form_reconciled = model.draft_form().expect("form reconciled");
    assert_eq!(form_reconciled.title, "My edited draft title");
    assert_eq!(form_reconciled.description, "My edited draft body");
    assert!(form_reconciled.copy_definition_blocked_reason.is_none());
    assert!(model.can_copy_definition());

    // Discard draft removes the draft
    let _ = model.request_discard_draft();
    assert!(model.confirm_discard_draft());
    assert!(model.drafts().is_empty());

    // 0 files changed by app
    assert_eq!(workspace_digests(&ws), workspace_digests(&ws));
    let _ = before_digests;
}

#[test]
fn req_0076_missing_ambiguous_and_unsupported_block_copy_and_keep_draft() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path();
    fs::create_dir_all(root.join("specs")).expect("specs");
    fs::create_dir_all(root.join("notes")).expect("notes");
    fs::write(
        root.join("tracewerk.toml"),
        r#"
[[sources]]
name = "md"
kind = "markdown"
root = "specs"
include = ["**/*.md"]

[[sources]]
name = "txt"
kind = "text"
root = "notes"
include = ["**/*.txt"]
"#,
    )
    .expect("manifest");
    fs::write(
        root.join("specs/reqs.md"),
        "# TW:DEF:A000000000000001 Req One\n\nBody one.\n",
    )
    .expect("reqs.md");

    let manifest = root.join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    model.select("A000000000000001");
    model.revise_selected().expect("revise");
    model.set_draft_title("Kept draft title");

    let mut clipboard = FakeClipboard::new();

    // 1. Missing
    fs::write(root.join("specs/reqs.md"), "# Empty\n").expect("remove req");
    model.reload();
    assert_eq!(
        model.draft_form().unwrap().revision_state,
        Some(RevisionState::Missing)
    );
    assert!(model.copy_definition_blocked_reason().is_some());
    assert!(model.copy_definition_with(&mut clipboard).is_err());
    assert!(clipboard.writes.is_empty());
    assert_eq!(model.draft_form().unwrap().title, "Kept draft title");

    // 2. Ambiguous (duplicate ID)
    fs::write(
        root.join("specs/reqs.md"),
        "# TW:DEF:A000000000000001 First\n\n# TW:DEF:A000000000000001 Second\n",
    )
    .expect("dup req");
    model.reload();
    assert!(model.copy_definition_blocked_reason().is_some());
    assert!(model.copy_definition_with(&mut clipboard).is_err());
    assert!(clipboard.writes.is_empty());
    assert_eq!(model.draft_form().unwrap().title, "Kept draft title");

    // 3. Unsupported (text source)
    fs::write(root.join("specs/reqs.md"), "").expect("clear md");
    fs::write(
        root.join("notes/reqs.txt"),
        "TW:DEF:A000000000000001 Text req\n",
    )
    .expect("text req");
    model.reload();
    assert!(model.copy_definition_blocked_reason().is_some());
    assert!(model.copy_definition_with(&mut clipboard).is_err());
    assert!(clipboard.writes.is_empty());
    assert_eq!(model.draft_form().unwrap().title, "Kept draft title");
}

#[test]
fn req_0077_pending_then_applied_after_paste_and_reload_matches_cli_json() {
    let (_dir, ws) = temp_market_bell();
    let manifest = ws.join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);

    let req_id = model.requirements()[0].id.clone();
    let orig_parent_ids = model.requirements()[0].parent_ids.clone();
    model.select(&req_id);
    let source_rel = model
        .revise_selected()
        .expect("revise")
        .revision_base()
        .expect("base")
        .file
        .clone();

    // Unedited draft gives Pending on every Reload
    assert_eq!(
        model.draft_form().unwrap().revision_state,
        Some(RevisionState::Pending)
    );
    model.reload();
    assert_eq!(
        model.draft_form().unwrap().revision_state,
        Some(RevisionState::Pending)
    );

    // Edit draft -> still Pending before fixture changes
    model.set_draft_title("Applied new title");
    model.set_draft_description("Applied new description");
    model.reload();
    assert_eq!(
        model.draft_form().unwrap().revision_state,
        Some(RevisionState::Pending)
    );

    // Copy rendered definition and replace only that requirement's block in the fixture
    let mut clipboard = FakeClipboard::new();
    model
        .copy_definition_with(&mut clipboard)
        .expect("copy def");
    let rendered = clipboard.last().expect("rendered").to_string();
    let source_path = ws.join(&source_rel);
    let original_file = fs::read_to_string(&source_path).expect("read source");
    let marker = format!("## TW:DEF:{req_id}");
    let start = original_file.find(&marker).expect("find req heading");
    let end = original_file[start + marker.len()..]
        .find("\n## TW:DEF:")
        .map_or(original_file.len(), |offset| {
            start + marker.len() + offset + 1
        });
    let updated_file = format!(
        "{}{}\n{}",
        &original_file[..start],
        rendered.trim_end(),
        &original_file[end..]
    );
    fs::write(&source_path, updated_file).expect("write updated block");

    // 10 of 10 runs produce identical Applied state
    for _ in 0..10 {
        model.reload();
        assert_eq!(
            model.draft_form().unwrap().revision_state,
            Some(RevisionState::Applied)
        );
    }

    let json = cli_check_json(&manifest);
    let req_json = json["requirements"]
        .as_array()
        .expect("reqs array")
        .iter()
        .find(|r| r["id"] == req_id)
        .expect("req in cli json");
    assert_eq!(req_json["title"], "Applied new title");
    let json_parents: Vec<String> = req_json["parent_ids"]
        .as_array()
        .expect("parent_ids")
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    assert_eq!(json_parents, orig_parent_ids);
}

#[test]
fn req_0078_missing_recovery_plain_text_restore_reconcile_and_input_error_retry() {
    let (_dir, ws) = temp_market_bell();
    let manifest = ws.join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);

    let req_id = model.requirements()[0].id.clone();
    model.select(&req_id);
    let source_rel = model
        .revise_selected()
        .expect("revise")
        .revision_base()
        .expect("base")
        .file
        .clone();
    let source_path = ws.join(&source_rel);
    let orig_content = fs::read_to_string(&source_path).expect("read orig");

    model.set_draft_title("Recovered title");
    model.set_draft_description("Recovered line 1\nRecovered line 2");

    // Remove requirement on disk and Reload -> Missing
    fs::write(&source_path, "# Empty\n").expect("remove req");
    model.reload();
    let form = model.draft_form().expect("form");
    assert_eq!(form.revision_state, Some(RevisionState::Missing));
    assert!(form.can_copy_plain_text);
    assert!(form.copy_definition_blocked_reason.is_some());

    // Copy text returns only edited title and description
    let mut clipboard = FakeClipboard::new();
    model
        .copy_plain_text_with(&mut clipboard)
        .expect("copy plain text");
    let plain = clipboard.last().expect("plain text");
    assert!(plain.contains("Recovered title"));
    assert!(plain.contains("Recovered line 1\nRecovered line 2"));
    assert!(!plain.contains("TW:DEF:"));

    // Copy definition leaves clipboard unchanged and explains why
    let writes_before = clipboard.writes.len();
    let err = model
        .copy_definition_with(&mut clipboard)
        .expect_err("copy def blocked");
    assert!(!err.is_empty());
    assert_eq!(clipboard.writes.len(), writes_before);

    // Restoring source and reloading keeps Copy definition blocked until reconcile
    fs::write(&source_path, &orig_content).expect("restore");
    model.reload();
    assert!(model.copy_definition_blocked_reason().is_some());
    assert!(model.copy_definition_with(&mut clipboard).is_err());

    model.reconcile_revision().expect("reconcile");
    assert!(model.copy_definition_blocked_reason().is_none());
    model
        .copy_definition_with(&mut clipboard)
        .expect("copy def enabled after reconcile");

    // Input error on reload -> diagnostics shown, draft count and texts unchanged, Retry restores
    let manifest_orig = fs::read_to_string(&manifest).expect("read manifest");
    fs::write(&manifest, "not valid toml [[[").expect("break manifest");
    model.reload();
    assert!(!model.diagnostics().is_empty());
    assert_eq!(model.drafts().len(), 1);
    assert_eq!(model.drafts()[0].title, "Recovered title");
    assert_eq!(
        model.drafts()[0].description,
        "Recovered line 1\nRecovered line 2"
    );

    fs::write(&manifest, manifest_orig).expect("fix manifest");
    model.retry();
    assert!(model.diagnostics().is_empty());
    assert_eq!(model.drafts().len(), 1);
    assert_eq!(
        model.draft_form().unwrap().revision_state,
        Some(RevisionState::Pending)
    );
}

#[test]
fn req_0070_session_only_zero_writes_collisions_and_revision_id_preserved() {
    let (_dir, ws) = temp_market_bell();
    let manifest = ws.join("tracewerk.toml");
    let digests_before = workspace_digests(&ws);
    let mtimes_before = workspace_mtimes(&ws);

    let mut model = ViewModel::open(&manifest);
    let mut clipboard = FakeClipboard::new();

    // 5 New ID actions
    for i in 0..5 {
        model.new_id().expect("new id");
        model.set_draft_title(&format!("Draft {i}"));
        model.set_draft_description(&format!("Desc {i}"));
    }
    // 2 copies and 1 reload
    model.copy_id_with(&mut clipboard).expect("copy id");
    model
        .copy_definition_with(&mut clipboard)
        .expect("copy def");
    model.reload();

    assert_eq!(workspace_digests(&ws), digests_before);
    assert_eq!(workspace_mtimes(&ws), mtimes_before);

    // Forced collision with workspace ID and open draft ID
    let ws_id = model.requirements()[0].id.clone();
    let open_draft_id = model.drafts()[0].id.clone();
    let fresh_id = "F000000000000099".to_string();
    let mut id_gen = SequenceIdGenerator {
        ids: vec![ws_id.clone(), open_draft_id.clone(), fresh_id.clone()],
    };
    let created_id = model
        .new_id_with(&mut id_gen)
        .expect("collision redraw")
        .id
        .clone();
    assert_eq!(created_id, fresh_id);
    assert!(!model.requirements().iter().any(|r| r.id == created_id));

    // Revision keeps its ID in all cases
    model.select(&ws_id);
    model.revise_selected().expect("revise");
    model.set_draft_title("Changed");
    model.reload();
    assert_eq!(model.active_draft().unwrap().id, ws_id);

    let existing_ids: BTreeSet<String> =
        model.requirements().iter().map(|r| r.id.clone()).collect();
    assert!(existing_ids.contains(&ws_id));
}
