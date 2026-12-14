mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use sha2::{Digest, Sha256};
use tracewerk_core::{LinkRole, NewIdFormat, NewIdMode, NewIdRequest, prepare_new_id_workspace};
use tracewerk_gui::model::{
    ActiveView, AppCommand, Clipboard, FocusTarget, NewIdReloadNotice, Shortcut, SourceOpener,
    ViewModel, build_editor_invocation,
};

static NEXT_TEMP_ID: AtomicUsize = AtomicUsize::new(0);
const PARENT_ID: &str = "A000000000000001";
const YAML_ID: &str = "A000000000000002";

fn temp_dir() -> PathBuf {
    let n = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "tracewerk-new-id-ctx-test-{}-{n}",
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

fn setup_workspace() -> (PathBuf, PathBuf, ViewModel) {
    let root = temp_dir();
    let manifest = root.join("tracewerk.toml");
    write_file(
        &manifest,
        r#"
coverage_threshold = 0.0
gate_mode = "advisory"

[[sources]]
name = "reqs-md"
kind = "markdown"
root = "docs"
include = ["*.md"]

[[sources]]
name = "reqs-yaml"
kind = "yaml"
root = "specs"
include = ["*.yaml"]
"#,
    );
    write_file(
        &root.join("docs/requirements.md"),
        &format!(
            "# TW:DEF:{PARENT_ID} Print a pickup label\n\
             attr.group: fulfillment\n\
             \n\
             Print a shipping and pickup label.\n"
        ),
    );
    write_file(
        &root.join("specs/extra.yaml"),
        &format!(
            "requirements:\n\
             \x20 - id: \"{YAML_ID}\"\n\
             \x20   title: \"Archive old manifests\"\n\
             \x20   description: \"Archive old manifests.\"\n"
        ),
    );
    let model = ViewModel::open(&manifest);
    (root, manifest, model)
}

#[derive(Default)]
struct RecordingClipboard {
    text: Option<String>,
    fail_next: bool,
}

impl Clipboard for RecordingClipboard {
    fn write(&mut self, text: &str) -> Result<(), String> {
        if self.fail_next {
            self.fail_next = false;
            return Err("clipboard unavailable".to_string());
        }
        self.text = Some(text.to_string());
        Ok(())
    }
}

#[derive(Default)]
struct RecordingOpener {
    opened: Vec<(PathBuf, u32)>,
}

impl SourceOpener for RecordingOpener {
    fn open(&mut self, path: &Path, line: u32) -> Result<(), String> {
        self.opened.push((path.to_path_buf(), line));
        Ok(())
    }
}

fn workspace_digests(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn collect(base: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        let mut entries: Vec<_> = fs::read_dir(dir)
            .expect("read dir")
            .filter_map(|e| e.ok())
            .collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let path = entry.path();
            if path.is_dir() {
                collect(base, &path, out);
            } else {
                let bytes = fs::read(&path).expect("read file for digest");
                let rel = path.strip_prefix(base).expect("rel path").to_path_buf();
                out.insert(rel, Sha256::digest(&bytes).to_vec());
            }
        }
    }
    let mut out = BTreeMap::new();
    collect(root, root, &mut out);
    out
}

