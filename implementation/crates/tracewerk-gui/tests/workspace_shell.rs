use std::path::PathBuf;

use tracewerk_gui::model::{
    ActiveView, AppCommand, OverviewHealthCard, Shortcut, ViewModel, WorkMode,
};

fn northline_manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join("tests/scenarios/northline/workspace/tracewerk.toml")
}

#[test]
fn req_0128_six_modes_open_named_main_views_by_pointer_and_shortcuts_and_back_restores_state() {
    let mut model = ViewModel::open(&northline_manifest());
    assert_eq!(model.active_view(), ActiveView::Dashboard);

    // Set selection, filter, and page in Specify mode first so Back can restore them
    assert!(model.open_work_mode(WorkMode::Specify));
    model.select_category(Some("scheduling:dispatch:river-terminal"));
    model.set_category_health_filter(Some("verified"));
    model.set_category_table_page(2);
    model.select("002072C6FE034A0E");

    let expected = [
        (
            WorkMode::Specify,
            Shortcut::Ctrl1,
            ActiveView::Tree,
            "Requirements by category",
        ),
        (
            WorkMode::Trace,
            Shortcut::Ctrl2,
            ActiveView::Trace,
            "Layered trace",
        ),
        (
            WorkMode::Repair,
            Shortcut::Ctrl3,
            ActiveView::Repair,
            "Repair queue",
        ),
        (
            WorkMode::Change,
            Shortcut::Ctrl4,
            ActiveView::Revision,
            "Revision and impact",
        ),
        (
            WorkMode::Release,
            Shortcut::Ctrl5,
            ActiveView::Release,
            "Coverage matrix",
        ),
        (
            WorkMode::Setup,
            Shortcut::Ctrl6,
            ActiveView::Setup,
            "Source configuration and diagnostics",
        ),
    ];

    for (mode, shortcut, view, name) in expected {
        assert!(model.open_work_mode(mode));
        assert_eq!(model.active_work_mode(), Some(mode));
        assert_eq!(model.active_view(), view);
        assert_eq!(model.main_view_name(), name);

        assert!(model.handle_shortcut(shortcut));
        assert_eq!(model.active_work_mode(), Some(mode));
        assert_eq!(model.active_view(), view);
        assert_eq!(model.main_view_name(), name);
    }

    // Back through all mode transitions restores Specify selection, filters, and page
    while model.active_work_mode() != Some(WorkMode::Specify) && model.can_back() {
        model.back();
    }
    assert_eq!(model.active_work_mode(), Some(WorkMode::Specify));
    assert_eq!(model.selected_id(), Some("002072C6FE034A0E"));
    assert_eq!(
        model.selected_category(),
        Some("scheduling:dispatch:river-terminal")
    );
    assert_eq!(model.category_health_filter(), Some("verified"));
    assert_eq!(model.category_table_page(), 2);
}

#[test]
fn req_0128_dashboard_controls_open_modes_and_app_logo_returns_to_dashboard() {
    let mut model = ViewModel::open(&northline_manifest());
    assert_eq!(model.active_view(), ActiveView::Dashboard);

    for mode in WorkMode::ALL {
        assert!(model.dispatch(AppCommand::OpenMode(mode)));
        assert_eq!(model.active_work_mode(), Some(mode));
        assert_ne!(model.active_view(), ActiveView::Dashboard);

        model.click_app_logo();
        assert_eq!(model.active_view(), ActiveView::Dashboard);
        assert_eq!(model.active_work_mode(), None);
    }
}

#[test]
fn req_0129_overview_cards_flow_bands_queue_items_and_active_context_open_matching_scope_or_id() {
    let mut model = ViewModel::open(&northline_manifest());
    let overview = model.workspace_overview().expect("northline overview");

    for card in [
        OverviewHealthCard::Coverage,
        OverviewHealthCard::FailedTests,
        OverviewHealthCard::SkippedTests,
        OverviewHealthCard::StructuralFindings,
    ] {
        model.click_app_logo();
        assert!(model.open_overview_health_card(card));
        assert_ne!(model.active_view(), ActiveView::Dashboard);
    }

    for band in &overview.flow.bands {
        model.click_app_logo();
        assert!(model.open_overview_flow_band(&band.key));
        assert_ne!(model.active_view(), ActiveView::Dashboard);
    }

    let first_priority = overview
        .priority_queue
        .first()
        .expect("northline has priority items");
    model.click_app_logo();
    assert!(model.open_overview_priority_item(&first_priority.id));
    assert_eq!(model.selected_id(), Some(first_priority.id.as_str()));

    let active_ctx = overview.active_context.as_ref().expect("active context");
    model.click_app_logo();
    assert!(model.open_overview_active_context());
    assert_eq!(model.selected_id(), Some(active_ctx.id.as_str()));
}

