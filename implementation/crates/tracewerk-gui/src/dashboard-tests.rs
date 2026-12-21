use super::*;

use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

fn market_bell_manifest() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace/tracewerk.toml")
}

fn northline_manifest() -> PathBuf {
    let scenarios_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/scenarios");
    for entry in std::fs::read_dir(&scenarios_dir).expect("read scenarios dir") {
        let entry = entry.expect("dir entry");
        let manifest = entry.path().join("workspace/tracewerk.toml");
        if !manifest.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if name.contains("northline") {
            return manifest;
        }
        let reqs = entry.path().join("workspace/requirements.md");
        if reqs.is_file()
            && std::fs::read_to_string(&reqs)
                .map(|s| s.contains("OPS-000031"))
                .unwrap_or(false)
        {
            return manifest;
        }
    }
    panic!("Northline manifest not found under {:?}", scenarios_dir);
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

fn cli_category_ids(cli: &Value, cat: HealthCategory) -> BTreeSet<String> {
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

/// REQ-0079: Dashboard shows workspace health counts matching tracewerk-core / CLI JSON.
#[test]
fn dashboard_market_bell_and_northline_counts_match_cli_json() {
    let mb_model = ViewModel::open(&market_bell_manifest());
    assert_eq!(mb_model.error(), None);
    assert!(mb_model.dashboard_shown());
    let mb_dash = mb_model.dashboard().expect("market bell dashboard");
    assert_eq!(mb_dash.covered, 3);
    assert_eq!(mb_dash.total, 5);
    assert_eq!(mb_dash.uncovered, 2);
    assert_eq!(mb_dash.count(HealthCategory::Covered), 3);
    assert_eq!(mb_dash.count(HealthCategory::Uncovered), 2);
    assert_eq!(mb_dash.count(HealthCategory::Unverified), 1);
    assert_eq!(mb_dash.count(HealthCategory::Skipped), 1);

    let nl_manifest = northline_manifest();
    let cli = cli_report(&nl_manifest);
    let nl_model = ViewModel::open(&nl_manifest);
    assert_eq!(nl_model.error(), None);
    assert!(nl_model.dashboard_shown());
    let nl_dash = nl_model.dashboard().expect("northline dashboard");

    let summary = &cli["summary"];
    assert_eq!(nl_dash.total, summary["total"].as_u64().unwrap() as usize);
    assert_eq!(
        nl_dash.covered,
        summary["covered"].as_u64().unwrap() as usize
    );
    assert_eq!(
        nl_dash.uncovered,
        summary["uncovered"].as_u64().unwrap() as usize
    );
    assert!(
        (nl_dash.coverage_percent - summary["coverage_percent"].as_f64().unwrap()).abs() < 1e-9
    );

    for cat in HealthCategory::ALL {
        let expected_count = cli_category_ids(&cli, cat).len();
        assert_eq!(
            nl_dash.count(cat),
            expected_count,
            "count mismatch for {:?}",
            cat
        );
    }
}

/// REQ-0080: Drilldown by each of the 8 categories matches CLI JSON IDs and selects across views.
#[test]
fn category_drilldown_northline_ids_selection_and_zero_count() {
    let nl_manifest = northline_manifest();
    let cli = cli_report(&nl_manifest);
    let mut model = ViewModel::open(&nl_manifest);
    assert_eq!(model.error(), None);
    let dash = model.dashboard().expect("dashboard");

    let mut saw_zero_category = false;
    for cat in HealthCategory::ALL {
        let expected_ids = cli_category_ids(&cli, cat);
        let drilldown = model.open_category(cat).expect("drilldown");
        assert_eq!(drilldown.category, cat);
        assert_eq!(drilldown.count, dash.count(cat));
        assert_eq!(drilldown.count, expected_ids.len());
        let mut actual_ids: BTreeSet<String> =
            drilldown.items.iter().map(|i| i.id.clone()).collect();
        let mut has_next = drilldown.page.has_next;
        while has_next {
            let next_dd = model.category_next_page().expect("next page");
            actual_ids.extend(next_dd.items.iter().map(|i| i.id.clone()));
            has_next = next_dd.page.has_next;
        }
        assert_eq!(actual_ids, expected_ids, "IDs mismatch for {:?}", cat);
        let drilldown = model.open_category(cat).expect("drilldown page 1");

        if drilldown.count == 0 {
            saw_zero_category = true;
            assert!(drilldown.items.is_empty());
            assert!(
                drilldown
                    .empty_message
                    .is_some_and(|msg| !msg.trim().is_empty())
            );
            assert_eq!(model.error(), None);
        } else {
            let first_id = drilldown.items[0].id.clone();
            model.select_from_category(&first_id);
            assert_eq!(model.selected_id(), Some(first_id.as_str()));
            let row_idx = model.selected_row_index().expect("selected row in tree");
            assert_eq!(model.visible_rows()[row_idx].id, first_id);
            assert_eq!(model.graph().expect("graph").center, first_id);
            assert_eq!(model.inspector().expect("inspector").id, first_id);
            model.show_dashboard();
        }
    }

    // Also verify 0-count category on Market Bell (e.g. Failed is 0).
    let mut mb = ViewModel::open(&market_bell_manifest());
    let empty_dd = mb.open_category(HealthCategory::Failed).expect("failed dd");
    assert_eq!(empty_dd.count, 0);
    assert!(empty_dd.items.is_empty());
    assert!(
        empty_dd
            .empty_message
            .is_some_and(|msg| !msg.trim().is_empty())
    );
    assert_eq!(mb.error(), None);
    assert!(saw_zero_category || empty_dd.count == 0);
}

/// REQ-0081: No-workspace state shows message, Open enabled, no categories, Ctrl+R is a no-op.
#[test]
fn no_workspace_state_open_and_ctrl_r_noop() {
    let mut model = ViewModel::open_from_args(&[]);
    assert_eq!(model.workspace_state(), WorkspaceState::NoWorkspace);
    assert_eq!(model.no_workspace_message(), Some("No workspace open"));
    assert!(model.can_open());
    assert!(!model.can_reload());
    assert!(model.dashboard().is_none());
    assert!(model.open_category(HealthCategory::Covered).is_none());

    model.handle_ctrl_r();
    model.reload();
    assert_eq!(model.workspace_state(), WorkspaceState::NoWorkspace);
    assert!(model.dashboard().is_none());

    model.open_path(&market_bell_manifest());
    assert_eq!(model.workspace_state(), WorkspaceState::Ready);
    assert_eq!(model.no_workspace_message(), None);
    assert!(model.can_reload());
    let dash = model.dashboard().expect("dashboard after open");
    assert_eq!(dash.total, 5);
}

/// REQ-0084: Search, follow, back expands collapsed parents and reveals row without unnecessary scroll.
#[test]
fn northline_search_follow_back_expands_parents_and_reveals_row() {
    let mut model = ViewModel::open(&northline_manifest());
    assert_eq!(model.error(), None);
    model.set_tree_viewport_rows(8);

    // Search for OPS-000031 and select it.
    model.set_search("OPS-000031");
    let matches = model.visible_rows();
    assert_eq!(matches.len(), 1);
    let ops31_id = matches[0].id.clone();
    model.select(&ops31_id);
    assert_eq!(model.selected_id(), Some(ops31_id.as_str()));

    let ops06_id = model
        .selected_requirement()
        .expect("selected OPS-000031")
        .parent_ids[0]
        .clone();
    assert!(
        model
            .requirements()
            .iter()
            .find(|r| r.id == ops06_id)
            .expect("OPS-000006")
            .title
            .contains("OPS-000006")
    );

    // Collapse all transitive ancestors of OPS-000006.
    let mut queue = model
        .requirements()
        .iter()
        .find(|r| r.id == ops06_id)
        .unwrap()
        .parent_ids
        .clone();
    let mut visited = BTreeSet::new();
    while let Some(anc) = queue.pop() {
        if !visited.insert(anc.clone()) {
            continue;
        }
        model.collapse(&anc);
        if let Some(r) = model.requirements().iter().find(|r| r.id == anc) {
            queue.extend(r.parent_ids.iter().cloned());
        }
    }

    // Follow OPS-000006 in graph: clears search, expands parents, reveals OPS-000006.
    model.follow(&ops06_id);
    assert_eq!(model.search(), "");
    assert_eq!(model.selected_id(), Some(ops06_id.as_str()));
    assert!(model.is_selected_row_in_view());
    let row_idx = model.selected_row_index().expect("OPS-000006 visible");
    assert_eq!(model.visible_rows()[row_idx].id, ops06_id);
    for anc in &visited {
        assert!(
            !model.is_collapsed(anc),
            "ancestor {anc} should be expanded"
        );
    }

    // Back restores OPS-000031, its search text, and a visible row.
    model.back();
    assert_eq!(model.selected_id(), Some(ops31_id.as_str()));
    assert_eq!(model.search(), "OPS-000031");
    assert!(model.is_selected_row_in_view());

    // Selecting a row already in view causes 0 scroll offset change.
    model.set_search("");
    let vp = model.tree_viewport_rows();
    let offset_before = model.tree_scroll_offset();
    let rows = model.visible_rows();
    let in_view_idx = (offset_before + 1).min(offset_before + vp - 1);
    let in_view_id = rows[in_view_idx].id.clone();
    model.select(&in_view_id);
    assert_eq!(model.tree_scroll_offset(), offset_before);
}

/// REQ-0084: Selecting a requirement from a dashboard category clears an active search that hides it.
#[test]
fn select_from_category_clears_hiding_search_and_reveals_row() {
    let mut model = ViewModel::open(&northline_manifest());
    assert_eq!(model.error(), None);
    model.set_tree_viewport_rows(8);

    model.set_search("OPS-000031");
    let matches = model.visible_rows();
    assert_eq!(matches.len(), 1);
    assert!(matches[0].title.contains("OPS-000031"));
    let ops31_id = matches[0].id.clone();

    model.show_dashboard();
    let drilldown = model
        .open_category(HealthCategory::Covered)
        .expect("covered drilldown");
    let target_id = drilldown
        .items
        .iter()
        .find(|item| item.id != ops31_id)
        .map(|item| item.id.clone())
        .expect("another requirement should be in Covered category");
    assert_ne!(target_id, ops31_id);

    model.select_from_category(&target_id);
    assert_eq!(model.search(), "");
    assert_eq!(model.selected_id(), Some(target_id.as_str()));
    let row_idx = model
        .selected_row_index()
        .expect("selected row should be visible in tree");
    assert_eq!(model.visible_rows()[row_idx].id, target_id);
    assert!(model.is_selected_row_in_view());
}
