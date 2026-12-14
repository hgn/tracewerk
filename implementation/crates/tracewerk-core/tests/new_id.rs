use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use tracewerk_core::extract::extract_workspace;
use tracewerk_core::manifest::parse_manifest;
use tracewerk_core::{
    LinkRole, NewIdFormat, NewIdMode, NewIdRequest, TitleMatchKind, prepare_new_id_workspace,
};

static NEXT_TEMP_ID: AtomicUsize = AtomicUsize::new(0);

const PARENT_ID: &str = "A000000000000001";
const SIBLING_ID: &str = "A000000000000002";
const OTHER_ID: &str = "A000000000000003";

fn temp_dir(label: &str) -> PathBuf {
    let n = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "tracewerk-new-id-core-test-{}-{n}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    let _ = label;
    dir
}

fn write_file(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent dirs");
    }
    fs::write(path, content).expect("write test file");
}

fn setup_workspace() -> (PathBuf, PathBuf) {
    let root = temp_dir("ws");
    let manifest_path = root.join("tracewerk.toml");
    write_file(
        &manifest_path,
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
             Print a shipping and pickup label for each parcel.\n\
             \n\
             # TW:DEF:{SIBLING_ID} Show a pickup deadline\n\
             attr.group: fulfillment\n\
             \n\
             Display the pickup cutoff time.\n"
        ),
    );
    write_file(
        &root.join("specs/extra.yaml"),
        &format!(
            "requirements:\n\
             \x20 - id: \"{OTHER_ID}\"\n\
             \x20   title: \"Archive old manifests\"\n\
             \x20   attributes:\n\
             \x20     group: \"operations\"\n\
             \x20   description: \"Move old manifests to cold storage.\"\n"
        ),
    );
    (root, manifest_path)
}

fn extract_single(ext: &str, snippet: &str) -> tracewerk_core::intermediate::IntermediateFile {
    let root = temp_dir("extract");
    let manifest_toml = format!(
        r#"
[[sources]]
name = "tmp"
kind = "{kind}"
root = "."
include = ["item.{ext}"]
"#,
        kind = if ext == "md" { "markdown" } else { "yaml" }
    );
    let manifest = parse_manifest(&manifest_toml, "tracewerk.toml").expect("parse temp manifest");
    write_file(&root.join(format!("item.{ext}")), snippet);
    let outcome = extract_workspace(&root, &manifest);
    assert!(
        outcome.diagnostics.is_empty(),
        "extract errors for {ext}: {:?}",
        outcome.diagnostics
    );
    let _ = fs::remove_dir_all(&root);
    outcome.intermediate.expect("intermediate")
}

