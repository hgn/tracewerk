//! Unit tests for `window.rs` layout and scroll helpers.

use super::*;
use tracewerk_gui::layout::compute_layout;

#[test]
fn compact_layout_keeps_tree_reachable_when_requirement_selected() {
    let compact = compute_layout(1079.0, 800.0);
    assert!(!compact.panes.explorer);
    assert_eq!(
        center_content(ActiveView::Tree, compact.panes.explorer, true),
        CenterContent::ExplorerAboveGraph
    );
    assert_eq!(
        center_content(ActiveView::Tree, compact.panes.explorer, false),
        CenterContent::ExplorerOnly
    );

    let two_pane = compute_layout(1080.0, 800.0);
    assert!(two_pane.panes.explorer);
    assert_eq!(
        center_content(ActiveView::Tree, two_pane.panes.explorer, true),
        CenterContent::GraphOnly
    );
}

#[test]
fn explorer_not_rendered_on_dashboard() {
    for view in [
        ActiveView::NoWorkspace,
        ActiveView::Dashboard,
        ActiveView::FailedList,
    ] {
        assert!(!should_render_explorer(view, true));
        assert!(!should_render_explorer(view, false));
    }
    for view in [ActiveView::Tree, ActiveView::NewId, ActiveView::Revision] {
        assert!(should_render_explorer(view, true));
        assert!(!should_render_explorer(view, false));
    }
}

#[test]
fn first_visible_tree_row_reads_uniform_list_offset_without_child_bounds() {
    let handle = UniformListScrollHandle::new();
    assert_eq!(first_visible_tree_row(&handle, 50), None);

    let width = 300.0;
    let viewport_h = 200.0;
    let content_h = 1000.0;
    let scroll_y = -240.0;
    let zero = 0.0;
    {
        let mut state = handle.0.borrow_mut();
        state.last_item_size = Some(gpui::ItemSize {
            item: gpui::size(px(width), px(viewport_h)),
            contents: gpui::size(px(width), px(content_h)),
        });
        state
            .base_handle
            .set_offset(gpui::point(px(zero), px(scroll_y)));
        // GPUI's uniform_list leaves base_handle child_bounds empty, so logical_scroll_top().0 stays 0.
        assert_eq!(state.base_handle.logical_scroll_top().0, 0);
    }

    assert_eq!(first_visible_tree_row(&handle, 50), Some(12));
}

#[test]
fn req_0155_rendered_menu_order_places_file_immediately_after_app_logo() {
    use tracewerk_gui::model::{MenuId, WorkMode};
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace/tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    let sections = rendered_menu_sections(&model);
    let ids: Vec<_> = sections.iter().map(|section| section.id).collect();
    assert_eq!(
        ids,
        vec![MenuId::File, MenuId::Edit, MenuId::Help, MenuId::Tracewerk]
    );

    for theme in [
        tracewerk_gui::tokens::Theme::Light,
        tracewerk_gui::tokens::Theme::Dark,
    ] {
        model.set_theme(theme);
        assert!(model.open_work_mode(WorkMode::Trace));
        assert_eq!(model.workspace_view(), ActiveView::Trace);
        model.click_app_logo();
        assert_eq!(model.workspace_view(), ActiveView::Dashboard);
    }
}

#[test]
fn req_0156_window_app_icon_renders_approved_light_svg_rgba_pixels() {
    let icon = window_app_icon().expect("window_app_icon should render");
    assert_eq!(icon.dimensions(), (512, 512));

    let bg = icon.get_pixel(256, 20).0;
    assert_eq!(bg, [0xf3, 0xf5, 0xfa, 0xff]);

    let pixels: Vec<[u8; 4]> = icon.pixels().map(|p| p.0).collect();
    for expected in [
        [0x5d, 0x6a, 0x8c, 0xff],
        [0x8b, 0x5c, 0xf6, 0xff],
        [0x2f, 0x80, 0xed, 0xff],
        [0x14, 0xa8, 0xb8, 0xff],
        [0xff, 0xff, 0xff, 0xff],
    ] {
        assert!(
            pixels.contains(&expected),
            "window icon missing expected RGBA color {expected:?}"
        );
    }
}

#[test]
fn req_0126_theme_font_size_matches_token_body_size_after_init() {
    let mut theme = gpui_kit::component::Theme::default();
    for scale in [tokens::DisplayScale::Standard, tokens::DisplayScale::Uhd4k] {
        apply_theme_font_size_to_theme(&mut theme, scale);
        assert_eq!(
            theme.font_size,
            px(tokens::length_for("body", scale).expect("body token exists"))
        );
    }
}

#[test]
fn req_0125_req_0128_shell_views_build_and_render_smoke() {
    use tracewerk_gui::model::WorkMode;
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace/tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    assert_eq!(model.workspace_view(), ActiveView::Dashboard);
    for mode in WorkMode::ALL {
        assert!(model.open_work_mode(mode));
        assert_eq!(model.active_work_mode(), Some(mode));
    }
    model.click_app_logo();
    assert_eq!(model.workspace_view(), ActiveView::Dashboard);
}

#[test]
fn req_0125_status_bar_summary_formats_metrics_and_repair_position() {
    use tracewerk_gui::model::WorkMode;
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace/tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    let metrics = toolbar::status_bar_metrics_text(&model);
    assert!(metrics.contains("reqs"), "expected reqs in {metrics}");
    assert!(
        metrics.contains("verified"),
        "expected verified in {metrics}"
    );
    assert!(metrics.contains("failed"), "expected failed in {metrics}");
    assert!(metrics.contains("skipped"), "expected skipped in {metrics}");
    assert!(
        metrics.contains("violations"),
        "expected violations in {metrics}"
    );
    assert!(metrics.contains("Synced "), "expected Synced in {metrics}");

    assert!(model.open_work_mode(WorkMode::Repair));
    let center = toolbar::status_bar_center_text(&model);
    assert!(
        center
            .as_deref()
            .is_some_and(|s| s.starts_with("Repair queue: item ") && s.contains(" of ")),
        "expected repair queue position, got {center:?}"
    );
}

#[test]
fn req_0155_command_bar_menus_order_file_edit_help_and_keep_settings_reachable() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace/tracewerk.toml");
    let model = ViewModel::open(&manifest);
    let sections = toolbar::command_bar_menu_sections(&model);
    let labels: Vec<_> = sections.iter().map(|s| s.label).collect();
    assert_eq!(labels, vec!["File", "Edit", "Help"]);

    let file_items: Vec<_> = sections[0].items.iter().map(|item| item.id).collect();
    for expected in [
        MenuItemId::OpenWorkspace,
        MenuItemId::Reload,
        MenuItemId::CloseWorkspace,
        MenuItemId::Settings,
        MenuItemId::Quit,
    ] {
        assert!(
            file_items.contains(&expected),
            "File command-bar menu missing {expected:?}: {file_items:?}"
        );
    }
}

#[test]
fn req_0155_req_0127_brand_logo_uses_16_and_24_px_without_brand_text() {
    let std_px = toolbar::brand_logo_px(tokens::DisplayScale::Standard);
    let uhd_px = toolbar::brand_logo_px(tokens::DisplayScale::Uhd4k);
    assert_eq!(std_px, 16.0);
    assert_eq!(uhd_px, 24.0);
    assert_eq!(
        icons::app_logo_path_for_size(std_px),
        icons::APP_LOGO_16_PATH
    );
    assert_eq!(icons::app_logo_path_for_size(uhd_px), icons::APP_LOGO_PATH);
}
