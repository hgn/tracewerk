//! REQ-0068, REQ-0069, REQ-0096, REQ-0097: copy, retry, validation, and draft stability tests.

use std::fs;

use tempfile::TempDir;
use tracewerk_core::LinkRole;

use super::draft_tests::{copy_dir_all, market_bell_workspace, workspace_digests};
use super::*;

struct FakeClipboard {
    fail_next: usize,
    writes: Vec<String>,
}

impl FakeClipboard {
    fn new(fail_next: usize) -> Self {
        Self {
            fail_next,
            writes: Vec::new(),
        }
    }

    fn last(&self) -> Option<&str> {
        self.writes.last().map(String::as_str)
    }
}

impl Clipboard for FakeClipboard {
    fn write(&mut self, text: &str) -> Result<(), String> {
        if self.fail_next > 0 {
            self.fail_next -= 1;
            return Err("clipboard unavailable".to_string());
        }
        self.writes.push(text.to_string());
        Ok(())
    }
}

#[test]
fn req_0068_copy_id_and_definition_with_retry_on_clipboard_failure() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    let id = model.new_id().expect("new id").id.clone();
    model.set_draft_title("Print a pickup label");
    model.set_draft_description("Line 1\nLine 2");

    let mut clipboard = FakeClipboard::new(0);
    model.copy_id_with(&mut clipboard).expect("copy id");
    assert_eq!(clipboard.last(), Some(id.as_str()));
    assert_eq!(clipboard.last().map(str::len), Some(16));

    // Markdown rendered bytes match preview and clipboard.
    let expected_md = model.draft_preview().expect("markdown preview");
    model
        .copy_definition_with(&mut clipboard)
        .expect("copy markdown definition");
    assert_eq!(clipboard.last(), Some(expected_md.as_str()));

    // YAML rendered bytes match preview and clipboard.
    model.set_draft_format(DraftFormat::Yaml);
    let expected_yaml = model.draft_preview().expect("yaml preview");
    let mut failing = FakeClipboard::new(1);
    let err = model
        .copy_definition_with(&mut failing)
        .expect_err("first write fails");
    assert!(!err.is_empty());
    assert_eq!(model.copy_error(), Some(err.as_str()));
    assert!(model.can_retry_copy());
    assert_eq!(model.drafts().len(), 1);
    assert_eq!(model.drafts()[0].title, "Print a pickup label");
    assert_eq!(model.drafts()[0].description, "Line 1\nLine 2");

    model
        .retry_copy_with(&mut failing)
        .expect("retry writes same bytes");
    assert_eq!(failing.last(), Some(expected_yaml.as_str()));
    assert!(model.copy_error().is_none());
    assert!(!model.can_retry_copy());
    assert_eq!(model.drafts().len(), 1);
}

#[test]
fn req_0069_blocked_copy_definition_shows_reason_while_copy_id_succeeds() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    let id = model.new_id().expect("new id").id.clone();
    let mut clipboard = FakeClipboard::new(0);

    // 1. Empty trimmed title
    model.set_draft_title("   ");
    model.set_draft_description("Body");
    assert!(!model.can_copy_definition());
    assert!(model.copy_definition_blocked_reason().is_some());
    assert!(model.draft_preview().is_none());
    assert!(model.copy_definition_with(&mut clipboard).is_err());
    model
        .copy_id_with(&mut clipboard)
        .expect("copy id succeeds");
    assert_eq!(clipboard.last(), Some(id.as_str()));

    // 2. Title with line break
    model.set_draft_title("Line 1\nLine 2");
    assert!(!model.can_copy_definition());
    assert!(model.copy_definition_blocked_reason().is_some());
    assert!(model.copy_definition_with(&mut clipboard).is_err());
    model
        .copy_id_with(&mut clipboard)
        .expect("copy id succeeds");
    assert_eq!(clipboard.last(), Some(id.as_str()));

    // 3. Malformed token TW:DEF:123 in description
    model.set_draft_title("Valid title");
    model.set_draft_description("Bad token TW:DEF:123 here");
    assert!(!model.can_copy_definition());
    assert!(model.copy_definition_blocked_reason().is_some());
    assert!(model.copy_definition_with(&mut clipboard).is_err());
    model
        .copy_id_with(&mut clipboard)
        .expect("copy id succeeds");
    assert_eq!(clipboard.last(), Some(id.as_str()));

    // 4. Valid draft is not blocked
    model.set_draft_description("Clean body");
    assert!(model.can_copy_definition());
    assert!(model.copy_definition_blocked_reason().is_none());
    assert!(model.draft_preview().is_some());
    model
        .copy_definition_with(&mut clipboard)
        .expect("valid draft copies");
}