#[test]
fn req_0144_modal_entry_focus_trap_escape_and_backdrop_click() {
    let (root, _manifest, mut model) = setup_workspace();
    model.select(PARENT_ID);
    assert_eq!(model.selected_id(), Some(PARENT_ID));

    // Entry 1: Ctrl+N opens blocking modal with focus in DraftTitle.
    assert!(model.handle_shortcut(Shortcut::CtrlN));
    assert!(model.is_new_id_modal_open());
    assert_eq!(model.active_view(), ActiveView::NewId);
    assert_eq!(model.focus(), FocusTarget::DraftTitle);
    assert_eq!(model.selected_id(), Some(PARENT_ID));

    // Tab and Shift+Tab remain inside the modal.
    let order = model.focus_order();
    assert!(!order.is_empty());
    assert!(
        order
            .iter()
            .all(|f| matches!(f, FocusTarget::DraftTitle | FocusTarget::DraftDescription)),
        "focus order while modal is open must stay inside modal: {order:?}"
    );
    assert!(model.handle_shortcut(Shortcut::Tab));
    assert_eq!(model.focus(), FocusTarget::DraftDescription);
    assert!(model.handle_shortcut(Shortcut::Tab));
    assert_eq!(model.focus(), FocusTarget::DraftTitle);
    assert!(model.handle_shortcut(Shortcut::ShiftTab));
    assert_eq!(model.focus(), FocusTarget::DraftDescription);

    // Clicking the dimmed backdrop does not change selection.
    model.handle_new_id_backdrop_click();
    assert_eq!(model.selected_id(), Some(PARENT_ID));

    // Esc closes the modal without changing workspace selection.
    assert!(model.handle_shortcut(Shortcut::Esc));
    assert!(!model.is_new_id_modal_open());
    assert_eq!(model.selected_id(), Some(PARENT_ID));

    // Entry 2: Command bar dispatch opens the same blocking modal.
    assert!(model.dispatch(AppCommand::NewId));
    assert!(model.is_new_id_modal_open());
    assert_eq!(model.focus(), FocusTarget::DraftTitle);
    model.close_new_id_modal();
    assert!(!model.is_new_id_modal_open());

    // Entry 3: Category action opens the same blocking modal.
    model
        .open_new_id_for_category("fulfillment")
        .expect("open from category");
    assert!(model.is_new_id_modal_open());
    assert_eq!(model.focus(), FocusTarget::DraftTitle);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn req_0144_reopen_restores_session_draft_and_restart_clears_it() {
    let (root, manifest, mut model) = setup_workspace();
    model.select(PARENT_ID);
    model.open_new_id_modal().expect("open modal");
    let first_id = model.active_draft().expect("active draft").id.clone();

    model.set_draft_title("Restored title");
    model.set_draft_description("Restored description");
    model.set_draft_mode(NewIdMode::Batch);
    let reserved = model
        .active_draft()
        .expect("active draft")
        .reserved_ids
        .clone();
    assert_eq!(reserved.len(), 2);

    // Close with Esc, then reopen in same session -> text and IDs are restored.
    assert!(model.handle_shortcut(Shortcut::Esc));
    assert!(!model.is_new_id_modal_open());

    model.open_new_id_modal().expect("reopen modal");
    assert!(model.is_new_id_modal_open());
    let restored = model.active_draft().expect("restored draft");
    assert_eq!(restored.id, first_id);
    assert_eq!(restored.title, "Restored title");
    assert_eq!(restored.description, "Restored description");
    assert_eq!(restored.reserved_ids, reserved);

    // Restarting the app (fresh ViewModel) removes the session draft.
    let restarted = ViewModel::open(&manifest);
    assert!(restarted.drafts().is_empty());
    assert!(!restarted.is_new_id_modal_open());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn req_0145_context_prefill_category_parent_missing_impl_and_clear_context() {
    let (root, _manifest, mut model) = setup_workspace();

    // Category action supplies its path.
    model
        .open_new_id_for_category("fulfillment")
        .expect("open from category");
    let cat_draft = model.active_draft().expect("draft");
    assert_eq!(cat_draft.category.as_deref(), Some("fulfillment"));
    model.close_new_id_modal();

    // Selected requirement supplies its ID as parent and its category when present.
    model.select(PARENT_ID);
    model.open_new_id_modal().expect("open from selected req");
    let req_draft = model.active_draft().expect("draft");
    assert_eq!(req_draft.parent_id.as_deref(), Some(PARENT_ID));
    assert_eq!(req_draft.category.as_deref(), Some("fulfillment"));

    // Clear context empties inherited fields while keeping workspace selection unchanged.
    model.clear_new_id_context();
    let cleared = model.active_draft().expect("draft");
    assert_eq!(cleared.parent_id, None);
    assert_eq!(cleared.category, None);
    assert_eq!(model.selected_id(), Some(PARENT_ID));
    model.close_new_id_modal();

    // Missing IMPL cell selects Link Evidence with that row ID and LinkRole::Impl.
    model
        .open_new_id_for_missing_evidence(PARENT_ID, LinkRole::Impl)
        .expect("open from missing impl");
    let ev_draft = model.active_draft().expect("draft");
    assert_eq!(ev_draft.mode, NewIdMode::Evidence);
    assert_eq!(ev_draft.evidence_target_id.as_deref(), Some(PARENT_ID));
    assert_eq!(ev_draft.evidence_role, Some(LinkRole::Impl));

    // Clear context in Link Evidence clears both target and role while keeping selection.
    model.clear_new_id_context();
    let cleared_ev = model.active_draft().expect("draft");
    assert_eq!(cleared_ev.evidence_target_id, None);
    assert_eq!(cleared_ev.evidence_role, None);
    assert_eq!(model.selected_id(), Some(PARENT_ID));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn req_0145_open_without_workspace_permits_new_requirement() {
    let mut model = ViewModel::empty();
    assert!(model.dispatch(AppCommand::NewId));
    assert!(model.is_new_id_modal_open());
    assert_eq!(model.active_view(), ActiveView::NewId);

    let draft = model.active_draft().expect("draft without workspace");
    assert_eq!(draft.mode, NewIdMode::Requirement);
    assert_eq!(draft.parent_id, None);
    assert_eq!(draft.category, None);
    assert!(!draft.id.is_empty());
    let draft_id = draft.id.clone();

    model.set_draft_title("Standalone requirement");
    let preview = model.new_id_preview().expect("preview without workspace");
    assert!(preview.snippet.contains("Standalone requirement"));
    assert!(preview.snippet.contains(&draft_id));
}

#[test]
fn req_0151_paste_target_matches_core_cli_and_editor_launch_args() {
    let (root, manifest, mut model) = setup_workspace();
    model.select(PARENT_ID);
    model.open_new_id_modal().expect("open modal");
    model.set_draft_title("Child requirement");

    let draft = model.active_draft().expect("draft").clone();
    let core_res = prepare_new_id_workspace(
        Some(manifest.as_path()),
        &NewIdRequest {
            mode: NewIdMode::Requirement,
            format: NewIdFormat::Markdown,
            title: "Child requirement".to_string(),
            description: String::new(),
            category: draft.category.clone(),
            parent_id: draft.parent_id.clone(),
            evidence_target_id: None,
            evidence_role: None,
            batch_count: None,
            draft_ids: vec![draft.id.clone()],
            excluded_ids: Vec::new(),
        },
    )
    .expect("core prepare_new_id_workspace");

    let expected_target = core_res.paste_target.expect("core paste target");
    let gui_target = draft.paste_target.as_ref().expect("gui paste target");
    assert_eq!(gui_target.file, expected_target.file);
    assert_eq!(gui_target.line, expected_target.line);

    let mut opener = RecordingOpener::default();
    model
        .open_new_id_paste_target_with(&mut opener)
        .expect("open paste target in editor");
    assert_eq!(opener.opened.len(), 1);
    let (opened_path, opened_line) = &opener.opened[0];
    assert!(
        opened_path.ends_with(&expected_target.file),
        "opened path {:?} should end with {}",
        opened_path,
        expected_target.file
    );
    assert_eq!(*opened_line, expected_target.line);

    let inv = build_editor_invocation("code -g {file}:{line}", opened_path, *opened_line)
        .expect("editor invocation");
    assert_eq!(inv.program, "code");
    assert_eq!(
        inv.args,
        vec![
            "-g".to_string(),
            format!("{}:{}", opened_path.display(), expected_target.line)
        ]
    );

    // Workspace without a matching editable Markdown file shows unavailable target while Copy ID remains enabled.
    let no_md_root = temp_dir();
    let no_md_manifest = no_md_root.join("tracewerk.toml");
    write_file(
        &no_md_manifest,
        r#"
coverage_threshold = 0.0
gate_mode = "advisory"

[[sources]]
name = "reqs-yaml"
kind = "yaml"
root = "specs"
include = ["*.yaml"]
"#,
    );
    write_file(
        &no_md_root.join("specs/extra.yaml"),
        &format!(
            "requirements:\n\
             \x20 - id: \"{YAML_ID}\"\n\
             \x20   title: \"YAML only\"\n\
             \x20   description: \"YAML only.\"\n"
        ),
    );
    let mut no_md_model = ViewModel::open(&no_md_manifest);
    no_md_model.open_new_id_modal().expect("open modal");
    no_md_model.set_draft_title("No markdown target");
    assert!(
        no_md_model
            .active_draft()
            .expect("draft")
            .paste_target
            .is_none()
    );
    assert!(no_md_model.can_copy_id());
    assert!(
        no_md_model
            .open_new_id_paste_target_with(&mut opener)
            .is_err()
    );

    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&no_md_root);
}

#[test]
fn req_0152_copy_id_snippet_copy_and_close_and_ctrl_enter() {
    let (root, _manifest, mut model) = setup_workspace();
    model.open_new_id_modal().expect("open modal");
    model.set_draft_title("Copied requirement");
    let draft_id = model.active_draft().expect("draft").id.clone();
    let preview = model.new_id_preview().expect("preview").snippet;

    let mut clipboard = RecordingClipboard::default();
    model.copy_id_with(&mut clipboard).expect("copy id");
    assert_eq!(clipboard.text.as_deref(), Some(draft_id.as_str()));
    assert!(model.is_new_id_modal_open());

    model
        .copy_snippet_with(&mut clipboard)
        .expect("copy snippet");
    assert_eq!(clipboard.text.as_deref(), Some(preview.as_str()));
    assert!(model.is_new_id_modal_open());

    clipboard.text = None;
    model
        .copy_and_close_with(&mut clipboard)
        .expect("copy and close");
    assert_eq!(clipboard.text.as_deref(), Some(preview.as_str()));
    assert!(!model.is_new_id_modal_open());

    // Reopen and verify Ctrl+Enter copies preview to the clipboard and closes modal.
    model.open_new_id_modal().expect("reopen modal");
    clipboard.text = None;
    assert!(model.handle_shortcut_with_clipboard(Shortcut::CtrlEnter, &mut clipboard));
    assert_eq!(clipboard.text.as_deref(), Some(preview.as_str()));
    assert!(!model.is_new_id_modal_open());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn req_0152_clipboard_failure_retry_and_unchanged_source_digests() {
    let (root, _manifest, mut model) = setup_workspace();
    let before = workspace_digests(&root);

    model.select(PARENT_ID);
    model.open_new_id_modal().expect("open modal");
    model.set_draft_title("Retry copy requirement");
    let preview = model.new_id_preview().expect("preview").snippet;

    let mut clipboard = RecordingClipboard {
        text: None,
        fail_next: true,
    };
    assert!(model.copy_and_close_with(&mut clipboard).is_err());
    assert!(model.is_new_id_modal_open());
    assert!(model.can_retry_copy());

    model.retry_copy_with(&mut clipboard).expect("retry copy");
    assert_eq!(clipboard.text.as_deref(), Some(preview.as_str()));
    assert!(!model.is_new_id_modal_open());

    // Editor launch + copy actions leave all workspace files untouched.
    model.open_new_id_modal().expect("reopen");
    let mut opener = RecordingOpener::default();
    model
        .open_new_id_paste_target_with(&mut opener)
        .expect("open in editor");
    let after = workspace_digests(&root);
    assert_eq!(before, after);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn req_0153_reload_pending_confirmation_jump_to_item_and_enter() {
    let (root, _manifest, mut model) = setup_workspace();
    model.open_new_id_modal().expect("open modal");
    model.set_draft_title("Externally saved requirement");
    let draft_id = model.active_draft().expect("draft").id.clone();
    let snippet = model.new_id_preview().expect("preview").snippet;

    let mut clipboard = RecordingClipboard::default();
    model
        .copy_and_close_with(&mut clipboard)
        .expect("copy and close");
    assert_eq!(
        model.new_id_reload_notice(),
        Some(&NewIdReloadNotice::Pending {
            id: draft_id.clone()
        })
    );

    // Reload before saving retains the pending notice.
    assert!(model.handle_shortcut(Shortcut::CtrlR));
    assert_eq!(
        model.new_id_reload_notice(),
        Some(&NewIdReloadNotice::Pending {
            id: draft_id.clone()
        })
    );

    // Save the copied definition externally into docs/requirements.md, then reload via Ctrl+R.
    let md_path = root.join("docs/requirements.md");
    let existing = fs::read_to_string(&md_path).expect("read requirements.md");
    let appended = format!("{existing}\n{snippet}\n");
    fs::write(&md_path, appended).expect("write updated requirements.md");

    assert!(model.handle_shortcut(Shortcut::CtrlR));
    let (found_file, found_line) = match model.new_id_reload_notice() {
        Some(NewIdReloadNotice::Found { id, file, line }) => {
            assert_eq!(id, &draft_id);
            assert!(file.ends_with("requirements.md"));
            assert!(*line > 1);
            (file.clone(), *line)
        }
        other => panic!("expected Found notice after reload, got {other:?}"),
    };
    let loaded_req = model
        .requirements()
        .iter()
        .find(|r| r.id == draft_id)
        .expect("new requirement loaded");
    assert_eq!(loaded_req.file, found_file);
    assert_eq!(loaded_req.line, found_line);

    // Jump to item selects the new requirement and clears the notice.
    assert!(model.jump_to_new_id_item());
    assert_eq!(model.selected_id(), Some(draft_id.as_str()));
    assert!(model.selected_requirement().is_some());
    assert!(model.new_id_reload_notice().is_none());

    // Enter shortcut also jumps when a Found notice is active.
    model.select(PARENT_ID);
    model.open_new_id_modal().expect("open modal 2");
    model.set_draft_title("Second external requirement");
    let second_id = model.active_draft().expect("draft 2").id.clone();
    assert_ne!(
        second_id, draft_id,
        "confirmed draft must not be reused on next New ID"
    );
    let second_snippet = model.new_id_preview().expect("preview 2").snippet;
    model
        .copy_and_close_with(&mut clipboard)
        .expect("copy and close 2");
    assert!(model.handle_shortcut(Shortcut::CtrlR));
    assert_eq!(
        model.new_id_reload_notice(),
        Some(&NewIdReloadNotice::Pending {
            id: second_id.clone()
        })
    );
    let existing2 = fs::read_to_string(&md_path).expect("read requirements.md");
    fs::write(&md_path, format!("{existing2}\n{second_snippet}\n")).expect("write second");
    assert!(model.handle_shortcut(Shortcut::CtrlR));
    assert!(matches!(
        model.new_id_reload_notice(),
        Some(NewIdReloadNotice::Found { .. })
    ));
    assert!(model.handle_shortcut(Shortcut::Enter));
    assert_eq!(model.selected_id(), Some(second_id.as_str()));

    // Opening New ID from Release preserves Release as workspace_view() and restores it on close.
    assert!(model.open_work_mode(tracewerk_gui::model::WorkMode::Release));
    assert_eq!(model.active_view(), ActiveView::Release);
    model
        .open_new_id_for_missing_evidence(PARENT_ID, LinkRole::Impl)
        .expect("open from release");
    assert_eq!(model.workspace_view(), ActiveView::Release);
    assert!(!model.handle_shortcut(Shortcut::CtrlK));
    assert!(!model.global_jump_open());
    assert_eq!(model.focus(), FocusTarget::DraftTitle);
    model.close_new_id_modal();
    assert_eq!(model.active_view(), ActiveView::Release);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn req_0144_new_id_modal_preserves_active_revision_background_and_restores_on_escape() {
    let (root, _manifest, mut model) = setup_workspace();
    model.select(PARENT_ID);
    model.revise_selected().expect("open revision");
    assert_eq!(model.active_view(), ActiveView::Revision);
    assert_eq!(model.workspace_view(), ActiveView::Revision);
    model.set_draft_title("Revised parent title");

    assert!(model.handle_shortcut(Shortcut::CtrlN));
    assert!(model.is_new_id_modal_open());
    assert_eq!(model.active_view(), ActiveView::NewId);
    assert_eq!(
        model.workspace_view(),
        ActiveView::Revision,
        "background view behind New ID modal must remain Revision"
    );

    assert!(model.handle_shortcut(Shortcut::Esc));
    assert!(!model.is_new_id_modal_open());
    assert_eq!(model.active_view(), ActiveView::Revision);
    assert_eq!(model.workspace_view(), ActiveView::Revision);
    let restored = model.active_draft().expect("revision draft restored");
    assert!(restored.revision_base().is_some());
    assert_eq!(restored.id, PARENT_ID);
    assert_eq!(restored.title, "Revised parent title");

    let _ = fs::remove_dir_all(&root);
}
