mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use tracewerk_core::{
    LinkRole, NewIdFormat, NewIdMode, NewIdRequest, TitleMatchKind, prepare_new_id_workspace,
};
use tracewerk_gui::model::ViewModel;

static NEXT_TEMP_ID: AtomicUsize = AtomicUsize::new(0);
const PARENT_ID: &str = "A000000000000001";
const YAML_ID: &str = "A000000000000002";

fn temp_dir() -> PathBuf {
    let n = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "tracewerk-new-id-gui-test-{}-{n}",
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

#[test]
fn req_0147_evidence_mode_requires_selection_and_renders_roles() {
    let (root, _, mut model) = setup_workspace();
    model.new_id().expect("open new id");
    model.set_draft_mode(NewIdMode::Evidence);

    let form = model.draft_form().expect("form");
    assert!(!form.can_copy_evidence);
    assert!(form.evidence_target_prompt.is_some());

    model.set_draft_evidence_target(Some(PARENT_ID));
    for (role, label) in [
        (LinkRole::Arch, "ARCH"),
        (LinkRole::Impl, "IMPL"),
        (LinkRole::Ver, "VER"),
    ] {
        model.set_draft_evidence_role(role);
        let form = model.draft_form().expect("form");
        assert!(form.can_copy_evidence);
        assert!(form.evidence_target_prompt.is_none());
        assert_eq!(
            form.preview.as_deref(),
            Some(format!("TW:{label}:{PARENT_ID}").as_str())
        );
    }

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn req_0148_batch_reserve_2_and_20_excludes_workspace_and_open_drafts() {
    let (root, _, mut model) = setup_workspace();

    model.new_id().expect("draft 1");
    model.set_draft_mode(NewIdMode::Batch);
    model.set_draft_batch_count(2).expect("batch 2");
    let ids2 = model.draft_form().expect("form 1").reserved_ids;
    assert_eq!(ids2.len(), 2);

    model.new_id().expect("draft 2");
    model.set_draft_mode(NewIdMode::Batch);
    model.set_draft_batch_count(20).expect("batch 20");
    let form2 = model.draft_form().expect("form 2");
    assert_eq!(form2.reserved_ids.len(), 20);
    assert_eq!(
        form2.preview.as_deref(),
        Some(form2.reserved_ids.join("\n").as_str())
    );

    let mut seen = BTreeSet::new();
    for id in ids2.iter().chain(form2.reserved_ids.iter()) {
        assert_ne!(id, PARENT_ID);
        assert_ne!(id, YAML_ID);
        assert!(seen.insert(id.clone()), "duplicate reserved ID {id}");
    }

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn req_0149_title_matches_display_inspect_and_clear() {
    let (root, _, mut model) = setup_workspace();
    model.new_id().expect("open new id");

    model.set_draft_title("Print a pickup label");
    let exact_form = model.draft_form().expect("exact form");
    let exact = exact_form
        .title_matches
        .iter()
        .find(|m| m.id == PARENT_ID)
        .expect("exact match");
    assert_eq!(exact.kind, TitleMatchKind::Exact);
    assert_eq!(exact.file, "docs/requirements.md");
    assert_eq!(exact.line, 1);

    model.set_draft_title("Print a pickup label today");
    let similar_form = model.draft_form().expect("similar form");
    let similar = similar_form
        .title_matches
        .iter()
        .find(|m| m.id == PARENT_ID)
        .expect("similar match");
    assert_eq!(similar.kind, TitleMatchKind::Similar);

    model.set_draft_title("Unrelated thermal calibration");
    let cleared_form = model.draft_form().expect("cleared form");
    assert!(cleared_form.title_matches.is_empty());

    model.set_draft_title("Print a pickup label");
    assert!(model.inspect_title_match(PARENT_ID));
    assert_eq!(
        model.selected_requirement().map(|r| r.id.as_str()),
        Some(PARENT_ID)
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn req_0150_format_switching_batch_order_and_regenerate_updates_preview() {
    let (root, _, mut model) = setup_workspace();
    model.new_id().expect("open new id");
    model.set_draft_title("Child requirement");
    model.set_draft_parent(Some(PARENT_ID));
    let original_id = model.draft_form().expect("form").id;

    model.set_draft_new_id_format(NewIdFormat::Markdown);
    let md_preview = model.draft_form().expect("md").preview.expect("md preview");
    assert!(md_preview.contains("Child requirement"));
    assert!(md_preview.contains(PARENT_ID));

    model.set_draft_new_id_format(NewIdFormat::Yaml);
    let yaml_form = model.draft_form().expect("yaml");
    assert_eq!(yaml_form.id, original_id);
    let yaml_preview = yaml_form.preview.expect("yaml preview");
    assert!(yaml_preview.contains("Child requirement"));
    assert!(yaml_preview.contains(PARENT_ID));

    model.set_draft_new_id_format(NewIdFormat::Id);
    let id_form = model.draft_form().expect("id");
    assert_eq!(id_form.id, original_id);
    assert_eq!(id_form.preview.as_deref(), Some(original_id.as_str()));

    model.regenerate_draft_ids().expect("regenerate");
    let regen_form = model.draft_form().expect("regen");
    assert_ne!(regen_form.id, original_id);
    assert_eq!(regen_form.preview.as_deref(), Some(regen_form.id.as_str()));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn req_0154_paste_target_preview_and_copy_id_when_unavailable() {
    let (root, manifest, mut model) = setup_workspace();
    model.new_id().expect("open new id");
    model.set_draft_title("Child requirement");
    model.set_draft_category(Some("fulfillment"));
    model.set_draft_parent(Some(PARENT_ID));

    let form = model.draft_form().expect("form");
    let core_req = NewIdRequest {
        mode: NewIdMode::Requirement,
        format: NewIdFormat::Markdown,
        title: "Child requirement".to_string(),
        category: Some("fulfillment".to_string()),
        parent_id: Some(PARENT_ID.to_string()),
        draft_ids: vec![form.id.clone()],
        ..Default::default()
    };
    let core_res = prepare_new_id_workspace(Some(&manifest), &core_req).expect("core res");
    assert_eq!(form.paste_target, core_res.paste_target);
    assert_eq!(form.preview.as_deref(), Some(core_res.snippet.as_str()));

    // Unavailable target still allows Copy ID.
    model.set_draft_parent(Some(YAML_ID));
    let no_target_form = model.draft_form().expect("no target form");
    assert!(no_target_form.paste_target.is_none());
    assert!(no_target_form.can_copy_id);

    let _ = fs::remove_dir_all(&root);
}
