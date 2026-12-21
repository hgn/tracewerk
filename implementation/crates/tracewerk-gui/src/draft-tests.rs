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

pub(super) fn market_bell_workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace")
}

pub(super) fn copy_dir_all(src: &Path, dst: &Path) {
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

pub(super) fn workspace_digests(root: &Path) -> BTreeMap<PathBuf, [u8; 32]> {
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
fn req_0064_dispatch_new_id_opens_draft_even_without_workspace() {
    let mut empty = ViewModel::empty();
    assert!(empty.dispatch(AppCommand::NewId));
    assert_eq!(empty.drafts().len(), 1);
    assert!(empty.active_draft().is_some());
    assert!(empty.is_new_id_modal_open());

    let mut ready = ViewModel::open(&market_bell_workspace().join("tracewerk.toml"));
    assert!(ready.dispatch(AppCommand::NewId));
    assert_eq!(ready.drafts().len(), 1);
    let id = &ready.active_draft().expect("active draft").id;
    assert_valid_adr_0002_id(id);
}

#[test]
fn req_0065_edit_draft_title_and_multiline_description_session_only() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    let id = model.new_id().expect("New ID succeeds").id.clone();

    model.set_draft_title("Print a pickup label");
    model.set_draft_description("Line 1: carrier label\nLine 2: barcode\nLine 3: pickup bay");

    let draft = model.active_draft().expect("active draft");
    assert_eq!(draft.id, id);
    assert_eq!(draft.title, "Print a pickup label");
    assert_eq!(
        draft.description,
        "Line 1: carrier label\nLine 2: barcode\nLine 3: pickup bay"
    );

    let form = model.draft_form().expect("draft form");
    assert_eq!(form.id, id);
    assert_eq!(form.title, "Print a pickup label");
    assert_eq!(
        form.description,
        "Line 1: carrier label\nLine 2: barcode\nLine 3: pickup bay"
    );

    // Restarting the app starts a fresh session with 0 drafts.
    let restarted = ViewModel::open(&manifest);
    assert_eq!(restarted.drafts().len(), 0);
    assert!(restarted.active_draft().is_none());
}

#[test]
fn req_0071_draft_marked_in_tree_inspector_and_form_with_grayscale_label() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    assert_eq!(model.requirements().len(), 5);

    let draft_id = model.new_id().expect("New ID").id.clone();
    model.set_draft_title("Draft requirement");

    let rows = model.tree_rows();
    let draft_rows: Vec<&TreeRow> = rows.iter().filter(|r| r.is_draft).collect();
    let workspace_rows: Vec<&TreeRow> = rows.iter().filter(|r| !r.is_draft).collect();
    assert_eq!(draft_rows.len(), 1);
    assert_eq!(draft_rows[0].id, draft_id);
    assert_eq!(draft_rows[0].draft_label, Some("Draft"));
    assert_eq!(workspace_rows.len(), 5);
    assert!(workspace_rows.iter().all(|r| r.draft_label.is_none()));

    let draft_inspector = model.inspector().expect("draft inspector");
    assert!(draft_inspector.is_draft);
    assert_eq!(draft_inspector.draft_label, Some("Draft"));

    let form = model.draft_form().expect("draft form");
    assert_eq!(form.draft_label, "Draft");

    // Workspace requirements never show Draft mark or label in inspector.
    let ws_ids: Vec<String> = model.requirements().iter().map(|r| r.id.clone()).collect();
    for id in ws_ids {
        model.select(&id);
        let insp = model.inspector().expect("workspace inspector");
        assert!(!insp.is_draft);
        assert_eq!(insp.draft_label, None);
    }

    // Non-color distinction: "Draft" text is present regardless of theme.
    model.set_theme(crate::tokens::Theme::Dark);
    model.select_draft(&draft_id);
    assert_eq!(
        model.inspector().expect("inspector").draft_label,
        Some("Draft")
    );
    assert_eq!(model.draft_form().expect("form").draft_label, "Draft");
}

