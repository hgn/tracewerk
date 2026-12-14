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
