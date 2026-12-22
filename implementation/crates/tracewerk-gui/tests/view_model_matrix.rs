use std::path::PathBuf;

use tracewerk_core::{MatrixOrder, MatrixQuery, query_matrix_workspace, render_matrix_csv};
use tracewerk_gui::model::{Clipboard, ViewModel, WorkMode};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .expect("repo root")
}

fn northline_manifest() -> PathBuf {
    repo_root().join("tests/scenarios/northline/workspace/tracewerk.toml")
}

#[derive(Default)]
struct RecordingClipboard {
    copied: Vec<String>,
}

impl Clipboard for RecordingClipboard {
    fn write(&mut self, text: &str) -> Result<(), String> {
        self.copied.push(text.to_string());
        Ok(())
    }
}

#[test]
fn req_0140_expand_group_filter_gaps_and_inspect_ops_000100_failed_junit_cell() {
    let manifest = northline_manifest();
    let mut model = ViewModel::open(&manifest);
    assert_eq!(model.error(), None);
    assert!(model.open_work_mode(WorkMode::Release));

    model.expand_matrix_group("records");
    model.expand_matrix_group("records:delivery");
    model.set_matrix_group(Some("records:delivery".to_string()), true);
    model.set_matrix_gaps_only(true);

    let gaps_view = model.coverage_matrix_view().expect("gaps matrix view");
    assert!(
        gaps_view
            .groups
            .iter()
            .any(|g| g.path == "records:delivery" && g.expanded),
        "records:delivery group should be expanded"
    );
    assert!(
        gaps_view.rows.iter().all(|r| r.has_gap),
        "all visible rows in gaps_only should have an evidence gap"
    );
    assert!(
        !gaps_view.rows.iter().any(|r| r.id == "6E6981A35D3D9E56"),
        "OPS-000100 has complete direct links and must not appear in gaps_only"
    );

    model.set_matrix_gaps_only(false);
    model.set_matrix_failed_only(true);

    let view = model.coverage_matrix_view().expect("matrix view");
    assert!(
        view.rows.iter().all(|r| r.junit_run.state == "failed"),
        "all visible rows in failed_only should have failed JUnit runs"
    );

    assert!(model.open_matrix_cell("6E6981A35D3D9E56", "junit_run"));
    let view = model
        .coverage_matrix_view()
        .expect("matrix view with drawer");
    let drawer = view.drawer.as_ref().expect("evidence drawer open");
    assert_eq!(drawer.id, "6E6981A35D3D9E56");
    assert_eq!(drawer.column, "junit_run");
    assert_eq!(
        drawer.cell.message.as_deref(),
        Some("Shipment missed the dispatch window")
    );
    assert!(
        drawer
            .cell
            .locations
            .iter()
            .any(|l| l.editability == "generated" && l.file.ends_with(".xml"))
    );
    assert!(
        drawer
            .cell
            .locations
            .iter()
            .any(|l| l.editability == "editable" && l.file == "tests/test_dispatch.py")
    );
    assert_eq!(drawer.arch.state, "present");
    assert_eq!(drawer.impl_cell.state, "present");
    assert_eq!(drawer.ver_link.state, "present");

    let mut clipboard = RecordingClipboard::default();
    let citation = model
        .copy_matrix_citation(&mut clipboard)
        .expect("copied citation");
    assert_eq!(
        clipboard.copied.last().map(String::as_str),
        Some(citation.as_str())
    );
    assert!(citation.contains("6E6981A35D3D9E56"));
}

#[test]
fn req_0140_matrix_drawer_opens_repair_and_trace_on_same_id() {
    let manifest = northline_manifest();
    let mut model = ViewModel::open(&manifest);
    assert!(model.open_work_mode(WorkMode::Release));
    model.set_matrix_group(Some("records:delivery".to_string()), true);
    assert!(model.open_matrix_cell("6E6981A35D3D9E56", "junit_run"));

    assert!(model.open_repair_from_matrix_drawer());
    assert_eq!(model.active_work_mode(), Some(WorkMode::Repair));
    assert_eq!(model.selected_id(), Some("6E6981A35D3D9E56"));

    assert!(model.can_back());
    model.back();
    assert_eq!(model.active_work_mode(), Some(WorkMode::Release));
    let view = model.coverage_matrix_view().expect("restored matrix view");
    assert_eq!(view.group_filter.as_deref(), Some("records:delivery"));
    assert_eq!(
        view.drawer.as_ref().map(|d| d.id.as_str()),
        Some("6E6981A35D3D9E56")
    );

    assert!(model.open_trace_from_matrix_drawer());
    assert_eq!(model.active_work_mode(), Some(WorkMode::Trace));
    assert_eq!(model.selected_id(), Some("6E6981A35D3D9E56"));
}