#[test]
fn req_0072_undo_redo_three_edits_branch_clear_capacity_and_unfocused_noop() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    model.new_id().expect("New ID");
    assert_eq!(model.focus(), FocusTarget::DraftTitle);

    model.set_draft_title("Edit 1");
    model.set_draft_title("Edit 2");
    model.set_draft_title("Edit 3");
    assert_eq!(model.active_draft().expect("draft").title, "Edit 3");

    for _ in 0..3 {
        assert!(model.handle_shortcut(Shortcut::CtrlZ));
    }
    assert_eq!(model.active_draft().expect("draft").title, "");

    for _ in 0..3 {
        assert!(model.handle_shortcut(Shortcut::CtrlShiftZ));
    }
    assert_eq!(model.active_draft().expect("draft").title, "Edit 3");

    // New edit after undo clears redo steps.
    assert!(model.handle_shortcut(Shortcut::CtrlZ));
    assert_eq!(model.active_draft().expect("draft").title, "Edit 2");
    model.set_draft_title("Branched");
    assert!(!model.can_redo());
    assert!(!model.handle_shortcut(Shortcut::CtrlShiftZ));
    assert_eq!(model.active_draft().expect("draft").title, "Branched");

    // Unfocused draft: Ctrl+Z and Ctrl+Shift+Z change nothing.
    model.set_focus(FocusTarget::Tree);
    assert!(!model.handle_shortcut(Shortcut::CtrlZ));
    assert!(!model.handle_shortcut(Shortcut::CtrlShiftZ));
    assert_eq!(model.active_draft().expect("draft").title, "Branched");

    // Capacity >= 100 edits per draft.
    model.new_id().expect("second draft");
    for i in 1..=105 {
        model.set_draft_description(&format!("rev {i}"));
    }
    for _ in 0..100 {
        assert!(model.handle_shortcut(Shortcut::CtrlZ));
    }
    assert_eq!(model.active_draft().expect("draft").description, "rev 5");
}

#[test]
fn req_0099_cancel_discard_confirmation_preserves_draft_text_undo_and_focus() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    model.new_id().expect("New ID");

    model.set_draft_title("Alpha");
    model.set_draft_title("Beta");
    model.set_focus(FocusTarget::DraftDescription);

    assert_eq!(model.drafts().len(), 1);
    assert_eq!(
        model.request_discard_draft(),
        DiscardDraftOutcome::ConfirmationRequired
    );
    assert!(model.discard_confirmation_pending());

    model.cancel_discard_draft();
    assert!(!model.discard_confirmation_pending());
    assert_eq!(model.drafts().len(), 1);
    assert_eq!(model.active_draft().expect("draft").title, "Beta");
    assert_eq!(model.focus(), FocusTarget::DraftDescription);
    assert_eq!(model.draft_undo_len(), 2);

    // Verify 2 undo steps still work as before.
    assert!(model.handle_shortcut(Shortcut::CtrlZ));
    assert_eq!(model.active_draft().expect("draft").title, "Alpha");
    assert!(model.handle_shortcut(Shortcut::CtrlZ));
    assert_eq!(model.active_draft().expect("draft").title, "");
}

#[test]
fn req_0100_confirm_only_edited_discard_and_never_on_five_non_discard_actions() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);

    // Unedited draft discards immediately with 0 confirmations.
    model.new_id().expect("unedited draft");
    assert_eq!(
        model.request_discard_draft(),
        DiscardDraftOutcome::Discarded
    );
    assert!(!model.discard_confirmation_pending());
    assert_eq!(model.drafts().len(), 0);

    // Edited draft: 5 other actions never ask confirmation and never discard.
    model.new_id().expect("edited draft");
    model.set_draft_title("Keep me");

    // 1. Copy
    assert!(model.dispatch(AppCommand::CopyId));
    assert!(model.dispatch(AppCommand::CopyDefinition));
    assert!(!model.discard_confirmation_pending());
    assert_eq!(model.drafts().len(), 1);

    // 2. Reload
    assert!(model.dispatch(AppCommand::Reload));
    assert!(!model.discard_confirmation_pending());
    assert_eq!(model.drafts().len(), 1);

    // 3. Task change (switch selection / overview)
    let first_req_id = model.requirements()[0].id.clone();
    model.select(&first_req_id);
    model.show_overview();
    assert!(!model.discard_confirmation_pending());
    assert_eq!(model.drafts().len(), 1);

    // 4. Close of a view (settings/help)
    model.open_settings();
    model.close_settings();
    model.open_about_dialog();
    model.close_help_dialogs();
    assert!(!model.discard_confirmation_pending());
    assert_eq!(model.drafts().len(), 1);

    // 5. Esc
    model.handle_escape();
    assert!(!model.discard_confirmation_pending());
    assert_eq!(model.drafts().len(), 1);

    // Discard on edited draft asks 1 confirmation and removes only after Confirm.
    let draft_id = model.drafts()[0].id.clone();
    model.select_draft(&draft_id);
    assert_eq!(
        model.request_discard_draft(),
        DiscardDraftOutcome::ConfirmationRequired
    );
    assert!(model.discard_confirmation_pending());
    assert_eq!(model.drafts().len(), 1);

    model.confirm_discard_draft();
    assert!(!model.discard_confirmation_pending());
    assert_eq!(model.drafts().len(), 0);
}

