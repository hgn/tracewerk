use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use super::*;

fn northline_manifest() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/northline/workspace/tracewerk.toml")
}

fn small_startup_manifest() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace/tracewerk.toml")
}

fn copy_dir_all(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let ty = entry.file_type().unwrap();
        let target = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_all(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
fn req_0117_northline_first_dashboard_has_cli_counts_and_zero_tree_drilldown_violation_or_detail_rows()
 {
    let mut model = ViewModel::open(&northline_manifest());
    assert_eq!(model.error(), None);

    let dashboard = model.dashboard().expect("dashboard");
    let sankey = model.sankey_flow().expect("sankey");
    let summary = model.summary().expect("summary");

    assert_eq!(dashboard.total, 5000);
    assert_eq!(dashboard.total, summary.total);
    assert_eq!(dashboard.covered, summary.covered);
    assert_eq!(dashboard.uncovered, summary.uncovered);
    assert_eq!(sankey.total, summary.total);
    assert!(model.dashboard_shown());

    let metrics = model.metrics();
    assert_eq!(metrics.workspace_scans, 1);
    assert_eq!(metrics.index_builds, 1);
    assert_eq!(metrics.tree_rows_built, 0);
    assert_eq!(metrics.tree_traversals, 0);
    assert_eq!(metrics.drilldown_rows_built, 0);
    assert_eq!(metrics.violation_rows_built, 0);
    assert_eq!(metrics.detail_builds, 0);

    let target_id = model.requirements()[0].id.clone();
    model.select(&target_id);
    let graph = model.graph().expect("graph");
    let inspector = model.inspector().expect("inspector");
    assert_eq!(graph.center, target_id);
    assert_eq!(inspector.id, target_id);
    assert!(model.metrics().detail_builds > 0);
}

#[test]
fn req_0118_virtualized_tree_scroll_builds_only_viewport_plus_overscan_and_covers_all_5000_ids() {
    let mut model = ViewModel::open(&northline_manifest());
    assert_eq!(model.error(), None);
    model.start_task(DashboardTask::ExploreRequirements);
    model.set_tree_viewport_rows(24);

    let total = model.visible_row_count();
    assert!(total >= 5000);

    let mut seen_ids = HashSet::new();
    let mut offset = 0;
    loop {
        model.set_tree_scroll_offset(offset);
        let expected_range = model.viewport_row_range();
        let before = model.metrics().tree_rows_built;
        let rows = model.viewport_rows();
        let built = model.metrics().tree_rows_built - before;

        assert_eq!(rows.len(), expected_range.len());
        assert!(
            built <= expected_range.len(),
            "built {built} rows for range {:?}",
            expected_range
        );
        assert!(built <= 100, "built {built} rows (> 100 limit)");

        for row in &rows {
            seen_ids.insert(row.id.clone());
        }

        if expected_range.end >= total {
            break;
        }
        offset = (offset + 24).min(total.saturating_sub(1));
    }

    for req in model.requirements() {
        assert!(
            seen_ids.contains(&req.id),
            "missing {} from virtualized scroll traversal",
            req.id
        );
    }

    let first_id = model.requirements()[0].id.clone();
    let last_id = model.requirements().last().unwrap().id.clone();
    model.select(&first_id);
    model.set_search(&last_id);
    let search_rows = model.viewport_rows();
    assert!(search_rows.iter().any(|r| r.id == last_id));
    model.select(&last_id);
    assert_eq!(model.selected_id(), Some(last_id.as_str()));
    assert_eq!(model.inspector().unwrap().id, last_id);
    model.back();
    assert_eq!(model.selected_id(), Some(first_id.as_str()));
}

#[test]
fn req_0121_redraws_scroll_selection_hover_and_navigation_reuse_caches() {
    let mut model = ViewModel::open(&northline_manifest());
    assert_eq!(model.error(), None);
    let _ = model.dashboard();
    let _ = model.sankey_flow();
    model.start_task(DashboardTask::ExploreRequirements);
    model.set_tree_viewport_rows(24);
    let _ = model.viewport_rows();

    model.reset_metrics();

    for step in 0..10 {
        let _ = model.dashboard();
        let _ = model.sankey_flow();
        model.set_tree_scroll_offset(step * 10);
        let _ = model.viewport_rows();
    }
    let after_redraws = model.metrics();
    assert_eq!(after_redraws.index_builds, 0);
    assert_eq!(after_redraws.tree_traversals, 0);
    assert_eq!(after_redraws.category_scans, 0);
    assert_eq!(after_redraws.sankey_calculations, 0);

    let first_id = model.viewport_rows()[0].id.clone();
    model.select(&first_id);
    model.set_hovered_tree_row(Some(first_id.clone()));
    assert_eq!(model.metrics().tree_traversals, 0);

    for i in 0..100 {
        let req_id = model.requirements()[i % 50].id.clone();
        model.select(&req_id);
        if i % 5 == 0 {
            model.back();
        }
    }
    assert_eq!(model.metrics().workspace_scans, 0);

    let traversals_before = model.metrics().tree_traversals;
    let root_id = model.root_ids()[0].to_string();
    model.collapse(&root_id);
    let _ = model.visible_row_count();
    model.expand(&root_id);
    let _ = model.visible_row_count();
    model.set_search("REQ");
    let _ = model.visible_row_count();
    assert_eq!(model.metrics().tree_traversals, traversals_before + 3);
    assert_eq!(model.metrics().index_builds, 0);
}

#[test]
fn req_0121_reload_after_external_edit_rebuilds_index_and_caches() {
    let tmp = tempfile::tempdir().unwrap();
    let src_ws = small_startup_manifest().parent().unwrap().to_path_buf();
    let dst_ws = tmp.path().join("workspace");
    copy_dir_all(&src_ws, &dst_ws);
    let manifest = dst_ws.join("tracewerk.toml");

    let mut model = ViewModel::open(&manifest);
    assert_eq!(model.error(), None);
    let _ = model.dashboard();
    let _ = model.sankey_flow();
    let _ = model.visible_row_count();

    let scans_before = model.metrics().workspace_scans;
    let indexes_before = model.metrics().index_builds;

    let req_file = model
        .requirements()
        .iter()
        .find(|r| r.title == "Print a pickup label")
        .unwrap()
        .file
        .clone();
    let req_md = dst_ws.join(req_file);
    let original = fs::read_to_string(&req_md).unwrap();
    let updated = original.replace("Print a pickup label", "Print an updated pickup label");
    assert_ne!(original, updated);
    fs::write(&req_md, updated).unwrap();

    model.reload();
    assert_eq!(model.error(), None);
    assert_eq!(model.metrics().workspace_scans, scans_before + 1);
    assert_eq!(model.metrics().index_builds, indexes_before + 1);

    let _ = model.dashboard();
    let _ = model.sankey_flow();
    let rows = model.viewport_rows();
    assert!(
        rows.iter()
            .any(|r| r.title == "Print an updated pickup label")
    );
}
