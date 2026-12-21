use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::*;

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn repo_root() -> PathBuf {
    crate_dir()
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .expect("repo root")
        .to_path_buf()
}

fn collect_src_files(dir: &Path, out: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(dir).expect("read src dir") {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            collect_src_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = fs::read_to_string(&path).expect("read rs file");
            out.push((path.display().to_string(), text));
        }
    }
}

#[test]
fn req_0108_single_icon_family_with_accessible_names_and_no_adhoc_images() {
    let raw = fs::read_to_string(repo_root().join("specs/design/baseline-3/tokens.json"))
        .expect("read baseline-3 tokens.json");
    let ext: Value = serde_json::from_str(&raw).expect("parse baseline-3 tokens.json");

    assert_eq!(ICON_FAMILY, ext["icons"]["set"].as_str().unwrap());
    assert_eq!(
        ICON_STROKE_PX,
        ext["icons"]["stroke"].as_f64().unwrap() as f32
    );
    assert_eq!(ICON_SIZE_TOKEN, ext["icons"]["size"].as_str().unwrap());
    assert_eq!(ICON_TARGET_TOKEN, ext["icons"]["target"].as_str().unwrap());

    assert!(!ALL_ICONS.is_empty());
    let mut families = BTreeSet::new();
    let mut accessible_names = BTreeSet::new();
    for icon in ALL_ICONS {
        families.insert(icon.family);
        assert!(
            !icon.lucide_id.trim().is_empty(),
            "icon {:?} missing lucide_id",
            icon.name
        );
        assert!(
            !icon.accessible_name.trim().is_empty(),
            "icon {:?} missing accessible_name (REQ-0101)",
            icon.name
        );
        assert!(
            accessible_names.insert(icon.accessible_name),
            "duplicate accessible_name {}",
            icon.accessible_name
        );
        assert_eq!(icon_spec(icon.name), icon);
    }
    assert_eq!(families.len(), 1);
    assert_eq!(families, BTreeSet::from([ICON_FAMILY]));
    assert_eq!(crate::origin_icons::ORIGIN_ICON_FAMILY, "Tracewerk origin");
    assert_eq!(crate::origin_icons::ORIGIN_ICON_ASSETS.len(), 8);

    let mut files = Vec::new();
    collect_src_files(&crate_dir().join("src"), &mut files);
    for (path, text) in files {
        if path.ends_with("-tests.rs") {
            continue;
        }
        let is_sanctioned_asset_module = path.ends_with("/icons.rs")
            || path.ends_with("/origin-icons.rs")
            || path.ends_with("/widgets.rs");
        for (idx, line) in text.lines().enumerate() {
            for forbidden in [
                "img(",
                "svg(",
                concat!("Font", "Awesome"),
                "MaterialIcons",
                concat!("Hero", "icons"),
                concat!("Octi", "cons"),
                ".png",
                ".jpg",
                ".jpeg",
                ".webp",
                ".svg",
            ] {
                if is_sanctioned_asset_module && matches!(forbidden, "img(" | ".svg") {
                    continue;
                }
                assert!(
                    !line.contains(forbidden),
                    "{path}:{}: disallowed ad hoc icon/image reference `{forbidden}`: {line}",
                    idx + 1
                );
            }
        }
    }
}

#[test]
fn req_0127_all_control_icons_resolve_in_gpui_kit_assets_and_tracewerk_logo_matches_spec() {
    let required_controls = [
        IconName::NewId,
        IconName::ModeSpecify,
        IconName::ModeTrace,
        IconName::ModeRepair,
        IconName::ModeChange,
        IconName::ModeRelease,
        IconName::ModeSetup,
        IconName::Copy,
        IconName::OpenSource,
        IconName::Covered,
        IconName::Uncovered,
        IconName::Partial,
        IconName::Suspect,
    ];
    for name in required_controls {
        let spec = icon_spec(name);
        assert_eq!(spec.family, "Lucide");
        assert!(spec.asset_path().starts_with("icons/"));
        assert!(spec.asset_path().ends_with(".svg"));
    }

    assert_eq!(
        APP_LOGO_SVG,
        fs::read(repo_root().join("specs/design/logo/tracewerk-logo.svg"))
            .expect("read spec tracewerk-logo.svg")
            .as_slice()
    );
    assert_eq!(
        APP_LOGO_16_SVG,
        fs::read(repo_root().join("specs/design/logo/tracewerk-logo-16.svg"))
            .expect("read spec tracewerk-logo-16.svg")
            .as_slice()
    );
    assert_eq!(app_logo_path_for_size(16.0), APP_LOGO_16_PATH);
    assert_eq!(app_logo_path_for_size(24.0), APP_LOGO_PATH);

    for theme in crate::tokens::Theme::ALL {
        assert!(crate::tokens::color_value("ink", theme).is_some());
        assert!(crate::tokens::color_value("ink-muted", theme).is_some());
        assert!(crate::tokens::color_value("accent", theme).is_some());
        assert!(crate::tokens::color_value("accent-ink", theme).is_some());
    }
}

