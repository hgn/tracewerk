use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use tracewerk_core::{
    ProvenanceQuery, RepairGroupBy, RepairsQuery, query_evidence_provenance_workspace,
    query_repairs_workspace,
};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_workspace(name: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "tracewerk_repairs_prov_{name}_{}_{}",
        std::process::id(),
        n
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp workspace");
    dir
}

fn scenario_manifest(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join("tests/scenarios")
        .join(name)
        .join("workspace/tracewerk.toml")
}

fn write_file(dir: &Path, rel: &str, content: &str) {
    let path = dir.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent");
    }
    fs::write(path, content).expect("write fixture file");
}

#[test]
fn req_0135_unresolved_ref_names_missing_id_token_line_source_selection_action_and_recheck() {
    let dir = temp_workspace("unresolved_ref");
    write_file(
        &dir,
        "tracewerk.toml",
        r#"gate_mode = "advisory"
[[sources]]
name = "reqs"
kind = "markdown"
root = "."
include = ["reqs.md"]
"#,
    );
    write_file(
        &dir,
        "reqs.md",
        "## TW:DEF:1111111111111111 Known requirement\nTW:REF:AAAAAAAAAAAAAAAA\n",
    );
    let manifest = dir.join("tracewerk.toml");
    let repairs = query_repairs_workspace(&manifest, &RepairsQuery::default()).expect("repairs");
    let item = repairs
        .items
        .iter()
        .find(|i| i.code == "E_UNRESOLVED_REF")
        .expect("E_UNRESOLVED_REF repair item");
    assert_eq!(item.target_id.as_deref(), Some("AAAAAAAAAAAAAAAA"));
    assert!(
        item.cause.contains("AAAAAAAAAAAAAAAA"),
        "cause should name missing ID: {}",
        item.cause
    );
    assert!(
        item.cause.contains("reqs.md:2") || item.cause.contains("line 2"),
        "cause should name token line: {}",
        item.cause
    );
    assert!(
        item.cause.to_ascii_lowercase().contains("source selection")
            || item
                .steps
                .iter()
                .any(|s| s.to_ascii_lowercase().contains("source")),
        "guidance should mention source selection check: cause={} steps={:?}",
        item.cause,
        item.steps
    );
    assert!(
        item.steps.len() >= 2,
        "expected specific action and recheck step: {:?}",
        item.steps
    );
    assert!(
        item.steps
            .iter()
            .any(|s| s.to_ascii_lowercase().contains("reload")
                || s.to_ascii_lowercase().contains("recheck")),
        "expected recheck step: {:?}",
        item.steps
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn req_0135_req_0138_failed_and_skipped_testcases_include_reason_distinct_coverage_effect_report_and_editable_source()
 {
    let manifest = scenario_manifest("northline");
    let repairs = query_repairs_workspace(&manifest, &RepairsQuery::default()).expect("repairs");

    let failed = repairs
        .items
        .iter()
        .find(|i| i.category == "failed" && i.target_id.as_deref() == Some("6E6981A35D3D9E56"))
        .expect("failed repair item for OPS-000100");
    assert_eq!(
        failed.testcase.as_deref(),
        Some("tests.test_dispatch::test_delivery_fails_TW_VER_6E6981A35D3D9E56")
    );
    assert_eq!(
        failed.report_reason.as_deref(),
        Some("Shipment missed the dispatch window")
    );
    assert!(
        failed.cause.contains("Shipment missed the dispatch window"),
        "failed cause should include report reason: {}",
        failed.cause
    );
    assert!(
        failed
            .locations
            .iter()
            .any(|l| { l.file == "results.xml" && l.line == 106 && l.editability == "generated" }),
        "failed locations should include generated JUnit report line 106: {:?}",
        failed.locations
    );
    assert!(
        failed.locations.iter().any(|l| {
            l.file == "tests/test_dispatch.py" && l.line == 8 && l.editability == "editable"
        }),
        "failed locations should include editable testcase function line 8: {:?}",
        failed.locations
    );

    let skipped = repairs
        .items
        .iter()
        .find(|i| i.category == "skipped" && i.target_id.as_deref() == Some("E645F129629C2AE3"))
        .expect("skipped repair item for OPS-000098");
    assert_eq!(
        skipped.testcase.as_deref(),
        Some("tests.test_dispatch::test_transfer_is_skipped_TW_VER_E645F129629C2AE3")
    );
    assert_eq!(
        skipped.report_reason.as_deref(),
        Some("Depot check postponed")
    );
    assert_ne!(
        failed.impact, skipped.impact,
        "failed and skipped items must explain distinct coverage effects"
    );
    assert!(
        skipped
            .locations
            .iter()
            .any(|l| { l.file == "results.xml" && l.line == 100 && l.editability == "generated" }),
        "skipped locations should include generated JUnit report line 100: {:?}",
        skipped.locations
    );
    assert!(
        skipped.locations.iter().any(|l| {
            l.file == "tests/test_dispatch.py" && l.line == 13 && l.editability == "editable"
        }),
        "skipped locations should include editable testcase function line 13: {:?}",
        skipped.locations
    );
}

#[test]
fn req_0135_duplicate_definition_returns_both_editable_locations() {
    let dir = temp_workspace("dup_def");
    write_file(
        &dir,
        "tracewerk.toml",
        r#"gate_mode = "advisory"
[[sources]]
name = "reqs"
kind = "markdown"
root = "."
include = ["*.md"]
"#,
    );
    write_file(&dir, "a.md", "## TW:DEF:2222222222222222 First def\n");
    write_file(&dir, "b.md", "\n## TW:DEF:2222222222222222 Second def\n");
    let manifest = dir.join("tracewerk.toml");
    let repairs = query_repairs_workspace(&manifest, &RepairsQuery::default()).expect("repairs");
    let dup = repairs
        .items
        .iter()
        .find(|i| i.code == "E_DUPLICATE_DEF")
        .expect("E_DUPLICATE_DEF repair item");
    assert!(
        dup.locations
            .iter()
            .any(|l| l.file == "a.md" && l.line == 1 && l.editability == "editable"),
        "expected first definition location: {:?}",
        dup.locations
    );
    assert!(
        dup.locations
            .iter()
            .any(|l| l.file == "b.md" && l.line == 2 && l.editability == "editable"),
        "expected second definition location: {:?}",
        dup.locations
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn req_0135_missing_evidence_identifies_absent_role() {
    let dir = temp_workspace("missing_ev");
    write_file(
        &dir,
        "tracewerk.toml",
        r#"gate_mode = "advisory"
[[sources]]
name = "reqs"
kind = "markdown"
root = "."
include = ["reqs.md"]
"#,
    );
    write_file(
        &dir,
        "reqs.md",
        "## TW:DEF:3333333333333333 Unverified req\n",
    );
    let manifest = dir.join("tracewerk.toml");
    let repairs = query_repairs_workspace(&manifest, &RepairsQuery::default()).expect("repairs");
    let item = repairs
        .items
        .iter()
        .find(|i| {
            i.category == "missing_evidence" && i.target_id.as_deref() == Some("3333333333333333")
        })
        .expect("missing_evidence item");
    assert_eq!(item.missing_role.as_deref(), Some("VER"));
    assert!(
        item.cause.contains("VER"),
        "missing evidence cause must name absent role VER: {}",
        item.cause
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn req_0138_provenance_returns_owner_last_change_null_when_unavailable_and_static_token_is_not_testcase_source()
 {
    let manifest = scenario_manifest("northline");
    let prov = query_evidence_provenance_workspace(
        &manifest,
        &ProvenanceQuery {
            id: Some("6E6981A35D3D9E56".to_string()),
        },
    )
    .expect("provenance for OPS-000100");
    assert_eq!(prov.requirements.len(), 1);
    let req = &prov.requirements[0];
    assert_eq!(req.owner.as_deref(), Some("delivery-team"));
    assert_eq!(req.last_change.as_deref(), Some("2026-12-14"));

    let dispatch_impl = req
        .evidence_locations
        .iter()
        .find(|l| l.file == "src/delivery.py")
        .expect("src/delivery.py evidence");
    assert_eq!(dispatch_impl.editability, "editable");
    assert_eq!(dispatch_impl.owner, None);
    assert_eq!(dispatch_impl.last_change, None);

    let json = serde_json::to_value(&prov).expect("json");
    let req_json = &json["requirements"][0];
    assert_eq!(req_json["owner"], "delivery-team");
    assert_eq!(req_json["last_change"], "2026-12-14");

    // Static token TW:VER:B572F3D00B5CEA6A in links.txt alone must not establish a testcase source.
    let static_only = query_evidence_provenance_workspace(
        &manifest,
        &ProvenanceQuery {
            id: Some("B572F3D00B5CEA6A".to_string()),
        },
    )
    .expect("provenance for B572F3D00B5CEA6A");
    let tc = static_only.requirements[0]
        .testcases
        .first()
        .expect("junit testcase");
    assert_eq!(
        tc.source_location, None,
        "static token alone must not be returned as testcase source"
    );
    assert_eq!(
        tc.report_location.as_ref().map(|l| l.editability.as_str()),
        Some("generated")
    );
}

#[test]
fn req_0135_req_0136_repairs_group_by_and_filters_match_cause_category_source_id_title_and_file() {
    let manifest = scenario_manifest("northline");
    let by_cat = query_repairs_workspace(
        &manifest,
        &RepairsQuery {
            search: Some("test_dispatch.py".to_string()),
            category: Some("failed".to_string()),
            group_by: RepairGroupBy::Source,
            page: None,
            page_size: None,
        },
    )
    .expect("filtered repairs");
    assert_eq!(by_cat.group_by, "source");
    assert!(!by_cat.items.is_empty());
    assert!(by_cat.items.iter().all(|i| i.category == "failed"));
    assert!(by_cat.items.iter().all(|i| {
        i.locations
            .iter()
            .any(|l| l.file.contains("test_dispatch.py"))
    }));
}

#[test]
fn req_0135_req_0137_junit_unresolved_target_is_generated_and_guides_testcase_repair() {
    let dir = temp_workspace("junit_unresolved_target");
    write_file(
        &dir,
        "tracewerk.toml",
        r#"gate_mode = "advisory"
[[sources]]
name = "reqs"
kind = "markdown"
root = "."
include = ["reqs.md"]

[[sources]]
name = "junit"
kind = "junit"
root = "."
include = ["results.xml"]
"#,
    );
    write_file(
        &dir,
        "reqs.md",
        "## TW:DEF:1111111111111111 Known requirement\n",
    );
    write_file(
        &dir,
        "results.xml",
        r#"<testsuite name="suite" tests="1" failures="0">
  <testcase classname="tests.test_app" name="test_stale_TW_VER_AAAAAAAAAAAAAAAA" />
</testsuite>
"#,
    );
    let manifest = dir.join("tracewerk.toml");
    let repairs = query_repairs_workspace(&manifest, &RepairsQuery::default()).expect("repairs");
    let item = repairs
        .items
        .iter()
        .find(|i| {
            i.code == "E_UNRESOLVED_REF" && i.target_id.as_deref() == Some("AAAAAAAAAAAAAAAA")
        })
        .expect("E_UNRESOLVED_REF for generated testcase");
    assert_eq!(item.locations.len(), 1);
    assert_eq!(item.locations[0].file, "results.xml");
    assert_eq!(item.locations[0].editability, "generated");
    assert_eq!(item.locations[0].role, "JUNIT");
    assert!(
        !item.steps.iter().any(|s| s.contains("TW:REF:")),
        "generated JUnit repair should not tell user to verify TW:REF: {:?}",
        item.steps
    );
    assert!(
        item.cause.to_ascii_lowercase().contains("testcase"),
        "cause should describe testcase missing requirement: {}",
        item.cause
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn req_0138_comment_with_old_testcase_name_is_not_matched_as_testcase_source() {
    let dir = temp_workspace("comment_stale_tc");
    write_file(
        &dir,
        "tracewerk.toml",
        r#"gate_mode = "advisory"
[[sources]]
name = "reqs"
kind = "markdown"
root = "."
include = ["reqs.md"]

[[sources]]
name = "tests"
kind = "text"
root = "."
include = ["tests/test_sample.py"]

[[sources]]
name = "junit"
kind = "junit"
root = "."
include = ["results.xml"]
"#,
    );
    write_file(
        &dir,
        "reqs.md",
        "## TW:DEF:1111111111111111 Sample requirement\n",
    );
    write_file(
        &dir,
        "tests/test_sample.py",
        "# TW:VER:1111111111111111\n# old name: test_old_name_TW_VER_1111111111111111\ndef test_renamed_TW_VER_1111111111111111():\n    assert False\n",
    );
    write_file(
        &dir,
        "results.xml",
        r#"<testsuite name="suite" tests="1" failures="1">
  <testcase classname="tests.test_sample" name="test_old_name_TW_VER_1111111111111111">
    <failure message="boom" />
  </testcase>
</testsuite>
"#,
    );
    let manifest = dir.join("tracewerk.toml");
    let prov = query_evidence_provenance_workspace(
        &manifest,
        &ProvenanceQuery {
            id: Some("1111111111111111".to_string()),
        },
    )
    .expect("provenance");
    let tc = prov.requirements[0]
        .testcases
        .first()
        .expect("junit testcase");
    assert_eq!(
        tc.source_location, None,
        "comment containing old testcase name must not match as editable testcase source"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn req_0137_junit_warning_location_is_generated_junit_not_editable_source() {
    let dir = temp_workspace("junit_warning_editability");
    write_file(
        &dir,
        "tracewerk.toml",
        r#"gate_mode = "advisory"
[[sources]]
name = "reqs"
kind = "markdown"
root = "."
include = ["reqs.md"]

[[sources]]
name = "junit"
kind = "junit"
root = "."
include = ["empty.xml"]
"#,
    );
    write_file(
        &dir,
        "reqs.md",
        "## TW:DEF:1111111111111111 Covered-less requirement\n",
    );
    write_file(
        &dir,
        "empty.xml",
        r#"<testsuite name="empty" tests="0" failures="0" />"#,
    );
    let manifest = dir.join("tracewerk.toml");
    let repairs = query_repairs_workspace(&manifest, &RepairsQuery::default()).expect("repairs");
    let warning_item = repairs
        .items
        .iter()
        .find(|i| i.locations.iter().any(|l| l.file == "empty.xml"))
        .expect("warning repair item for empty.xml");
    assert_eq!(warning_item.locations[0].file, "empty.xml");
    assert_eq!(warning_item.locations[0].role, "JUNIT");
    assert_eq!(warning_item.locations[0].editability, "generated");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn req_0135_req_0138_uncovered_transitive_parent_points_at_child_chain_and_keeps_def_owner_change()
{
    let dir = temp_workspace("transitive_parent");
    write_file(
        &dir,
        "tracewerk.toml",
        r#"gate_mode = "advisory"
[[sources]]
name = "reqs"
kind = "markdown"
root = "."
include = ["reqs.md"]
"#,
    );
    write_file(
        &dir,
        "reqs.md",
        r#"## TW:DEF:0EEC397DA7CB0D99 Grandparent requirement
attr.owner: platform-team
attr.last_change: 2026-12-20

## TW:DEF:1111111111111111 Middle parent requirement
attr.owner: api-team
attr.last_change: 2026-12-21
TW:REF:0EEC397DA7CB0D99

## TW:DEF:2222222222222222 Leaf child requirement
TW:REF:1111111111111111

## TW:DEF:3333333333333333 Deprecated child requirement
status: deprecated
rationale: Replaced by 2222222222222222
TW:REF:1111111111111111
"#,
    );
    let manifest = dir.join("tracewerk.toml");
    let repairs = query_repairs_workspace(&manifest, &RepairsQuery::default()).expect("repairs");

    let gp = repairs
        .items
        .iter()
        .find(|i| {
            i.category == "missing_evidence" && i.target_id.as_deref() == Some("0EEC397DA7CB0D99")
        })
        .expect("repair item for uncovered transitive grandparent");
    assert_eq!(
        gp.missing_role, None,
        "transitive parent must not report missing direct VER role"
    );
    assert!(
        !gp.cause.contains("Missing VER evidence"),
        "transitive parent cause must not claim missing direct VER evidence: {}",
        gp.cause
    );
    assert!(
        gp.cause.contains("1111111111111111") && gp.cause.contains("2222222222222222"),
        "grandparent cause should point at uncovered child chain: {}",
        gp.cause
    );
    assert!(
        !gp.cause.contains("3333333333333333"),
        "deprecated child should be excluded from uncovered child chain: {}",
        gp.cause
    );
    assert!(
        !gp.steps.iter().any(|s| s.contains("Add a matching VER")),
        "transitive parent steps must not ask for direct VER token: {:?}",
        gp.steps
    );
    assert!(
        gp.steps
            .iter()
            .any(|s| s.contains("1111111111111111") || s.contains("2222222222222222")),
        "grandparent steps should point at uncovered child: {:?}",
        gp.steps
    );
    assert_eq!(gp.owner.as_deref(), Some("platform-team"));
    assert_eq!(gp.last_change.as_deref(), Some("2026-12-20"));
    assert_eq!(gp.locations.len(), 1);
    assert_eq!(gp.locations[0].role, "DEF");
    assert_eq!(gp.locations[0].owner.as_deref(), Some("platform-team"));
    assert_eq!(gp.locations[0].last_change.as_deref(), Some("2026-12-20"));

    let mid = repairs
        .items
        .iter()
        .find(|i| {
            i.category == "missing_evidence" && i.target_id.as_deref() == Some("1111111111111111")
        })
        .expect("repair item for uncovered transitive middle parent");
    assert_eq!(mid.missing_role, None);
    assert!(
        mid.cause.contains("2222222222222222"),
        "middle parent cause should name uncovered child: {}",
        mid.cause
    );
    assert_eq!(mid.locations[0].owner.as_deref(), Some("api-team"));
    assert_eq!(mid.locations[0].last_change.as_deref(), Some("2026-12-21"));

    let leaf = repairs
        .items
        .iter()
        .find(|i| {
            i.category == "missing_evidence" && i.target_id.as_deref() == Some("2222222222222222")
        })
        .expect("repair item for uncovered leaf child");
    assert_eq!(leaf.missing_role.as_deref(), Some("VER"));
    let _ = fs::remove_dir_all(&dir);
}