#[test]
fn req_0140_req_0141_gui_matrix_csv_export_and_core_parity() {
    let manifest = northline_manifest();
    let mut model = ViewModel::open(&manifest);
    assert!(model.open_work_mode(WorkMode::Release));
    model.set_matrix_group(Some("records:delivery".to_string()), true);
    model.set_matrix_order(MatrixOrder::GapsFirst);
    assert!(model.set_matrix_columns(vec!["arch".to_string(), "junit_run".to_string()]));
    model.set_matrix_page_size(25);
    model.set_matrix_page(1);

    let view = model.coverage_matrix_view().expect("matrix view");
    let csv = model.export_matrix_csv().expect("matrix csv");

    let core_res = query_matrix_workspace(
        &manifest,
        &MatrixQuery {
            group: Some("records:delivery".to_string()),
            descendants: true,
            order: MatrixOrder::GapsFirst,
            columns: Some(vec!["arch".to_string(), "junit_run".to_string()]),
            page: Some(1),
            page_size: Some(25),
            ..Default::default()
        },
    )
    .expect("core matrix");

    assert_eq!(view.scoped_count, core_res.scoped_count);
    assert_eq!(view.column_totals, core_res.column_totals);
    let all_columns = query_matrix_workspace(
        &manifest,
        &MatrixQuery {
            group: Some("records:delivery".to_string()),
            descendants: true,
            ..Default::default()
        },
    )
    .expect("core matrix, all columns");
    assert_eq!(
        view.header_totals, all_columns.column_totals,
        "header KPIs must not depend on hidden table columns"
    );
    assert_eq!(view.category_rollups, core_res.category_rollups);
    assert_eq!(view.rows, core_res.rows);

    let unpaged_core = query_matrix_workspace(
        &manifest,
        &MatrixQuery {
            group: Some("records:delivery".to_string()),
            descendants: true,
            order: MatrixOrder::GapsFirst,
            columns: Some(vec!["arch".to_string(), "junit_run".to_string()]),
            ..Default::default()
        },
    )
    .expect("unpaged core matrix");
    assert_eq!(csv, render_matrix_csv(&unpaged_core));
}

#[test]
fn req_0140_matrix_drawer_opens_repair_on_matching_repair_item_and_trace_on_same_id() {
    let manifest = northline_manifest();
    let mut model = ViewModel::open(&manifest);
    assert!(model.open_work_mode(WorkMode::Release));
    model.set_matrix_group(Some("records:delivery".to_string()), true);
    assert!(model.open_matrix_cell("6E6981A35D3D9E56", "junit_run"));

    // Even if a stale repair search filter was set, opening Repair from the drawer
    // must select the matching RepairItem for the drawer's requirement ID.
    model.set_repair_search(Some("nonexistent_filter_token"));
    assert!(model.open_repair_from_matrix_drawer());
    assert_eq!(model.active_work_mode(), Some(WorkMode::Repair));
    assert_eq!(model.selected_id(), Some("6E6981A35D3D9E56"));
    let repair_view = model.repair_queue_view().expect("repair queue view");
    let selected_item = repair_view
        .selected_item()
        .expect("matching repair item must be selected");
    assert_eq!(selected_item.target_id.as_deref(), Some("6E6981A35D3D9E56"));

    assert!(model.can_back());
    model.back();
    assert_eq!(model.active_work_mode(), Some(WorkMode::Release));

    assert!(model.open_trace_from_matrix_drawer());
    assert_eq!(model.active_work_mode(), Some(WorkMode::Trace));
    assert_eq!(model.selected_id(), Some("6E6981A35D3D9E56"));
    let trace_view = model.layered_trace_view().expect("layered trace view");
    assert_eq!(
        trace_view.focused_card_id.as_deref(),
        Some("6E6981A35D3D9E56")
    );
}

#[test]
fn req_0140_req_0141_gui_matrix_csv_exports_all_scoped_rows_across_pages() {
    let manifest = northline_manifest();
    let mut model = ViewModel::open(&manifest);
    assert!(model.open_work_mode(WorkMode::Release));
    model.set_matrix_group(Some("records:delivery".to_string()), true);
    model.set_matrix_order(MatrixOrder::Id);
    assert!(model.set_matrix_columns(vec!["arch".to_string(), "junit_run".to_string()]));
    model.set_matrix_page_size(5);
    model.set_matrix_page(1);

    let view = model.coverage_matrix_view().expect("matrix view");
    assert!(view.scoped_count > 5, "expected >5 rows in scope");
    assert_eq!(view.rows.len(), 5, "visible page should have 5 rows");

    let csv = model.export_matrix_csv().expect("matrix csv");
    let unpaged_core = query_matrix_workspace(
        &manifest,
        &MatrixQuery {
            group: Some("records:delivery".to_string()),
            descendants: true,
            order: MatrixOrder::Id,
            columns: Some(vec!["arch".to_string(), "junit_run".to_string()]),
            ..Default::default()
        },
    )
    .expect("unpaged core matrix");

    assert_eq!(csv, render_matrix_csv(&unpaged_core));
    for row in &unpaged_core.rows {
        assert!(
            csv.lines()
                .skip(1)
                .any(|line| line.starts_with(&format!("{},", row.id))),
            "CSV must include scoped row {} even when paged",
            row.id
        );
    }
}

