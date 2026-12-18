//! REQ-0049: exactly two bundled UI font families.
use crate::common;

use std::fs;

use tracewerk_gui::fonts::*;

#[test]
fn exactly_two_families_with_embedded_bytes() {
    assert_eq!(FONT_FAMILIES, ["Inter", "JetBrains Mono"]);
    for font in embedded_fonts() {
        assert!(font.len() > 10_000);
    }
}

#[test]
fn roles_map_to_the_right_family() {
    assert_eq!(family_for(TextRole::Ui), "Inter");
    for role in [TextRole::Id, TextRole::Path, TextRole::Hash] {
        assert_eq!(family_for(role), "JetBrains Mono");
    }
}

#[test]
fn os_font_only_for_a_glyph_in_neither_family() {
    assert!(!fallback_allowed(true, true));
    assert!(!fallback_allowed(true, false));
    assert!(!fallback_allowed(false, true));
    assert!(fallback_allowed(false, false));
}

#[test]
fn source_names_no_system_font() {
    let src = common::crate_dir().join("src");
    for entry in fs::read_dir(src).unwrap() {
        let path = entry.unwrap().path();
        let text = fs::read_to_string(&path).unwrap();
        for name in [
            "Arial",
            "Helvetica",
            "Segoe",
            "San Francisco",
            "SF Pro",
            "Roboto",
            "DejaVu",
            "Noto",
            "system-ui",
            ".SystemUIFont",
            "Menlo",
            "Consolas",
        ] {
            assert!(!text.contains(name), "{path:?} names system font {name}");
        }
    }
}
