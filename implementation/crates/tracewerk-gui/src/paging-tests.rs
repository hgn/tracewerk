use super::*;

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use tempfile::TempDir;

fn market_bell_manifest() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace/tracewerk.toml")
}

fn northline_manifest() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/northline/workspace/tracewerk.toml")
}

fn cli_report(manifest: &Path) -> Value {
    let implementation = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let built = Command::new(env!("CARGO"))
        .args(["build", "-q", "-p", "tracewerk-cli"])
        .current_dir(&implementation)
        .status()
        .expect("build tracewerk-cli");
    assert!(built.success(), "tracewerk-cli build failed");
    let target = std::env::var("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| implementation.join("target"));
    let output = Command::new(target.join("debug/tracewerk"))
        .args(["check", "--format", "json", "--manifest"])
        .arg(manifest)
        .output()
        .expect("run tracewerk check");
    assert!(
        !output.stdout.is_empty(),
        "CLI produced empty stdout; stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("CLI prints JSON")
}

fn cli_category_ids_in_order(cli: &Value, cat: HealthCategory) -> Vec<String> {
    let reqs = cli["requirements"].as_array().expect("requirements array");
    reqs.iter()
        .filter(|r| match cat {
            HealthCategory::Covered => r["covered"].as_bool().unwrap_or(false),
            HealthCategory::Uncovered => {
                !r["covered"].as_bool().unwrap_or(false)
                    && r["status"].as_str() != Some("deprecated")
            }
            HealthCategory::Failed => r["verification_state"].as_str() == Some("failed"),
            HealthCategory::Unverified => r["verification_state"].as_str() == Some("unverified"),
            HealthCategory::Skipped => r["verification_state"].as_str() == Some("skipped"),
            HealthCategory::StaticOnly => r["verification_state"].as_str() == Some("static_only"),
            HealthCategory::Waived => r["verification_state"].as_str() == Some("waived"),
            HealthCategory::Deprecated => r["verification_state"].as_str() == Some("deprecated"),
        })
        .map(|r| r["id"].as_str().unwrap().to_string())
        .collect()
}

fn write_violation_workspace(
    dir: &Path,
    unresolved_count: usize,
    deprecated_count: usize,
) -> PathBuf {
    let manifest = dir.join("tracewerk.toml");
    let reqs_dir = dir.join("requirements");
    let src_dir = dir.join("src");
    std::fs::create_dir_all(&reqs_dir).expect("create requirements dir");
    std::fs::create_dir_all(&src_dir).expect("create src dir");

    std::fs::write(
        &manifest,
        r#"coverage_threshold = 0.0
gate_mode = "advisory"

[[sources]]
name = "reqs"
kind = "markdown"
root = "requirements"
include = ["reqs.md"]

[[sources]]
name = "src"
kind = "text"
root = "src"
include = ["refs.py"]
"#,
    )
    .expect("write tracewerk.toml");

    let mut reqs_md =
        String::from("# Requirements\n\n## TW:DEF:1000000000000001 Active requirement\n");
    for i in 1..=deprecated_count {
        reqs_md.push_str(&format!(
            "\n## TW:DEF:20000000000000{i:02} Deprecated requirement {i}\nstatus: deprecated\nrationale: Superseded\n"
        ));
    }
    std::fs::write(reqs_dir.join("reqs.md"), reqs_md).expect("write reqs.md");

    let mut refs_py = String::from("# TW:IMPL:1000000000000001\n");
    for i in 1..=deprecated_count {
        refs_py.push_str(&format!("# TW:REF:20000000000000{i:02}\n"));
    }
    for i in 1..=unresolved_count {
        refs_py.push_str(&format!("# TW:REF:99990000000000{i:02}\n"));
    }
    std::fs::write(src_dir.join("refs.py"), refs_py).expect("write refs.py");

    manifest
}

fn hash_tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir)
            .expect("read dir")
            .map(|e| e.expect("dir entry"))
            .collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let path = entry.path();
            if path.is_dir() {
                walk(base, &path, out);
            } else {
                let bytes = std::fs::read(&path).expect("read file");
                let digest = Sha256::digest(&bytes).to_vec();
                let rel = path.strip_prefix(base).expect("strip prefix").to_path_buf();
                out.insert(rel, digest);
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

/// REQ-0119: Northline 4760 Covered results page with 50-row bounds, range labels, and navigation.
#[test]
fn req_0119_northline_covered_paging_ranges_and_navigation() {
    let mut model = ViewModel::open(&northline_manifest());
    assert_eq!(model.error(), None);

    let page1 = model
        .open_category(HealthCategory::Covered)
        .expect("covered drilldown");
    assert_eq!(page1.count, 4760);
    assert_eq!(page1.items.len(), 50);
    assert_eq!(page1.page.range_label(), "1-50 of 4760");
    assert!(!page1.page.has_prev);
    assert!(page1.page.has_next);

    let page2 = model.category_next_page().expect("page 2");
    assert_eq!(page2.count, 4760);
    assert_eq!(page2.items.len(), 50);
    assert_eq!(page2.page.range_label(), "51-100 of 4760");
    assert!(page2.page.has_prev);
    assert!(page2.page.has_next);
    assert_ne!(page1.items, page2.items);

    let restored = model.category_prev_page().expect("restored page 1");
    assert_eq!(restored.page.range_label(), "1-50 of 4760");
    assert_eq!(restored.items, page1.items);

    let page_count = model.category_page_count();
    assert_eq!(page_count, 96);
    let last = model.set_category_page(page_count - 1).expect("last page");
    assert_eq!(last.page.range_label(), "4751-4760 of 4760");
    assert_eq!(last.items.len(), 10);
    assert!(last.page.has_prev);
    assert!(!last.page.has_next);

    let mut mb = ViewModel::open(&market_bell_manifest());
    let empty = mb.open_category(HealthCategory::Failed).expect("empty dd");
    assert_eq!(empty.count, 0);
    assert!(empty.items.is_empty());
    assert_eq!(empty.page.range_label(), "0 of 0");
    assert!(!empty.page.has_prev);
    assert!(!empty.page.has_next);
}

/// REQ-0119: Joining all pages of every category and a >50 violation list matches CLI order exactly.
#[test]
fn req_0119_all_categories_and_large_violation_list_join_to_exact_cli_order() {
    let nl_manifest = northline_manifest();
    let nl_cli = cli_report(&nl_manifest);
    let mut nl_model = ViewModel::open(&nl_manifest);
    assert_eq!(nl_model.error(), None);

    for cat in HealthCategory::ALL {
        let expected_ids = cli_category_ids_in_order(&nl_cli, cat);
        let mut joined_ids = Vec::new();
        let before = nl_model.metrics().drilldown_rows_built;
        let first = nl_model.open_category(cat).expect("category drilldown");
        let after = nl_model.metrics().drilldown_rows_built;
        assert!(first.items.len() <= DRILLDOWN_PAGE_SIZE);
        assert!(after - before <= DRILLDOWN_PAGE_SIZE);
        assert_eq!(first.count, expected_ids.len());
        joined_ids.extend(first.items.iter().map(|i| i.id.clone()));

        let mut has_next = first.page.has_next;
        while has_next {
            let b = nl_model.metrics().drilldown_rows_built;
            let next = nl_model.category_next_page().expect("next category page");
            let a = nl_model.metrics().drilldown_rows_built;
            assert!(next.items.len() <= DRILLDOWN_PAGE_SIZE);
            assert!(a - b <= DRILLDOWN_PAGE_SIZE);
            joined_ids.extend(next.items.iter().map(|i| i.id.clone()));
            has_next = next.page.has_next;
        }
        assert_eq!(
            joined_ids, expected_ids,
            "joined pages did not match CLI order for {:?}",
            cat
        );
    }

    let temp = TempDir::new().expect("temp dir");
    let v_manifest = write_violation_workspace(temp.path(), 53, 2);
    let v_cli = cli_report(&v_manifest);
    let expected_violations: Vec<(String, String, u32, Option<String>, String)> =
        v_cli["violations"]
            .as_array()
            .expect("violations array")
            .iter()
            .map(|v| {
                (
                    v["code"].as_str().unwrap().to_string(),
                    v["file"].as_str().unwrap().to_string(),
                    v["line"].as_u64().unwrap() as u32,
                    v["target_id"].as_str().map(str::to_string),
                    v["message"].as_str().unwrap().to_string(),
                )
            })
            .collect();
    assert_eq!(expected_violations.len(), 55);

    let mut v_model = ViewModel::open(&v_manifest);
    assert_eq!(v_model.error(), None);
    assert_eq!(v_model.metrics().violation_rows_built, 0);

    v_model.open_violations();
    let mut joined_violations = Vec::new();
    let b0 = v_model.metrics().violation_rows_built;
    let first_vp = v_model.violation_page().expect("first violation page");
    let a0 = v_model.metrics().violation_rows_built;
    assert_eq!(first_vp.page.range_label(), "1-50 of 55");
    assert!(first_vp.items.len() <= DRILLDOWN_PAGE_SIZE);
    assert!(a0 - b0 <= DRILLDOWN_PAGE_SIZE);
    joined_violations.extend(first_vp.items.iter().map(|v| {
        (
            v.code.clone(),
            v.file.clone(),
            v.line,
            v.target_id.clone(),
            v.message.clone(),
        )
    }));

    let mut has_next = first_vp.page.has_next;
    while has_next {
        v_model.violations_next_page();
        let b = v_model.metrics().violation_rows_built;
        let vp = v_model.violation_page().expect("next violation page");
        let a = v_model.metrics().violation_rows_built;
        assert!(vp.items.len() <= DRILLDOWN_PAGE_SIZE);
        assert!(a - b <= DRILLDOWN_PAGE_SIZE);
        joined_violations.extend(vp.items.iter().map(|v| {
            (
                v.code.clone(),
                v.file.clone(),
                v.line,
                v.target_id.clone(),
                v.message.clone(),
            )
        }));
        has_next = vp.page.has_next;
    }
    assert_eq!(joined_violations, expected_violations);
}

/// REQ-0120: Step from reference 50 of 52 to 51 on page 2, fix via external edit + Reload -> 52,
/// and after fixing all -> 0 remaining with completion state.
#[test]
fn req_0120_step_across_page_boundary_reload_and_complete() {
    let temp = TempDir::new().expect("temp dir");
    let manifest = write_violation_workspace(temp.path(), 50, 2);
    let refs_path = temp.path().join("src/refs.py");

    let mut model = ViewModel::open(&manifest);
    assert_eq!(model.error(), None);
    assert_eq!(model.remaining_references_to_fix(), 52);

    model.open_violations();
    // Step to reference 50 of 52 (last item on page 1).
    let mut ref50 = None;
    for _ in 0..50 {
        ref50 = model.next_reference_to_fix();
    }
    let ref50 = ref50.expect("ref 50");
    assert_eq!(ref50.violation_index, 49);
    assert_eq!(ref50.page, 0);

    // One activation from 50 of 52 opens reference 51 on page 2.
    let ref51 = model.next_reference_to_fix().expect("ref 51");
    assert_eq!(ref51.violation_index, 50);
    assert_eq!(ref51.page, 1);
    assert_eq!(ref51.file, "src/refs.py");
    assert!(!ref51.target_id.is_empty());
    assert!(ref51.line > 0);
    let vp2 = model.violation_page().expect("page 2");
    assert_eq!(vp2.page.page, 1);
    assert_eq!(vp2.active_fix.as_ref(), Some(&ref51));
    assert!(!vp2.fix_complete);

    // Reload without fixing keeps ref 51 active.
    model.reload();
    assert_eq!(model.active_fix_reference(), Some(ref51.clone()));
    assert_eq!(model.remaining_references_to_fix(), 52);

    // External edit fixes reference 51; Reload offers reference 52 next.
    let content = std::fs::read_to_string(&refs_path).expect("read refs.py");
    let target51 = format!("# TW:REF:{}\n", ref51.target_id);
    assert!(content.contains(&target51));
    let updated = content.replacen(&target51, "# fixed ref 51\n", 1);
    std::fs::write(&refs_path, updated).expect("write refs.py");

    model.reload();
    assert_eq!(model.remaining_references_to_fix(), 51);
    let after_reload = model.active_fix_reference().expect("ref 52 offered next");
    assert_eq!(after_reload.target_id, "9999000000000050");
    assert_eq!(after_reload.file, "src/refs.py");

    // Wrap-around: one more next_reference_to_fix() from the last reference wraps to the first.
    let wrapped = model.next_reference_to_fix().expect("wrapped to first");
    assert_eq!(wrapped.violation_index, 0);

    // Fix all remaining references; Reload shows 0 remaining and completion state.
    std::fs::write(&refs_path, "# TW:IMPL:1000000000000001\n").expect("clear all refs");
    model.reload();
    assert_eq!(model.remaining_references_to_fix(), 0);
    assert_eq!(model.active_fix_reference(), None);
    let done_vp = model
        .violation_page()
        .expect("violation page after completion");
    assert_eq!(done_vp.fixable_count, 0);
    assert!(done_vp.fix_complete);
}

/// REQ-0120: Only external edits change workspace files.
#[test]
fn req_0120_paging_and_fix_stepping_leave_workspace_files_unchanged() {
    let temp = TempDir::new().expect("temp dir");
    let manifest = write_violation_workspace(temp.path(), 52, 2);
    let before = hash_tree(temp.path());

    let mut model = ViewModel::open(&manifest);
    assert_eq!(model.error(), None);
    let _ = model.open_category(HealthCategory::Covered);
    let _ = model.category_next_page();
    let _ = model.category_prev_page();
    model.open_violations();
    let _ = model.violation_page();
    model.violations_next_page();
    model.violations_prev_page();
    let _ = model.next_reference_to_fix();
    let _ = model.next_reference_to_fix();
    model.reload();

    let after = hash_tree(temp.path());
    assert_eq!(
        before, after,
        "GUI operations must not modify workspace files"
    );
}

/// REQ-0120: Deleting a fixed reference's line selects its shifted CLI successor even with a lower target ID.
#[test]
fn req_0120_reload_after_deleting_line_selects_shifted_successor_with_lower_target_id() {
    let temp = TempDir::new().expect("temp dir");
    let manifest = write_violation_workspace(temp.path(), 50, 2);
    let refs_path = temp.path().join("src/refs.py");
    let mut lines: Vec<String> = std::fs::read_to_string(&refs_path)
        .expect("read refs.py")
        .lines()
        .map(str::to_string)
        .collect();
    // Line 52 (0-based 51) -> 9999000000000049, Line 53 (0-based 52) -> 9999000000000048.
    lines[51] = "# TW:REF:9999000000000049".to_string();
    lines[52] = "# TW:REF:9999000000000048".to_string();
    std::fs::write(&refs_path, format!("{}\n", lines.join("\n"))).expect("write refs.py");

    let mut model = ViewModel::open(&manifest);
    assert_eq!(model.error(), None);
    model.open_violations();

    let mut ref51 = None;
    for _ in 0..51 {
        ref51 = model.next_reference_to_fix();
    }
    let ref51 = ref51.expect("ref 51");
    assert_eq!(ref51.target_id, "9999000000000049");
    assert_eq!(ref51.line, 52);

    // Delete line 52 so ref 52 shifts up to line 52 with a lower target_id.
    lines.remove(51);
    std::fs::write(&refs_path, format!("{}\n", lines.join("\n"))).expect("write refs.py");

    model.reload();
    assert_eq!(model.remaining_references_to_fix(), 51);
    let next = model.active_fix_reference().expect("shifted ref 52");
    assert_eq!(next.target_id, "9999000000000048");
    assert_eq!(next.line, 52);
    assert_eq!(next.page, 1);
}

/// REQ-0119: Desktop page actions update state without building rows; render builds <= 50 rows once.
#[test]
fn req_0119_desktop_page_actions_build_at_most_50_rows() {
    let mut model = ViewModel::open(&northline_manifest());
    assert_eq!(model.error(), None);

    let before_open = model.metrics().drilldown_rows_built;
    model.activate_category(HealthCategory::Covered);
    assert_eq!(
        model.metrics().drilldown_rows_built,
        before_open,
        "handler must not build rows before render"
    );
    let page1 = model.category_drilldown().expect("page 1");
    assert_eq!(page1.items.len(), 50);
    assert_eq!(model.metrics().drilldown_rows_built - before_open, 50);

    let before_next = model.metrics().drilldown_rows_built;
    model.step_category_next();
    assert_eq!(model.metrics().drilldown_rows_built, before_next);
    let page2 = model.category_drilldown().expect("page 2");
    assert_eq!(page2.items.len(), 50);
    assert_eq!(model.metrics().drilldown_rows_built - before_next, 50);

    let before_prev = model.metrics().drilldown_rows_built;
    model.step_category_prev();
    assert_eq!(model.metrics().drilldown_rows_built, before_prev);
    let restored = model.category_drilldown().expect("restored page 1");
    assert_eq!(restored.items, page1.items);
    assert_eq!(model.metrics().drilldown_rows_built - before_prev, 50);
}