#[test]
fn req_0085_global_shortcuts_match_buttons_and_work_from_draft_focus() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut btn_model = ViewModel::open(&manifest);
    let mut key_model = ViewModel::open(&manifest);

    let first = btn_model.requirements()[0].id.clone();
    let second = btn_model.requirements()[1].id.clone();
    btn_model.select(&first);
    btn_model.select(&second);
    key_model.select(&first);
    key_model.select(&second);

    // Ctrl+F vs Find button
    assert!(btn_model.dispatch(AppCommand::Find));
    assert!(key_model.handle_shortcut(Shortcut::CtrlF));
    assert_eq!(btn_model.focus(), FocusTarget::Search);
    assert_eq!(key_model.focus(), FocusTarget::Search);
    assert!(btn_model.search_selected());
    assert!(key_model.search_selected());

    // Ctrl+R vs Reload button
    assert!(btn_model.dispatch(AppCommand::Reload));
    assert!(key_model.handle_shortcut(Shortcut::CtrlR));
    assert_eq!(btn_model.selected_id(), key_model.selected_id());

    // Alt+Left vs Back button
    assert!(btn_model.dispatch(AppCommand::Back));
    assert!(key_model.handle_shortcut(Shortcut::AltLeft));
    assert_eq!(btn_model.selected_id(), Some(first.as_str()));
    assert_eq!(key_model.selected_id(), Some(first.as_str()));

    // Ctrl+N vs New ID button
    assert!(btn_model.dispatch(AppCommand::NewId));
    assert!(key_model.handle_shortcut(Shortcut::CtrlN));
    assert_eq!(btn_model.drafts().len(), 1);
    assert_eq!(key_model.drafts().len(), 1);
    assert_eq!(btn_model.focus(), FocusTarget::DraftTitle);
    assert_eq!(key_model.focus(), FocusTarget::DraftTitle);

    // With text focus in the draft form, Ctrl+F, Ctrl+R, Alt+Left still work and Ctrl+N creates a second draft.
    key_model.set_focus(FocusTarget::DraftDescription);
    assert!(key_model.handle_shortcut(Shortcut::CtrlF));
    assert_eq!(key_model.focus(), FocusTarget::Search);

    key_model.set_focus(FocusTarget::DraftTitle);
    assert!(key_model.handle_shortcut(Shortcut::CtrlR));
    assert_eq!(key_model.drafts().len(), 1);

    key_model.select(&first);
    key_model.select(&second);
    key_model.set_focus(FocusTarget::DraftTitle);
    assert!(key_model.handle_shortcut(Shortcut::AltLeft));
    assert_eq!(key_model.selected_id(), Some(first.as_str()));

    key_model.set_focus(FocusTarget::DraftDescription);
    assert!(key_model.handle_shortcut(Shortcut::CtrlN));
    assert_eq!(key_model.drafts().len(), 2);
    assert_eq!(key_model.focus(), FocusTarget::DraftTitle);
}