#[test]
fn req_0155_menu_logo_size_and_svg_selection_for_16_and_24_px() {
    assert_eq!(menu_logo_size(crate::tokens::DisplayScale::Standard), 16.0);
    assert_eq!(menu_logo_size(crate::tokens::DisplayScale::Uhd4k), 24.0);
    assert_eq!(app_logo_path_for_size(16.0), APP_LOGO_16_PATH);
    assert_eq!(app_logo_path_for_size(24.0), APP_LOGO_PATH);
}

#[test]
fn req_0156_embedded_app_icons_match_approved_svgs_byte_for_byte() {
    assert_eq!(APP_ID, "tracewerk");
    assert_eq!(
        APP_ICON_LIGHT_SVG,
        fs::read(repo_root().join("specs/design/logo/tracewerk-app-icon-light.svg"))
            .expect("read spec tracewerk-app-icon-light.svg")
            .as_slice()
    );
    assert_eq!(
        APP_ICON_DARK_SVG,
        fs::read(repo_root().join("specs/design/logo/tracewerk-app-icon-dark.svg"))
            .expect("read spec tracewerk-app-icon-dark.svg")
            .as_slice()
    );
    assert!(APP_ICON_LIGHT_PATH.ends_with(".svg"));
    assert!(APP_ICON_DARK_PATH.ends_with(".svg"));
}

#[cfg(feature = "gui")]
#[test]
fn req_0155_tracewerk_assets_loads_and_renders_menu_logos_at_16_and_24_px() {
    use gpui::AssetSource;
    use std::sync::Arc;

    let assets = TracewerkAssets;
    let loaded_16 = assets
        .load(APP_LOGO_16_PATH)
        .expect("load 16px logo")
        .expect("16px logo present");
    assert_eq!(loaded_16.as_ref(), APP_LOGO_16_SVG);

    let loaded_24 = assets
        .load(APP_LOGO_PATH)
        .expect("load 24px+ logo")
        .expect("24px+ logo present");
    assert_eq!(loaded_24.as_ref(), APP_LOGO_SVG);

    let renderer = gpui::SvgRenderer::new(Arc::new(assets));
    let render_at = |svg: &[u8], px: i32| -> Vec<[u8; 4]> {
        let parsed = renderer.parse_svg(svg).expect("parse logo svg");
        let rendered = renderer
            .render_parsed(
                &parsed,
                gpui::SvgSize::Size(gpui::size(gpui::DevicePixels(px), gpui::DevicePixels(px))),
            )
            .expect("render logo svg");
        let size = rendered.size(0);
        assert_eq!((size.width.0, size.height.0), (px, px));
        rendered
            .as_bytes(0)
            .expect("rendered frame bytes")
            .as_chunks::<4>()
            .0
            .iter()
            .map(|bgra| [bgra[2], bgra[1], bgra[0], bgra[3]])
            .collect()
    };

    let pixels_16 = render_at(APP_LOGO_16_SVG, 16);
    assert_eq!(pixels_16[7], [0x7d, 0x8a, 0xa8, 0xff]);
    assert_eq!(pixels_16[3 * 16 + 2], [0x8b, 0x5c, 0xf6, 0xff]);
    assert_eq!(pixels_16[3 * 16 + 7], [0xff, 0xff, 0xff, 0xff]);
    assert_eq!(pixels_16[8 * 16 + 4], [0x2f, 0x80, 0xed, 0xff]);
    assert_eq!(pixels_16[13 * 16 + 10], [0x14, 0xa8, 0xb8, 0xff]);

    let pixels_24 = render_at(APP_LOGO_SVG, 24);
    for expected in [
        [0x7d, 0x8a, 0xa8, 0xff],
        [0x8b, 0x5c, 0xf6, 0xff],
        [0x2f, 0x80, 0xed, 0xff],
        [0x14, 0xa8, 0xb8, 0xff],
        [0xff, 0xff, 0xff, 0xff],
    ] {
        assert!(
            pixels_24.contains(&expected),
            "24x24 rendered logo missing expected color {expected:?}"
        );
    }
}
