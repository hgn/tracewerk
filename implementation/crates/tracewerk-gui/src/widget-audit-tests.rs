//! REQ-0116: source inspection for native gpui-kit widget imports and zero extra toolkit crates.

use std::fs;
use std::path::Path;

#[test]
fn native_gpui_kit_widgets_imported_and_zero_extra_toolkits() {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let src_dir = crate_dir.join("src");
    let mut combined = String::new();
    for entry in fs::read_dir(&src_dir).expect("read src dir") {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "rs")
            && !path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.ends_with("-tests.rs"))
        {
            combined.push_str(&fs::read_to_string(&path).expect("read rs file"));
            combined.push('\n');
        }
    }

    assert!(
        combined.contains("gpui_kit::component::TitleBar")
            && combined.contains("gpui_kit::component::status_bar::StatusBar")
            && combined.contains("gpui_kit::component::toolbar::")
            && combined.contains("Toolbar")
            && combined.contains("gpui_kit::component::menu::")
            && combined.contains("DropdownMenu"),
        "window/toolbar must import TitleBar, StatusBar, Toolbar, and DropdownMenu from gpui_kit::component"
    );
    assert!(
        combined.contains("gpui_kit::component::setting::") && combined.contains("Settings"),
        "settings view must import Settings from gpui_kit::component::setting"
    );
    assert!(
        combined.contains("gpui_kit::component::chart::SankeyChart"),
        "overview must import SankeyChart from gpui_kit::component::chart"
    );

    let cargo_toml = fs::read_to_string(crate_dir.join("Cargo.toml")).expect("read Cargo.toml");
    for forbidden in [
        "egui", "iced", "slint", "tauri", "gtk", "druid", "fltk", "dioxus",
    ] {
        assert!(
            !cargo_toml.contains(forbidden),
            "Cargo.toml must not depend on extra GUI toolkit crate {forbidden}"
        );
    }
}

#[test]
fn req_0155_command_bar_places_file_after_logo_without_overflow_menu() {
    let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let toolbar_src = fs::read_to_string(src_dir.join("toolbar.rs")).expect("read toolbar.rs");
    let window_src = fs::read_to_string(src_dir.join("window.rs")).expect("read window.rs");

    assert!(
        !toolbar_src.contains("\"overflow-menu\""),
        "command bar must not render an overflow-menu button"
    );

    let brand_start = toolbar_src
        .find("fn brand(")
        .expect("toolbar.rs must define brand()");
    let brand_end = toolbar_src[brand_start..]
        .find("fn toolbar_button(")
        .map(|offset| brand_start + offset)
        .expect("brand() boundary");
    let brand_body = &toolbar_src[brand_start..brand_end];
    assert!(
        !brand_body.contains("\"Tracewerk\""),
        "brand() must not render \"Tracewerk\" text between the app logo and File"
    );

    let brand_pos = toolbar_src
        .find("Self::brand(")
        .expect("command_bar must render Self::brand");
    let file_pos = toolbar_src
        .find("\"menu-file\"")
        .expect("command_bar must render menu-file");
    let edit_pos = toolbar_src
        .find("\"menu-edit\"")
        .expect("command_bar must render menu-edit");
    let help_pos = toolbar_src
        .find("\"menu-help\"")
        .expect("command_bar must render menu-help");
    assert!(
        brand_pos < file_pos && file_pos < edit_pos && edit_pos < help_pos,
        "command bar must order logo, File, Edit, Help"
    );

    assert!(
        window_src.contains("TitleBar::window_options()")
            && window_src.contains("titlebar.title = Some(\"Tracewerk\".into())"),
        "window.rs must set the Tracewerk window title on TitleBar::window_options()"
    );
}

#[test]
fn req_0126_overview_uses_scaled_spacing_and_rail_tokens() {
    let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let overview_src = fs::read_to_string(src_dir.join("overview.rs")).expect("read overview.rs");

    assert!(
        !overview_src.contains("size(\"space-"),
        "overview.rs must use size_for(\"space-...\", scale) instead of unscaled size(\"space-...\")"
    );
    assert!(
        !overview_src.contains("size(\"rail-width\")"),
        "overview.rs must use size_for(\"rail-width\", scale) instead of unscaled size(\"rail-width\")"
    );
}

#[test]
fn req_0061_repeated_requirement_rows_have_distinct_interactive_ids() {
    use super::ViewModel;

    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest =
        crate_dir.join("../../../tests/scenarios/small-startup-showcase/workspace/tracewerk.toml");
    let model = ViewModel::open(&manifest);
    let rows = model.visible_rows();
    let repeated_id = "0EE2959AD1099232";
    let parents: Vec<_> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row.id == repeated_id)
        .map(|(index, row)| {
            rows[..index]
                .iter()
                .rfind(|parent| parent.depth < row.depth)
                .expect("visible parent")
                .title
                .as_str()
        })
        .collect();
    assert_eq!(
        parents,
        ["Keep customers informed", "Prepare paid orders for pickup"]
    );

    let explorer_src =
        fs::read_to_string(crate_dir.join("src/explorer.rs")).expect("read explorer");
    assert!(
        !explorer_src.contains(r#"format!("row-{}", row.id)"#),
        "both visible rows for {repeated_id} use the same GPUI element identity"
    );
}

#[test]
fn req_0068_copy_error_banner_rendered_in_inspector_and_draft_view() {
    let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let inspector_src = fs::read_to_string(src_dir.join("inspector.rs")).expect("read inspector");
    let draft_view_src =
        fs::read_to_string(src_dir.join("draft-view.rs")).expect("read draft-view");
    assert!(
        inspector_src.contains("copy_error_banner(\"inspector-copy-retry\""),
        "inspector.rs must render the copy error banner and Retry button"
    );
    assert!(
        draft_view_src.contains("copy_error_banner(\"draft-copy-retry\""),
        "draft-view.rs must render the copy error banner and Retry button"
    );
}