#[test]
fn req_0129_ctrl_k_global_jump_finds_by_id_ops_code_title_and_category_path() {
    let mut model = ViewModel::open(&northline_manifest());

    assert!(model.handle_shortcut(Shortcut::CtrlK));
    assert!(model.global_jump_open());

    model.set_global_jump_query("002072C6FE034A0E");
    let by_id = model.global_jump_results();
    assert!(!by_id.is_empty());
    assert_eq!(by_id[0].id, "002072C6FE034A0E");

    model.set_global_jump_query("OPS-003013");
    let by_ops = model.global_jump_results();
    assert!(!by_ops.is_empty());
    assert_eq!(by_ops[0].id, by_id[0].id);

    model.set_global_jump_query("Schedule order dispatch at the river terminal");
    let by_title = model.global_jump_results();
    assert!(by_title.iter().any(|m| m.id == "002072C6FE034A0E"));

    model.set_global_jump_query("scheduling:dispatch:river-terminal");
    let by_group = model.global_jump_results();
    assert!(by_group.iter().any(|m| m.id == "002072C6FE034A0E"));

    assert!(model.activate_global_jump_match("002072C6FE034A0E"));
    assert!(!model.global_jump_open());
    assert_eq!(model.selected_id(), Some("002072C6FE034A0E"));
}

#[test]
fn req_0128_ctrl_n_opens_new_id_from_each_mode() {
    let mut model = ViewModel::open(&northline_manifest());

    assert!(model.handle_shortcut(Shortcut::CtrlN));
    assert_eq!(model.active_view(), ActiveView::NewId);

    for mode in WorkMode::ALL {
        model.confirm_discard_draft();
        assert!(model.open_work_mode(mode));
        assert!(model.handle_shortcut(Shortcut::CtrlN));
        assert_eq!(
            model.active_view(),
            ActiveView::NewId,
            "Ctrl+N must open New ID from {mode:?}"
        );
    }
}

#[test]
fn req_0128_req_0129_findings_card_routes_to_structural_findings_and_new_id_keeps_context() {
    let mut model = ViewModel::open(&northline_manifest());
    let ov = model.workspace_overview().expect("overview");
    assert!(model.open_overview_health_card(OverviewHealthCard::StructuralFindings));
    assert_eq!(model.active_work_mode(), Some(WorkMode::Repair));
    assert_eq!(model.repair_category_filter(), Some("structural_finding"));
    let repairs = model
        .repair_queue(None, tracewerk_core::RepairGroupBy::CauseCategory)
        .expect("repairs");
    assert_eq!(repairs.total_items, ov.findings.total);
    assert!(
        repairs
            .items
            .iter()
            .all(|item| item.category == "structural_finding")
    );
    model.back();
    assert_eq!(model.repair_category_filter(), None);

    // Select OPS-003013, open Trace, press Ctrl+N, verify context is retained on draft_form().
    model.select("002072C6FE034A0E");
    assert!(model.open_work_mode(WorkMode::Trace));
    assert!(
        model
            .layered_trace(
                tracewerk_core::TraceDepth::Two,
                tracewerk_core::TraceDirection::Both
            )
            .is_some()
    );
    assert!(model.handle_shortcut(Shortcut::CtrlN));
    let draft = model.draft_form().expect("draft form");
    assert_eq!(draft.context_id.as_deref(), Some("002072C6FE034A0E"));
    assert_eq!(
        draft.context_group.as_deref(),
        Some("scheduling:dispatch:river-terminal")
    );
    assert!(!draft.context_parent_ids.is_empty());

    // Esc closes Ctrl+K global jump palette.
    model.confirm_discard_draft();
    assert!(model.handle_shortcut(Shortcut::CtrlK));
    assert!(model.global_jump_open());
    assert!(model.handle_shortcut(Shortcut::Esc));
    assert!(!model.global_jump_open());
}

