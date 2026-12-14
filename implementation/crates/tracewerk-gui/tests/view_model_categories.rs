//! Headless GUI model tests for REQ-0132: category tree, filters, 10/25 paging,
//! Trace -> Back -> Reload restoration, and Market Bell refinement fallback.

use std::path::PathBuf;

use tracewerk_core::{CategoryQuery, query_categories_workspace};
use tracewerk_gui::model::{ActiveView, BrowseMode, ViewModel, WorkMode};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap()
}

fn northline_manifest() -> PathBuf {
    repo_root().join("tests/scenarios/northline/workspace/tracewerk.toml")
}

fn market_bell_manifest() -> PathBuf {
    repo_root().join("tests/scenarios/small-startup-minimal/workspace/tracewerk.toml")
}

#[test]
fn req_0132_northline_category_tree_filters_paging_trace_back_and_reload() {
    let manifest = northline_manifest();
    let mut model = ViewModel::open(&manifest);
    assert_eq!(model.error(), None);
    assert!(model.has_categories());
    assert_eq!(model.browse_mode(), BrowseMode::Categories);

    let branches = model.category_branches();
    assert_eq!(branches.len(), 7);
    assert!(!model.is_category_expanded("scheduling"));
    assert!(!model.is_category_expanded("scheduling:dispatch"));

    model.expand_category("scheduling");
    assert!(model.is_category_expanded("scheduling"));
    model.expand_category("scheduling:dispatch");
    assert!(model.is_category_expanded("scheduling:dispatch"));
    model.expand_category("scheduling:dispatch:river-terminal");
    assert!(model.is_category_expanded("scheduling:dispatch:river-terminal"));

    model.select_category(Some("scheduling:dispatch"));
    model.set_category_include_descendants(true);
    model.set_category_search("OPS");
    model.set_category_health_filter(Some("verified"));
    model.set_category_kind_filter(Some("REQ"));

    for page_size in [10usize, 25usize] {
        model.set_category_table_page_size(page_size);
        model.set_category_table_page(1);
        let view = model.category_view();
        let expected = query_categories_workspace(
            &manifest,
            &CategoryQuery {
                group: Some("scheduling:dispatch".to_string()),
                descendants: true,
                search: Some("OPS".to_string()),
                health: Some("verified".to_string()),
                kind: Some("REQ".to_string()),
                page: Some(1),
                page_size: Some(page_size),
            },
        )
        .unwrap();
        assert_eq!(view.rows.len(), expected.rows.len());
        assert_eq!(view, expected);
    }

    // Select a row with a parent or child, follow Trace, then Back and Reload.
    model.select_category(Some("scheduling:dispatch:river-terminal"));
    model.set_category_include_descendants(false);
    model.set_category_search("");
    model.set_category_health_filter(None);
    model.set_category_kind_filter(None);
    model.set_category_table_page_size(10);
    model.set_category_table_page(2);

    let page2 = model.category_view();
    assert_eq!(page2.rows.len(), 10);

    let traceable_id = page2
        .rows
        .iter()
        .find_map(|row| {
            model.select(&row.id);
            let req = model.selected_requirement()?;
            req.parent_ids
                .first()
                .or_else(|| req.child_ids.first())
                .map(|target| (row.id.clone(), target.clone()))
        })
        .expect("expected a traceable requirement on page 2");

    model.select(&traceable_id.0);
    assert_eq!(model.selected_id(), Some(traceable_id.0.as_str()));

    model.follow(&traceable_id.1);
    assert_eq!(model.selected_id(), Some(traceable_id.1.as_str()));

    model.back();
    assert_eq!(model.selected_id(), Some(traceable_id.0.as_str()));
    assert_eq!(
        model.selected_category(),
        Some("scheduling:dispatch:river-terminal")
    );
    assert!(!model.category_include_descendants());
    assert_eq!(model.category_table_page(), 2);
    assert_eq!(model.category_table_page_size(), 10);

    model.reload();
    assert_eq!(model.selected_id(), Some(traceable_id.0.as_str()));
    assert_eq!(
        model.selected_category(),
        Some("scheduling:dispatch:river-terminal")
    );
    assert_eq!(model.category_table_page(), 2);
    assert_eq!(model.category_table_page_size(), 10);
}