#[test]
fn req_0140_matrix_view_exposes_available_sites_for_selection_and_clearing() {
    let manifest = northline_manifest();
    let mut model = ViewModel::open(&manifest);
    assert!(model.open_work_mode(WorkMode::Release));

    let view = model.coverage_matrix_view().expect("matrix view");
    assert_eq!(
        view.available_sites,
        vec![
            "airport-hub".to_string(),
            "north-depot".to_string(),
            "river-terminal".to_string(),
            "west-warehouse".to_string(),
        ]
    );
    assert_eq!(view.site_filter, None);

    model.set_matrix_site(Some("river-terminal".to_string()));
    let scoped = model.coverage_matrix_view().expect("site-scoped view");
    assert_eq!(scoped.site_filter.as_deref(), Some("river-terminal"));
    assert_eq!(scoped.available_sites, view.available_sites);
    assert!(scoped.rows.iter().all(|r| {
        r.group
            .as_deref()
            .is_some_and(|g| g.split(':').any(|seg| seg == "river-terminal"))
    }));

    model.set_matrix_site(None);
    let cleared = model.coverage_matrix_view().expect("cleared site view");
    assert_eq!(cleared.site_filter, None);
    assert_eq!(cleared.scoped_count, view.scoped_count);
}

#[test]
fn expanded_leaf_group_lists_all_its_rows_beyond_the_current_page() {
    let manifest = northline_manifest();
    let mut model = ViewModel::open(&manifest);
    assert!(model.open_work_mode(WorkMode::Release));
    let leaf = "assurance:delivery-review:airport-hub";
    model.expand_matrix_group(leaf);

    let view = model.coverage_matrix_view().expect("matrix view");
    let group = view
        .groups
        .iter()
        .find(|g| g.path == leaf)
        .expect("leaf group");
    assert!(group.total > 0);
    assert_eq!(
        group.rows.len(),
        group.total,
        "an expanded leaf shows every row"
    );

    model.expand_matrix_group("Uncategorized");
    let view = model.coverage_matrix_view().expect("matrix view");
    let uncategorized = view
        .groups
        .iter()
        .find(|g| g.path == "Uncategorized")
        .expect("uncategorized group");
    assert_eq!(uncategorized.rows.len(), uncategorized.total);
}

#[test]
fn req_0140_expanded_ancestor_heading_stays_within_active_matrix_scope() {
    let dir = tempfile::TempDir::new().expect("temp dir");
    let manifest = dir.path().join("tracewerk.toml");
    std::fs::write(
        &manifest,
        r#"
coverage_threshold = 0.0
gate_mode = "advisory"

[[sources]]
name = "reqs"
kind = "markdown"
root = "docs"
include = ["*.md"]
"#,
    )
    .expect("write manifest");
    let docs = dir.path().join("docs");
    std::fs::create_dir_all(&docs).expect("create docs dir");
    std::fs::write(
        docs.join("requirements.md"),
        "\
# TW:DEF:A000000000000001 Parent delivery requirement
attr.group: delivery

# TW:DEF:A000000000000002 Airport delivery requirement
attr.group: delivery:airport
",
    )
    .expect("write requirements");

    let mut model = ViewModel::open(&manifest);
    assert_eq!(model.error(), None);
    assert!(model.open_work_mode(WorkMode::Release));

    model.set_matrix_group(Some("delivery:airport".to_string()), true);
    model.expand_matrix_group("delivery");
    model.expand_matrix_group("delivery:airport");

    let view = model.coverage_matrix_view().expect("matrix view");
    assert_eq!(view.scoped_count, 1);

    let parent = view
        .groups
        .iter()
        .find(|g| g.path == "delivery")
        .expect("ancestor delivery heading");
    assert!(parent.expanded);
    assert!(
        parent.rows.is_empty(),
        "expanding ancestor 'delivery' while scoped to 'delivery:airport' must not show direct parent rows, got: {:?}",
        parent.rows.iter().map(|r| &r.id).collect::<Vec<_>>()
    );

    let child = view
        .groups
        .iter()
        .find(|g| g.path == "delivery:airport")
        .expect("scoped delivery:airport heading");
    assert!(child.expanded);
    assert_eq!(
        child.rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
        vec!["A000000000000002"]
    );
}