// ADR-0011: switching manifests clears leftover draft session state and ID generation errors.
#[test]
fn open_path_clears_draft_session_state_and_id_generation_error() {
    let other_ws = TempDir::new().expect("temp dir");
    copy_dir_all(&market_bell_workspace(), other_ws.path());
    let first_manifest = market_bell_workspace().join("tracewerk.toml");
    let second_manifest = other_ws.path().join("tracewerk.toml");

    let mut model = ViewModel::open(&first_manifest);
    model.new_id().expect("New ID succeeds");
    model.set_draft_title("Leftover draft");
    model.draft_dirty = true;
    model.draft_can_undo = true;
    model.draft_can_redo = true;
    model.new_id_modal_open = true;
    model.suspended_revision_draft = Some("REQ-0001".to_string());
    model.discard_confirmation_pending = true;

    let mut failing = ScriptedIdGenerator::new(vec![Err("entropy unavailable".to_string())]);
    assert!(model.new_id_with(&mut failing).is_err());

    assert_eq!(model.drafts().len(), 1);
    assert!(model.active_draft().is_some());
    assert!(model.draft_active);
    assert!(model.draft_dirty);
    assert!(model.draft_can_undo);
    assert!(model.draft_can_redo);
    assert!(model.is_new_id_modal_open());
    assert!(model.suspended_revision_draft.is_some());
    assert!(model.discard_confirmation_pending());
    assert!(model.id_generation_error().is_some());

    model.open_path(&second_manifest);

    assert!(model.drafts().is_empty());
    assert!(model.active_draft().is_none());
    assert!(!model.draft_active);
    assert!(!model.draft_dirty);
    assert!(!model.draft_can_undo);
    assert!(!model.draft_can_redo);
    assert!(!model.is_new_id_modal_open());
    assert!(model.suspended_revision_draft.is_none());
    assert!(!model.discard_confirmation_pending());
    assert!(model.id_generation_error().is_none());
}

// REQ-0100, REQ-0113: begin_open with dirty draft and different manifest asks for confirmation; cancel keeps state.
#[test]
fn req_0100_begin_open_different_manifest_with_dirty_draft_requires_confirmation_and_cancel_keeps_drafts()
 {
    let other_ws = TempDir::new().expect("temp dir");
    copy_dir_all(&market_bell_workspace(), other_ws.path());
    let first_manifest = market_bell_workspace().join("tracewerk.toml");
    let second_manifest = other_ws.path().join("tracewerk.toml");

    let mut model = ViewModel::open(&first_manifest);
    let draft_id = model.new_id().expect("New ID succeeds").id.clone();
    model.set_draft_title("Unsaved title");
    assert!(model.has_dirty_draft());

    assert!(model.begin_open(&second_manifest).is_none());
    assert!(model.close_confirmation_pending());
    assert_eq!(model.pending_open_path(), Some(second_manifest.as_path()));
    assert_eq!(model.manifest_path(), Some(first_manifest.as_path()));
    assert_eq!(model.drafts().len(), 1);

    model.cancel_close_workspace();
    assert!(!model.close_confirmation_pending());
    assert!(model.pending_open_path().is_none());
    assert_eq!(model.manifest_path(), Some(first_manifest.as_path()));
    assert_eq!(model.drafts().len(), 1);
    assert_eq!(model.drafts()[0].id, draft_id);
    assert_eq!(model.drafts()[0].title, "Unsaved title");
}

// REQ-0100: begin_open + finish_analysis on the same manifest keeps drafts without confirmation.
#[test]
fn req_0100_begin_open_same_manifest_keeps_drafts() {
    let manifest = market_bell_workspace().join("tracewerk.toml");

    let mut model = ViewModel::open(&manifest);
    let draft_id = model.new_id().expect("New ID succeeds").id.clone();
    model.set_draft_title("Still editing");
    assert!(model.has_dirty_draft());

    let request = model
        .begin_open(&manifest)
        .expect("opening same manifest should not ask for confirmation");
    assert!(!model.close_confirmation_pending());
    let result = request.run();
    model.finish_analysis(result);

    assert_eq!(model.manifest_path(), Some(manifest.as_path()));
    assert_eq!(model.drafts().len(), 1);
    assert_eq!(model.drafts()[0].id, draft_id);
    assert_eq!(model.drafts()[0].title, "Still editing");
    assert!(model.has_dirty_draft());
}

