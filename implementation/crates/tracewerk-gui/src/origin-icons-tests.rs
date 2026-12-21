use std::fs;
use std::path::PathBuf;

use crate::origin_icons::{
    EvidenceRole, ORIGIN_ICON_ASSETS, ORIGIN_ICON_COLOR_TOKEN, ORIGIN_ICON_FAMILY, origin_icon,
};
use crate::tokens::{Theme, color_value, contrast_ratio};

#[test]
fn table_maps_known_ids() {
    let roles = [
        EvidenceRole::Def,
        EvidenceRole::Ref,
        EvidenceRole::Arch,
        EvidenceRole::Impl,
        EvidenceRole::Ver,
        EvidenceRole::Junit,
    ];
    let cases = [
        ("jama", "Jama", "origin/origin-jama.svg"),
        ("sharepoint", "SharePoint", "origin/origin-sharepoint.svg"),
        ("github", "GitHub", "origin/origin-github.svg"),
        ("doors", "DOORS", "origin/origin-doors.svg"),
    ];
    for (id, expected_name, expected_asset) in cases {
        for role in roles {
            let icon = origin_icon(Some(id), role);
            assert_eq!(icon.asset_path, expected_asset, "id={id} role={role:?}");
            assert_eq!(icon.display_name, expected_name, "id={id} role={role:?}");
        }
    }
}

#[test]
fn workspace_icon_by_role() {
    let cases = [
        (EvidenceRole::Def, "origin/origin-document.svg"),
        (EvidenceRole::Ref, "origin/origin-document.svg"),
        (EvidenceRole::Arch, "origin/origin-code.svg"),
        (EvidenceRole::Impl, "origin/origin-code.svg"),
        (EvidenceRole::Ver, "origin/origin-test.svg"),
        (EvidenceRole::Junit, "origin/origin-test.svg"),
    ];
    for (role, expected_asset) in cases {
        for origin in [Some("workspace"), None] {
            let icon = origin_icon(origin, role);
            assert_eq!(
                icon.asset_path, expected_asset,
                "origin={origin:?} role={role:?}"
            );
            assert_eq!(
                icon.display_name, "Workspace",
                "origin={origin:?} role={role:?}"
            );
        }
    }
}

#[test]
fn unknown_id_uses_default_and_raw_name() {
    let icon = origin_icon(Some("unknownx"), EvidenceRole::Impl);
    assert_eq!(icon.asset_path, "origin/origin-default.svg");
    assert_eq!(icon.display_name, "unknownx");
    assert_eq!(icon.tooltip(), "unknownx");
    assert_eq!(icon.accessible_name(), "unknownx");
}

#[test]
fn tooltip_equals_accessible_name() {
    let cases = [
        (Some("doors"), EvidenceRole::Def, "DOORS"),
        (Some("jama"), EvidenceRole::Impl, "Jama"),
        (Some("unknownx"), EvidenceRole::Ver, "unknownx"),
        (Some("workspace"), EvidenceRole::Junit, "Workspace"),
        (None, EvidenceRole::Arch, "Workspace"),
    ];
    for (origin, role, expected) in cases {
        let icon = origin_icon(origin, role);
        assert_eq!(icon.tooltip(), expected);
        assert_eq!(icon.accessible_name(), expected);
        assert_eq!(icon.tooltip(), icon.accessible_name());
    }
}

#[test]
fn origin_icon_ink_muted_contrast_3_to_1() {
    assert_eq!(ORIGIN_ICON_COLOR_TOKEN, "ink-muted");
    let fills = ["bg-0", "bg-1", "accent-soft"];
    for theme in Theme::ALL {
        let fg = color_value(ORIGIN_ICON_COLOR_TOKEN, theme).expect("ink-muted color token");
        for fill in fills {
            let bg = color_value(fill, theme).expect("card fill color token");
            let ratio = contrast_ratio(fg, bg);
            assert!(
                ratio >= 3.0,
                "{theme:?} {ORIGIN_ICON_COLOR_TOKEN} on {fill}: {ratio:.2}:1 < 3.0:1"
            );
        }
    }
}

#[test]
fn assets_exist_and_are_neutral_line_icons() {
    assert_eq!(ORIGIN_ICON_FAMILY, "Tracewerk origin");
    assert_eq!(ORIGIN_ICON_ASSETS.len(), 8);

    let origin_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/origin");
    let expected_files = [
        "origin-document.svg",
        "origin-code.svg",
        "origin-test.svg",
        "origin-jama.svg",
        "origin-sharepoint.svg",
        "origin-github.svg",
        "origin-doors.svg",
        "origin-default.svg",
    ];
    for file in expected_files {
        let path = origin_dir.join(file);
        assert!(path.is_file(), "missing {}", path.display());
        let text = fs::read_to_string(&path).expect("read svg");
        assert!(
            text.contains(r#"viewBox="0 0 24 24""#),
            "{file} missing 24x24 viewBox"
        );
        assert!(
            text.contains(r#"stroke="currentColor""#),
            "{file} missing currentColor stroke"
        );
        assert!(text.contains(r#"fill="none""#), "{file} missing fill=none");
        assert!(
            text.contains(r#"stroke-linecap="round""#),
            "{file} missing round linecap"
        );
        assert!(
            text.contains(r#"stroke-linejoin="round""#),
            "{file} missing round linejoin"
        );
        assert!(
            text.contains(r#"stroke-width="2""#),
            "{file} missing stroke-width=2"
        );
        assert!(!text.contains("<image"), "{file} must not embed <image>");
        assert!(!text.contains("<text"), "{file} must not embed <text>");
        let lower = text.to_lowercase();
        for banned in [
            "logo",
            "trademark",
            "brand",
            "microsoft",
            "ibm",
            "atlassian",
        ] {
            assert!(
                !lower.contains(banned),
                "{file} contains banned word `{banned}`"
            );
        }
    }

    #[cfg(feature = "gui")]
    {
        use gpui::AssetSource;
        let assets = crate::icons::TracewerkAssets;
        for (asset_path, bytes) in ORIGIN_ICON_ASSETS {
            let loaded = assets
                .load(asset_path)
                .expect("load origin asset")
                .expect("origin asset present");
            assert_eq!(loaded.as_ref(), *bytes, "{asset_path}");
        }
    }
}