#[test]
fn req_0146_markdown_and_yaml_extract_with_category_parent_and_clear_parent() {
    let (root, manifest) = setup_workspace();

    let md_req = NewIdRequest {
        mode: NewIdMode::Requirement,
        format: NewIdFormat::Markdown,
        title: "Verify carrier barcode".to_string(),
        description: "Check barcode checksum before printing.".to_string(),
        category: Some("fulfillment".to_string()),
        parent_id: Some(PARENT_ID.to_string()),
        ..Default::default()
    };
    let md_res = prepare_new_id_workspace(Some(&manifest), &md_req).expect("md prepare");
    assert_eq!(md_res.ids.len(), 1);
    let draft_id = md_res.ids[0].clone();

    let md_ext = extract_single("md", &md_res.snippet);
    assert_eq!(md_ext.requirements.len(), 1);
    assert_eq!(md_ext.requirements[0].id, draft_id);
    assert_eq!(md_ext.requirements[0].title, "Verify carrier barcode");
    assert!(
        md_ext.requirements[0]
            .description
            .contains("Check barcode checksum before printing.")
    );
    assert_eq!(
        md_ext.requirements[0]
            .attributes
            .get("group")
            .map(String::as_str),
        Some("fulfillment")
    );
    assert!(md_ext.links.iter().any(|l| {
        l.role == LinkRole::Ref
            && l.source_id.as_deref() == Some(draft_id.as_str())
            && l.target_id == PARENT_ID
    }));

    let yaml_req = NewIdRequest {
        format: NewIdFormat::Yaml,
        draft_ids: vec![draft_id.clone()],
        ..md_req.clone()
    };
    let yaml_res = prepare_new_id_workspace(Some(&manifest), &yaml_req).expect("yaml prepare");
    assert_eq!(yaml_res.ids, vec![draft_id.clone()]);
    let yaml_ext = extract_single("yaml", &yaml_res.snippet);
    assert_eq!(yaml_ext.requirements.len(), 1);
    assert_eq!(yaml_ext.requirements[0].id, draft_id);
    assert_eq!(yaml_ext.requirements[0].title, "Verify carrier barcode");
    assert_eq!(
        yaml_ext.requirements[0].description.trim(),
        "Check barcode checksum before printing."
    );
    assert_eq!(
        yaml_ext.requirements[0]
            .attributes
            .get("group")
            .map(String::as_str),
        Some("fulfillment")
    );
    assert!(yaml_ext.links.iter().any(|l| {
        l.role == LinkRole::Ref
            && l.source_id.as_deref() == Some(draft_id.as_str())
            && l.target_id == PARENT_ID
    }));

    // Clearing the parent removes the refinement and keeps the category.
    let cleared_md = NewIdRequest {
        parent_id: None,
        draft_ids: vec![draft_id.clone()],
        ..md_req
    };
    let cleared_md_res =
        prepare_new_id_workspace(Some(&manifest), &cleared_md).expect("cleared md");
    let cleared_md_ext = extract_single("md", &cleared_md_res.snippet);
    assert_eq!(
        cleared_md_ext.requirements[0]
            .attributes
            .get("group")
            .map(String::as_str),
        Some("fulfillment")
    );
    assert!(cleared_md_ext.links.iter().all(|l| l.role != LinkRole::Ref));

    let cleared_yaml = NewIdRequest {
        format: NewIdFormat::Yaml,
        ..cleared_md
    };
    let cleared_yaml_res =
        prepare_new_id_workspace(Some(&manifest), &cleared_yaml).expect("cleared yaml");
    let cleared_yaml_ext = extract_single("yaml", &cleared_yaml_res.snippet);
    assert_eq!(
        cleared_yaml_ext.requirements[0]
            .attributes
            .get("group")
            .map(String::as_str),
        Some("fulfillment")
    );
    assert!(
        cleared_yaml_ext
            .links
            .iter()
            .all(|l| l.role != LinkRole::Ref)
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn req_0147_evidence_snippets_for_arch_impl_ver_without_generating_id() {
    let (root, manifest) = setup_workspace();

    for (role, label) in [
        (LinkRole::Arch, "ARCH"),
        (LinkRole::Impl, "IMPL"),
        (LinkRole::Ver, "VER"),
    ] {
        let req = NewIdRequest {
            mode: NewIdMode::Evidence,
            format: NewIdFormat::Markdown,
            evidence_target_id: Some(PARENT_ID.to_string()),
            evidence_role: Some(role),
            ..Default::default()
        };
        let res = prepare_new_id_workspace(Some(&manifest), &req).expect("evidence prepare");
        assert!(res.ids.is_empty(), "evidence must not generate an ID");
        assert_eq!(res.snippet, format!("TW:{label}:{PARENT_ID}"));
    }

    for bad_role in [LinkRole::Def, LinkRole::Ref] {
        let req = NewIdRequest {
            mode: NewIdMode::Evidence,
            evidence_target_id: Some(PARENT_ID.to_string()),
            evidence_role: Some(bad_role),
            ..Default::default()
        };
        assert!(prepare_new_id_workspace(Some(&manifest), &req).is_err());
    }

    let missing_target = NewIdRequest {
        mode: NewIdMode::Evidence,
        evidence_target_id: None,
        evidence_role: Some(LinkRole::Ver),
        ..Default::default()
    };
    assert!(prepare_new_id_workspace(Some(&manifest), &missing_target).is_err());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn req_0148_reserve_batch_2_and_20_distinct_collision_checked_ids() {
    let (root, manifest) = setup_workspace();
    let open_draft_id = "B000000000000001".to_string();

    let req2 = NewIdRequest {
        mode: NewIdMode::Batch,
        format: NewIdFormat::Id,
        batch_count: Some(2),
        excluded_ids: vec![open_draft_id.clone()],
        ..Default::default()
    };
    let res2 = prepare_new_id_workspace(Some(&manifest), &req2).expect("batch 2");
    assert_eq!(res2.ids.len(), 2);
    assert_eq!(res2.snippet, res2.ids.join("\n"));

    let mut excluded = vec![open_draft_id.clone()];
    excluded.extend(res2.ids.iter().cloned());

    let req20 = NewIdRequest {
        mode: NewIdMode::Batch,
        format: NewIdFormat::Id,
        batch_count: Some(20),
        excluded_ids: excluded.clone(),
        ..Default::default()
    };
    let res20 = prepare_new_id_workspace(Some(&manifest), &req20).expect("batch 20");
    assert_eq!(res20.ids.len(), 20);
    assert_eq!(res20.snippet.lines().count(), 20);
    assert_eq!(res20.snippet, res20.ids.join("\n"));

    let mut all = std::collections::BTreeSet::new();
    for id in res2.ids.iter().chain(res20.ids.iter()) {
        assert_eq!(id.len(), 16);
        assert!(id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'A'..=b'F')));
        assert_ne!(id, PARENT_ID);
        assert_ne!(id, SIBLING_ID);
        assert_ne!(id, OTHER_ID);
        assert_ne!(id, &open_draft_id);
        assert!(all.insert(id.clone()), "duplicate ID {id}");
    }

    for invalid_count in [0, 1, 21] {
        let bad = NewIdRequest {
            mode: NewIdMode::Batch,
            format: NewIdFormat::Id,
            batch_count: Some(invalid_count),
            ..Default::default()
        };
        assert!(prepare_new_id_workspace(Some(&manifest), &bad).is_err());
    }

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn req_0149_title_matching_exact_similar_and_clear_unrelated() {
    let (root, manifest) = setup_workspace();

    let exact_req = NewIdRequest {
        mode: NewIdMode::Requirement,
        format: NewIdFormat::Markdown,
        title: "Print a pickup label".to_string(),
        ..Default::default()
    };
    let exact_res = prepare_new_id_workspace(Some(&manifest), &exact_req).expect("exact");
    let exact_match = exact_res
        .matches
        .iter()
        .find(|m| m.id == PARENT_ID)
        .expect("exact match present");
    assert_eq!(exact_match.kind, TitleMatchKind::Exact);
    assert_eq!(exact_match.title, "Print a pickup label");
    assert_eq!(exact_match.file, "docs/requirements.md");
    assert_eq!(exact_match.line, 1);

    let similar_req = NewIdRequest {
        title: "Print a pickup label today".to_string(),
        draft_ids: exact_res.ids.clone(),
        ..exact_req.clone()
    };
    let similar_res = prepare_new_id_workspace(Some(&manifest), &similar_req).expect("similar");
    let similar_match = similar_res
        .matches
        .iter()
        .find(|m| m.id == PARENT_ID)
        .expect("similar match present");
    assert_eq!(similar_match.kind, TitleMatchKind::Similar);
    assert_eq!(similar_match.file, "docs/requirements.md");
    assert_eq!(similar_match.line, 1);

    let unrelated_req = NewIdRequest {
        title: "Calibrate thermal sensor".to_string(),
        draft_ids: exact_res.ids,
        ..exact_req
    };
    let unrelated_res =
        prepare_new_id_workspace(Some(&manifest), &unrelated_req).expect("unrelated");
    assert!(
        unrelated_res.matches.is_empty(),
        "expected no matches, got {:?}",
        unrelated_res.matches
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn req_0150_preview_formats_batch_order_and_stable_ids() {
    let (root, manifest) = setup_workspace();

    let base_req = NewIdRequest {
        mode: NewIdMode::Requirement,
        format: NewIdFormat::Markdown,
        title: "Child requirement".to_string(),
        parent_id: Some(PARENT_ID.to_string()),
        ..Default::default()
    };
    let md_res = prepare_new_id_workspace(Some(&manifest), &base_req).expect("md");
    let id = md_res.ids[0].clone();
    assert!(md_res.snippet.contains("Child requirement"));
    assert!(md_res.snippet.contains(PARENT_ID));

    let yaml_res = prepare_new_id_workspace(
        Some(&manifest),
        &NewIdRequest {
            format: NewIdFormat::Yaml,
            draft_ids: vec![id.clone()],
            ..base_req.clone()
        },
    )
    .expect("yaml");
    assert_eq!(yaml_res.ids, vec![id.clone()]);
    assert!(yaml_res.snippet.contains("Child requirement"));
    assert!(yaml_res.snippet.contains(PARENT_ID));

    let id_res = prepare_new_id_workspace(
        Some(&manifest),
        &NewIdRequest {
            format: NewIdFormat::Id,
            draft_ids: vec![id.clone()],
            ..base_req
        },
    )
    .expect("id only");
    assert_eq!(id_res.ids, vec![id.clone()]);
    assert_eq!(id_res.snippet, id);

    // Batch preserves reserved ID order across all three formats.
    let batch_seed = prepare_new_id_workspace(
        Some(&manifest),
        &NewIdRequest {
            mode: NewIdMode::Batch,
            format: NewIdFormat::Id,
            batch_count: Some(3),
            ..Default::default()
        },
    )
    .expect("batch seed");
    assert_eq!(batch_seed.ids.len(), 3);

    for fmt in [NewIdFormat::Id, NewIdFormat::Markdown, NewIdFormat::Yaml] {
        let res = prepare_new_id_workspace(
            Some(&manifest),
            &NewIdRequest {
                mode: NewIdMode::Batch,
                format: fmt,
                batch_count: Some(3),
                draft_ids: batch_seed.ids.clone(),
                ..Default::default()
            },
        )
        .expect("batch format");
        let p0 = res.snippet.find(&batch_seed.ids[0]).expect("id 0");
        let p1 = res.snippet.find(&batch_seed.ids[1]).expect("id 1");
        let p2 = res.snippet.find(&batch_seed.ids[2]).expect("id 2");
        assert!(p0 < p1 && p1 < p2, "order not preserved for {fmt:?}");
    }

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn req_0154_paste_target_markdown_parent_and_unavailable_fallback() {
    let (root, manifest) = setup_workspace();

    let md_child = NewIdRequest {
        mode: NewIdMode::Requirement,
        format: NewIdFormat::Markdown,
        title: "Child under markdown parent".to_string(),
        parent_id: Some(PARENT_ID.to_string()),
        ..Default::default()
    };
    let res = prepare_new_id_workspace(Some(&manifest), &md_child).expect("md child");
    let target = res.paste_target.expect("markdown parent paste target");
    assert_eq!(target.file, "docs/requirements.md");
    // Parent starts at line 1, body ends at line 4, sibling starts at line 6.
    assert!(
        target.line >= 4 && target.line <= 6,
        "line was {}",
        target.line
    );

    // Parent in YAML has no matching Markdown target file.
    let yaml_parent_child = NewIdRequest {
        parent_id: Some(OTHER_ID.to_string()),
        ..md_child.clone()
    };
    let res_no_md =
        prepare_new_id_workspace(Some(&manifest), &yaml_parent_child).expect("yaml parent");
    assert!(res_no_md.paste_target.is_none());

    // Standalone (no workspace) has no target.
    let standalone = prepare_new_id_workspace(None, &md_child).expect("standalone draft");
    assert!(standalone.paste_target.is_none());
    assert_eq!(standalone.ids.len(), 1);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn req_0151_paste_target_omitted_when_format_is_not_markdown() {
    let (root, manifest) = setup_workspace();

    for format in [NewIdFormat::Yaml, NewIdFormat::Id] {
        let req = NewIdRequest {
            mode: NewIdMode::Requirement,
            format,
            title: "Child with non-markdown format".to_string(),
            parent_id: Some(PARENT_ID.to_string()),
            ..Default::default()
        };
        let res = prepare_new_id_workspace(Some(&manifest), &req).expect("prepare");
        assert!(
            res.paste_target.is_none(),
            "expected no paste_target for format {format:?}, got {:?}",
            res.paste_target
        );
    }

    let _ = fs::remove_dir_all(&root);
}