// REQ-0100, REQ-0113, ADR-0011: switching without edited drafts, or after confirming, clears drafts, UI state, ID error, pending IDs, and notice.
#[test]
fn req_0100_begin_open_switch_clears_drafts_id_error_pending_ids_and_notice() {
    let other_ws = TempDir::new().expect("temp dir");
    copy_dir_all(&market_bell_workspace(), other_ws.path());
    let first_manifest = market_bell_workspace().join("tracewerk.toml");
    let second_manifest = other_ws.path().join("tracewerk.toml");

    // Case A: clean draft (no edits) switches immediately and clears state.
    let mut clean_model = ViewModel::open(&first_manifest);
    let pending_id = clean_model.new_id().expect("New ID succeeds").id.clone();
    assert!(!clean_model.has_dirty_draft());
    let mut failing = ScriptedIdGenerator::new(vec![Err("entropy unavailable".to_string())]);
    assert!(clean_model.new_id_with(&mut failing).is_err());
    clean_model.pending_new_ids.push(pending_id.clone());
    clean_model.new_id_reload_notice = Some(crate::model::NewIdReloadNotice::Pending {
        id: pending_id.clone(),
    });
    clean_model.new_id_modal_open = true;
    clean_model.suspended_revision_draft = Some("REQ-0001".to_string());
    clean_model.discard_confirmation_pending = true;

    let request = clean_model
        .begin_open(&second_manifest)
        .expect("clean switch should start immediately");
    assert!(!clean_model.close_confirmation_pending());
    clean_model.finish_analysis(request.run());

    assert_eq!(clean_model.manifest_path(), Some(second_manifest.as_path()));
    assert!(clean_model.drafts().is_empty());
    assert!(clean_model.active_draft().is_none());
    assert!(!clean_model.is_new_id_modal_open());
    assert!(clean_model.suspended_revision_draft.is_none());
    assert!(!clean_model.discard_confirmation_pending());
    assert!(clean_model.id_generation_error().is_none());
    assert!(clean_model.pending_new_ids.is_empty());
    assert!(clean_model.new_id_reload_notice().is_none());

    // Case B: dirty draft asks for confirmation; after confirm, clears state.
    let mut dirty_model = ViewModel::open(&first_manifest);
    let dirty_id = dirty_model.new_id().expect("New ID succeeds").id.clone();
    dirty_model.set_draft_title("Edited draft");
    let mut failing = ScriptedIdGenerator::new(vec![Err("entropy unavailable".to_string())]);
    assert!(dirty_model.new_id_with(&mut failing).is_err());
    dirty_model.pending_new_ids.push(dirty_id.clone());
    dirty_model.new_id_reload_notice = Some(crate::model::NewIdReloadNotice::Pending {
        id: dirty_id.clone(),
    });
    dirty_model.new_id_modal_open = true;
    dirty_model.suspended_revision_draft = Some("REQ-0002".to_string());
    dirty_model.discard_confirmation_pending = true;
    assert!(dirty_model.has_dirty_draft());

    assert!(dirty_model.begin_open(&second_manifest).is_none());
    assert!(dirty_model.close_confirmation_pending());
    let request = dirty_model
        .confirm_open_workspace()
        .expect("confirming should start open");
    assert!(!dirty_model.close_confirmation_pending());
    assert!(dirty_model.pending_open_path().is_none());
    dirty_model.finish_analysis(request.run());

    assert_eq!(dirty_model.manifest_path(), Some(second_manifest.as_path()));
    assert!(dirty_model.drafts().is_empty());
    assert!(dirty_model.active_draft().is_none());
    assert!(!dirty_model.is_new_id_modal_open());
    assert!(dirty_model.suspended_revision_draft.is_none());
    assert!(!dirty_model.discard_confirmation_pending());
    assert!(dirty_model.id_generation_error().is_none());
    assert!(dirty_model.pending_new_ids.is_empty());
    assert!(dirty_model.new_id_reload_notice().is_none());
}