#[test]
fn req_0129_req_0141_health_cards_and_flow_bands_open_exact_core_scoped_results() {
    let mut model = ViewModel::open(&northline_manifest());
    let ov = model.workspace_overview().expect("overview");

    // 1. Coverage card -> Specify mode with uncovered filter and selected uncovered requirement in scope
    assert!(model.open_overview_health_card(OverviewHealthCard::Coverage));
    assert_eq!(model.active_work_mode(), Some(WorkMode::Specify));
    assert_eq!(model.category_health_filter(), Some("uncovered"));
    let selected_uncovered = model
        .selected_id()
        .expect("uncovered selection")
        .to_string();
    let uncovered_view = model.category_view();
    assert_eq!(uncovered_view.total_rows, ov.coverage.uncovered);
    assert!(
        uncovered_view
            .rows
            .iter()
            .any(|row| row.id == selected_uncovered),
        "selected uncovered requirement must appear inside the scoped category table"
    );
    model.back();

    // 2. FailedTests card -> Repair mode with "failed" category scoped in core
    assert!(model.open_overview_health_card(OverviewHealthCard::FailedTests));
    assert_eq!(model.active_work_mode(), Some(WorkMode::Repair));
    assert_eq!(model.repair_category_filter(), Some("failed"));
    let failed_repairs = model
        .repair_queue(None, tracewerk_core::RepairGroupBy::CauseCategory)
        .expect("failed repairs");
    assert_eq!(failed_repairs.total_items, ov.testcases.failed);
    assert!(failed_repairs.items.iter().all(|i| i.category == "failed"));
    model.back();

    // 3. SkippedTests card -> Repair mode with "skipped" category scoped in core
    assert!(model.open_overview_health_card(OverviewHealthCard::SkippedTests));
    assert_eq!(model.active_work_mode(), Some(WorkMode::Repair));
    assert_eq!(model.repair_category_filter(), Some("skipped"));
    let skipped_repairs = model
        .repair_queue(None, tracewerk_core::RepairGroupBy::CauseCategory)
        .expect("skipped repairs");
    assert_eq!(skipped_repairs.total_items, ov.testcases.skipped);
    assert!(
        skipped_repairs
            .items
            .iter()
            .all(|i| i.category == "skipped")
    );
    model.back();

    // 4. StructuralFindings card -> Repair mode with "structural_finding" category scoped in core
    assert!(model.open_overview_health_card(OverviewHealthCard::StructuralFindings));
    assert_eq!(model.active_work_mode(), Some(WorkMode::Repair));
    assert_eq!(model.repair_category_filter(), Some("structural_finding"));
    let finding_repairs = model
        .repair_queue(None, tracewerk_core::RepairGroupBy::CauseCategory)
        .expect("finding repairs");
    assert_eq!(finding_repairs.total_items, ov.findings.total);
    assert!(
        finding_repairs
            .items
            .iter()
            .all(|i| i.category == "structural_finding")
    );
    model.back();

    // 5. All six flow bands -> matching target mode, health/repair filter, and sample ID
    assert_eq!(ov.flow.bands.len(), 6);
    for band in &ov.flow.bands {
        assert!(model.open_overview_flow_band(&band.key));
        let expected_mode = WorkMode::from_key(&band.target_mode).expect("valid target mode");
        assert_eq!(model.active_work_mode(), Some(expected_mode));
        assert_eq!(
            model.category_health_filter(),
            band.health_filter.as_deref()
        );
        if band.key == "junit_failed" {
            assert_eq!(model.repair_category_filter(), Some("failed"));
            let failed_band_repairs = model
                .repair_queue(None, tracewerk_core::RepairGroupBy::CauseCategory)
                .expect("failed band repairs");
            assert_eq!(failed_band_repairs.total_items, ov.testcases.failed);
        }
        if let Some(sample) = &band.sample_id {
            assert_eq!(model.selected_id(), Some(sample.as_str()));
        }
        model.back();
    }
}

#[test]
fn req_0128_status_scope_label_tracks_mode_and_scope_across_navigation_and_back() {
    let mut model = ViewModel::open(&northline_manifest());
    assert!(model.status_scope_label().contains("Dashboard"));

    assert!(model.open_overview_health_card(OverviewHealthCard::FailedTests));
    let repair_label = model.status_scope_label();
    assert!(repair_label.contains("Verify & Repair"));
    assert!(repair_label.contains("failed"));

    model.back();
    assert!(model.status_scope_label().contains("Dashboard"));

    assert!(model.open_work_mode(WorkMode::Trace));
    model.select("002072C6FE034A0E");
    let trace_label = model.status_scope_label();
    assert!(trace_label.contains("Trace & Link"));
    assert!(trace_label.contains("002072C6FE034A0E"));

    model.click_app_logo();
    assert!(model.status_scope_label().contains("Dashboard"));
}

#[test]
fn req_0128_setup_view_exposes_configured_sources_and_include_rules() {
    let mut model = ViewModel::open(&northline_manifest());
    assert!(model.handle_shortcut(Shortcut::Ctrl6));
    assert_eq!(model.active_work_mode(), Some(WorkMode::Setup));

    let sources = model.setup_sources();
    assert!(!sources.is_empty());
    let junit = sources
        .iter()
        .find(|s| s.kind == "junit")
        .expect("northline configures a junit source");
    assert!(
        junit.include.iter().any(|inc| inc == "results.xml"),
        "junit source must expose its results.xml include rule"
    );
}

#[test]
fn req_0128_setup_view_preserves_configured_sources_on_scan_error() {
    let dir = std::env::temp_dir().join(format!("tracewerk-gui-scan-err-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let manifest_path = dir.join("tracewerk.toml");
    std::fs::write(
        &manifest_path,
        r#"
schema_version = 1

[[sources]]
name = "reqs"
kind = "markdown"
root = "missing-docs"
include = ["**/*.md"]
"#,
    )
    .expect("write manifest");

    let mut model = ViewModel::open(&manifest_path);
    assert!(
        model.report().is_none(),
        "scan error must not produce a report"
    );
    assert!(
        !model.diagnostics().is_empty(),
        "scan error must record diagnostics"
    );
    assert!(model.handle_shortcut(Shortcut::Ctrl6));
    assert_eq!(model.active_work_mode(), Some(WorkMode::Setup));

    let sources = model.setup_sources();
    assert_eq!(
        sources.len(),
        1,
        "configured sources must remain visible on scan error"
    );
    assert_eq!(sources[0].name, "reqs");
    assert_eq!(sources[0].kind, "markdown");
    assert_eq!(sources[0].root, "missing-docs");

    let _ = std::fs::remove_dir_all(&dir);
}