#[test]
fn req_0096_copy_link_all_four_roles_round_trip_and_no_workspace_writes() {
    let tmp = TempDir::new().expect("temp workspace");
    let ws = tmp.path().join("workspace");
    copy_dir_all(&market_bell_workspace(), &ws);
    let before = workspace_digests(&ws);

    let manifest = ws.join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    let existing_id = model.requirements()[0].id.clone();
    model.select(&existing_id);

    let roles = model.copy_link_roles();
    assert_eq!(
        roles,
        &[LinkRole::Ref, LinkRole::Arch, LinkRole::Impl, LinkRole::Ver]
    );
    assert!(!roles.contains(&LinkRole::Def));

    let mut clipboard = FakeClipboard::new(0);
    for &role in roles {
        model
            .copy_link_with(role, &mut clipboard)
            .expect("copy link");
        let token = clipboard.last().expect("clipboard token").to_string();
        let expected_role = match role {
            LinkRole::Ref => "REF",
            LinkRole::Arch => "ARCH",
            LinkRole::Impl => "IMPL",
            LinkRole::Ver => "VER",
            LinkRole::Def => unreachable!(),
        };
        assert_eq!(token, format!("TW:{expected_role}:{existing_id}"));

        let extract_dir = TempDir::new().expect("temp extract root");
        fs::create_dir_all(extract_dir.path().join("src")).expect("src dir");
        fs::write(
            extract_dir.path().join("src/note.txt"),
            format!("{token}\n"),
        )
        .expect("write");
        let extract_manifest = tracewerk_core::manifest::parse_manifest(
            "[[sources]]\nname = \"src\"\nkind = \"text\"\nroot = \"src\"\ninclude = [\"**/*.txt\"]\n",
            "tracewerk.toml",
        )
        .expect("parse manifest");
        let outcome =
            tracewerk_core::extract::extract_workspace(extract_dir.path(), &extract_manifest);
        assert!(outcome.diagnostics.is_empty(), "{:?}", outcome.diagnostics);
        let intermediate = outcome.intermediate.expect("intermediate");
        assert_eq!(intermediate.malformed_tokens.len(), 0);
        assert_eq!(intermediate.links.len(), 1);
        assert_eq!(intermediate.links[0].role, role);
        assert_eq!(intermediate.links[0].target_id, existing_id);
    }

    assert_eq!(model.drafts().len(), 0);
    assert_eq!(workspace_digests(&ws), before);
}

#[test]
fn req_0097_drafts_stay_stable_across_reload_resize_task_change_and_failed_copy() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);

    let id1 = model.new_id().expect("draft 1").id.clone();
    model.set_draft_title("First draft");
    model.set_draft_description("Desc 1");
    model.set_draft_format(DraftFormat::Markdown);

    let id2 = model.new_id().expect("draft 2").id.clone();
    model.set_draft_title("Second draft");
    model.set_draft_description("Desc 2");
    model.set_draft_format(DraftFormat::Yaml);

    let expected_undo_1 = model.drafts()[0].undo_len();
    let expected_undo_2 = model.drafts()[1].undo_len();

    // 1. Reload
    model.reload();
    // 2. Resize
    let _ = crate::layout::compute_layout(960.0, 640.0);
    model.set_tree_viewport_rows(20);
    // 3. Task change
    let req_id = model.requirements()[0].id.clone();
    model.show_dashboard();
    model.open_category(HealthCategory::Unverified);
    model.select(&req_id);
    // 4. Failed copy
    model.select_draft(&id2);
    let mut failing = FakeClipboard::new(1);
    assert!(model.copy_definition_with(&mut failing).is_err());

    assert_eq!(model.drafts().len(), 2);
    assert_eq!(model.drafts()[0].id, id1);
    assert_eq!(model.drafts()[0].title, "First draft");
    assert_eq!(model.drafts()[0].description, "Desc 1");
    assert_eq!(model.drafts()[0].format, DraftFormat::Markdown);
    assert_eq!(model.drafts()[0].undo_len(), expected_undo_1);

    assert_eq!(model.drafts()[1].id, id2);
    assert_eq!(model.drafts()[1].title, "Second draft");
    assert_eq!(model.drafts()[1].description, "Desc 2");
    assert_eq!(model.drafts()[1].format, DraftFormat::Yaml);
    assert_eq!(model.drafts()[1].undo_len(), expected_undo_2);
}

#[test]
fn req_0068_copy_definition_requires_active_draft() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    let existing_id = model.requirements()[0].id.clone();
    model.select(&existing_id);

    assert!(model.active_draft().is_none());
    assert!(!model.can_copy_definition());
    assert!(model.copy_definition_blocked_reason().is_some());

    let mut clipboard = FakeClipboard::new(0);
    assert!(model.copy_definition_with(&mut clipboard).is_err());
    assert!(model.copy_and_close_with(&mut clipboard).is_err());
    assert!(clipboard.writes.is_empty());
}

#[test]
fn req_0068_inspector_copy_failure_sets_error_and_retry() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    let existing_id = model.requirements()[0].id.clone();
    model.select(&existing_id);
    assert!(model.active_draft().is_none());

    let mut failing = FakeClipboard::new(1);
    let err = model
        .copy_id_with(&mut failing)
        .expect_err("first copy id write fails");
    assert_eq!(model.copy_error(), Some(err.as_str()));
    assert!(model.can_retry_copy());

    model
        .retry_copy_with(&mut failing)
        .expect("retry copy id succeeds");
    assert_eq!(failing.last(), Some(existing_id.as_str()));
    assert!(model.copy_error().is_none());
    assert!(!model.can_retry_copy());
}
