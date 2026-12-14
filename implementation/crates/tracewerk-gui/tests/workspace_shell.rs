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
