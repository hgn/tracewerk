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