#[test]
fn req_0132_market_bell_shows_refinement_view_with_zero_category_controls() {
    let manifest = market_bell_manifest();
    let mut model = ViewModel::open(&manifest);
    assert_eq!(model.error(), None);
    assert!(!model.has_categories());
    assert_eq!(model.browse_mode(), BrowseMode::Refinements);
    assert!(model.category_branches().is_empty());

    model.set_browse_mode(BrowseMode::Categories);
    assert_eq!(model.browse_mode(), BrowseMode::Refinements);

    let view = model.category_view();
    let expected = query_categories_workspace(
        &manifest,
        &CategoryQuery {
            page: Some(1),
            page_size: Some(25),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(view, expected);
}

#[test]
fn req_0132_active_filters_and_trace_selected_restore_across_back_and_reload() {
    let manifest = northline_manifest();
    let mut model = ViewModel::open(&manifest);
    assert_eq!(model.error(), None);
    assert!(model.has_categories());

    model.select_category(Some("scheduling:dispatch:river-terminal"));
    model.set_category_search("OPS-003013");
    model.set_category_health_filter(Some("verified"));
    model.set_category_kind_filter(Some("REQ"));
    model.set_category_table_page_size(10);
    model.set_category_table_page(1);

    // Full navigation tree stays intact even when category_view() is scoped/filtered.
    assert_eq!(model.category_branches().len(), 7);
    let view = model.category_view();
    assert_eq!(view.total_rows, 1);
    assert_eq!(view.rows.len(), 1);
    let target_id = view.rows[0].id.clone();

    model.select(&target_id);
    assert_eq!(model.selected_id(), Some(target_id.as_str()));

    model.trace_selected();
    assert_eq!(model.selected_id(), Some(target_id.as_str()));
    assert_eq!(model.browse_mode(), BrowseMode::Refinements);
    assert!(model.can_back());

    model.back();
    assert_eq!(model.browse_mode(), BrowseMode::Categories);
    assert_eq!(model.selected_id(), Some(target_id.as_str()));
    assert_eq!(
        model.selected_category(),
        Some("scheduling:dispatch:river-terminal")
    );
    assert_eq!(model.category_search(), "OPS-003013");
    assert_eq!(model.category_health_filter(), Some("verified"));
    assert_eq!(model.category_kind_filter(), Some("REQ"));
    assert_eq!(model.category_table_page(), 1);
    assert_eq!(model.category_table_page_size(), 10);

    model.reload();
    assert_eq!(model.browse_mode(), BrowseMode::Categories);
    assert_eq!(model.selected_id(), Some(target_id.as_str()));
    assert_eq!(
        model.selected_category(),
        Some("scheduling:dispatch:river-terminal")
    );
    assert_eq!(model.category_search(), "OPS-003013");
    assert_eq!(model.category_health_filter(), Some("verified"));
    assert_eq!(model.category_kind_filter(), Some("REQ"));
    assert_eq!(model.category_table_page(), 1);
    assert_eq!(model.category_table_page_size(), 10);
}

#[test]
fn req_0128_req_0131_northline_open_specify_mode_and_jump_ops_3013_without_panic() {
    let manifest = northline_manifest();
    let mut model = ViewModel::open(&manifest);
    assert_eq!(model.error(), None);
    assert_eq!(model.active_view(), ActiveView::Dashboard);

    assert!(model.open_work_mode(WorkMode::Specify));
    assert_eq!(model.active_view(), ActiveView::Tree);
    assert!(!model.category_branches().is_empty());
    assert!(!model.category_view().rows.is_empty());

    assert!(model.open_global_jump());
    model.set_global_jump_query("OPS-003013");
    let jump_matches = model.global_jump_results();
    assert!(
        !jump_matches.is_empty(),
        "expected OPS-003013 global jump match"
    );
    let match_id = jump_matches[0].id.clone();
    assert!(model.activate_global_jump_match(&match_id));

    assert_eq!(model.selected_id(), Some(match_id.as_str()));
    assert!(!model.category_view().rows.is_empty());
}
