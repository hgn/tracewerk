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

fn read_json(rel: &str) -> Value {
    let path = repo_root().join(rel);
    let raw = fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {path:?}: {e}"));
    serde_json::from_str(&raw).unwrap_or_else(|e| panic!("parse {path:?}: {e}"))
}

fn parse_hex(s: &str) -> u32 {
    u32::from_str_radix(s.trim_start_matches('#'), 16)
        .unwrap_or_else(|e| panic!("invalid hex {s}: {e}"))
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

fn has_literal_px_or_rem(line: &str) -> bool {
    for pat in ["px(", "rem("] {
        let mut rest = line;
        while let Some(idx) = rest.find(pat) {
            // Skip method/field definitions like `pub px: f32` (no `(`),
            // and skip `tokens::length(...)` wrappers. Only flag `px(<digit>...)`
            // or `rem(<digit>...)` when not preceded by an identifier char like `max_px(`.
            let prefix_ok = idx == 0
                || !rest.as_bytes()[idx - 1].is_ascii_alphanumeric()
                    && rest.as_bytes()[idx - 1] != b'_';
            let after = &rest[idx + pat.len()..];
            if prefix_ok && after.trim_start().starts_with(|c: char| c.is_ascii_digit()) {
                return true;
            }
            rest = &rest[idx + pat.len()..];
        }
    }
    false
}

fn has_literal_color(line: &str) -> bool {
    let bytes = line.as_bytes();
    for (i, b) in bytes.iter().enumerate() {
        if *b == b'#' {
            let run = bytes[i + 1..]
                .iter()
                .take_while(|c| c.is_ascii_hexdigit())
                .count();
            if matches!(run, 3 | 4 | 6 | 8) {
                return true;
            }
        }
    }
    for pat in ["rgb(", "rgba(", "hsla("] {
        if let Some(idx) = line.find(pat) {
            let after = line[idx + pat.len()..].trim_start();
            if after.starts_with(|c: char| c.is_ascii_digit()) {
                return true;
            }
        }
    }
    false
}

#[test]
fn req_0089_system_appearance_selects_light_and_dark_theme() {
    assert_eq!(Theme::from_system_dark(false), Theme::Light);
    assert_eq!(Theme::from_system_dark(true), Theme::Dark);
    assert_eq!(Theme::ALL, [Theme::Light, Theme::Dark]);

    let light_bg = color_value("bg-0", Theme::Light).expect("bg-0 light");
    let dark_bg = color_value("bg-0", Theme::Dark).expect("bg-0 dark");
    assert_ne!(light_bg, dark_bg);
}

#[test]
fn req_0089_all_token_pairs_meet_wcag_contrast_in_light_and_dark() {
    let base = read_json("specs/design/tokens.json");
    let ext = read_json("specs/design/baseline-3/tokens.json");

    let mut below_limit = Vec::new();

    for theme in Theme::ALL {
        let theme_key = theme.key();
        // Check all textPairs from baseline-3/tokens.json (>= 4.5:1)
        let text_pairs = ext["textPairs"].as_object().expect("textPairs object");
        for (role, pair) in text_pairs {
            let arr = pair.as_array().expect("pair array");
            let fg_name = arr[0].as_str().expect("fg");
            let bg_name = arr[1].as_str().expect("bg");
            let fg = color_value(fg_name, theme).expect("fg token");
            let bg = color_value(bg_name, theme).expect("bg token");
            let ratio = contrast_ratio(fg, bg);
            if ratio < 4.5 {
                below_limit.push(format!(
                    "{theme_key} textPair {role} ({fg_name} on {bg_name}): {ratio:.2}:1 < 4.5:1"
                ));
            }
        }

        // Check TEXT_PAIRS binding matches baseline-3
        assert_eq!(TEXT_PAIRS.len(), text_pairs.len());
        for pair in TEXT_PAIRS {
            let fg = color_value(pair.fg, theme).expect("fg");
            let bg = color_value(pair.bg, theme).expect("bg");
            let ratio = contrast_ratio(fg, bg);
            if ratio < 4.5 {
                below_limit.push(format!(
                    "{theme_key} TEXT_PAIRS {} ({} on {}): {ratio:.2}:1 < 4.5:1",
                    pair.role, pair.fg, pair.bg
                ));
            }
        }

        // Check textOnSurfaces across all surfaces (>= 4.5:1 for ink on all surfaces;
        // ink-muted on bg-0..bg-2 and every level band >= 4.5:1)
        for surface in SURFACES {
            let bg = color_value(surface, theme).expect("surface");
            let fg_ink = color_value("ink", theme).expect("ink");
            let ratio = contrast_ratio(fg_ink, bg);
            if ratio < 4.5 {
                below_limit.push(format!(
                    "{theme_key} ink on {surface}: {ratio:.2}:1 < 4.5:1"
                ));
            }
            if matches!(
                *surface,
                "bg-0"
                    | "bg-1"
                    | "bg-2"
                    | "band-l0"
                    | "band-l1"
                    | "band-l2"
                    | "band-l3"
                    | "band-l4"
                    | "band-evidence"
                    | "band-ver"
            ) {
                let fg_muted = color_value("ink-muted", theme).expect("ink-muted");
                let ratio = contrast_ratio(fg_muted, bg);
                if ratio < 4.5 {
                    below_limit.push(format!(
                        "{theme_key} ink-muted on {surface}: {ratio:.2}:1 < 4.5:1"
                    ));
                }
            }
        }

        // Check band connector pairs (>= 3.0:1): ink-faint in Light, line-strong in Dark.
        let band_connectors = match theme {
            Theme::Light => BAND_CONNECTOR_PAIRS_LIGHT,
            Theme::Dark => BAND_CONNECTOR_PAIRS_DARK,
        };
        for pair in band_connectors {
            let fg = color_value(pair.fg, theme).expect("band connector fg");
            let bg = color_value(pair.bg, theme).expect("band connector bg");
            let ratio = contrast_ratio(fg, bg);
            if ratio < 3.0 {
                below_limit.push(format!(
                    "{theme_key} band connector {} ({} on {}): {ratio:.2}:1 < 3.0:1",
                    pair.role, pair.fg, pair.bg
                ));
            }
        }

        // Check UI_CONTRAST_PAIRS (>= 3.0:1): focus ring on surfaces, line-strong borders, Draft mark
        let mut saw_focus = false;
        let mut saw_draft = false;
        for pair in UI_CONTRAST_PAIRS {
            if pair.fg == "focus" {
                saw_focus = true;
            }
            if pair.role == "draft-mark" {
                saw_draft = true;
            }
            let fg = color_value(pair.fg, theme).expect("ui fg");
            let bg = color_value(pair.bg, theme).expect("ui bg");
            let ratio = contrast_ratio(fg, bg);
            if ratio < 3.0 {
                below_limit.push(format!(
                    "{theme_key} UI pair {} ({} on {}): {ratio:.2}:1 < 3.0:1",
                    pair.role, pair.fg, pair.bg
                ));
            }
        }
        assert!(saw_focus, "focus ring pair must be included");
        assert!(saw_draft, "Draft mark pair must be included");

        // Verify base tokens.json values match color_value
        for tok in base["color"]["tokens"].as_array().expect("base colors") {
            let name = tok["name"].as_str().expect("name");
            let expected = parse_hex(tok["value"][theme_key].as_str().expect("hex"));
            assert_eq!(
                color_value(name, theme),
                Some(expected),
                "{theme_key} {name}"
            );
        }
    }

    assert!(
        below_limit.is_empty(),
        "Contrast pairs below WCAG limit:\n{}",
        below_limit.join("\n")
    );
}

#[test]
fn req_0105_every_base_and_baseline3_token_binding_resolves_in_both_themes() {
    let base = read_json("specs/design/tokens.json");
    let ext = read_json("specs/design/baseline-3/tokens.json");

    for theme in Theme::ALL {
        for tok in base["color"]["tokens"].as_array().expect("colors") {
            let name = tok["name"].as_str().expect("name");
            assert!(
                color_value(name, theme).is_some(),
                "missing color {name} for {:?}",
                theme
            );
        }
        for style in text_styles(theme) {
            assert!(
                length(style.name).is_some(),
                "missing type size {}",
                style.name
            );
        }
    }

    for group in ["spacing", "radius", "size"] {
        for tok in base[group]["tokens"].as_array().expect(group) {
            let name = tok["name"].as_str().expect("name");
            assert!(length(name).is_some(), "missing {group} token {name}");
        }
    }

    for key in ext["spacing"].as_array().expect("ext spacing") {
        let k = key.as_str().expect("spacing key");
        assert!(SPACING_KEYS.contains(&k), "missing SPACING_KEYS {k}");
        assert!(length(k).is_some(), "unresolved spacing {k}");
    }

    for (role, token_name) in ext["radii"].as_object().expect("ext radii") {
        let t = token_name.as_str().expect("radius token");
        assert!(
            RADII_ROLES.iter().any(|(r, v)| r == role && v == &t),
            "missing RADII_ROLES ({role}, {t})"
        );
        assert!(length(t).is_some(), "unresolved radius {t}");
    }

    for (role, token_name) in ext["typeRoles"].as_object().expect("ext typeRoles") {
        let t = token_name.as_str().expect("type token");
        assert!(
            TYPE_ROLES.iter().any(|(r, v)| r == role && v == &t),
            "missing TYPE_ROLES ({role}, {t})"
        );
        assert!(length(t).is_some(), "unresolved type {t}");
    }

    for surface in ext["surfaces"].as_array().expect("surfaces") {
        let s = surface.as_str().expect("surface");
        assert!(SURFACES.contains(&s), "missing surface {s}");
        for theme in Theme::ALL {
            assert!(color_value(s, theme).is_some(), "unresolved surface {s}");
        }
    }

    for fg in ext["textOnSurfaces"].as_array().expect("textOnSurfaces") {
        let f = fg.as_str().expect("fg");
        assert!(TEXT_ON_SURFACES.contains(&f), "missing textOnSurfaces {f}");
    }

    for fg in ext["controlOnSurfaces"]
        .as_array()
        .expect("controlOnSurfaces")
    {
        let f = fg.as_str().expect("fg");
        assert!(
            CONTROL_ON_SURFACES.contains(&f),
            "missing controlOnSurfaces {f}"
        );
    }

    assert_eq!(FOCUS_RING_PX, ext["focus"]["ring"].as_f64().unwrap() as f32);
    assert_eq!(
        FOCUS_OFFSET_PX,
        ext["focus"]["offset"].as_f64().unwrap() as f32
    );
    assert_eq!(
        MOTION_MS.hover,
        ext["motionMs"]["hover"].as_u64().unwrap() as u32
    );
    assert_eq!(
        MOTION_MS.pane,
        ext["motionMs"]["pane"].as_u64().unwrap() as u32
    );
    assert_eq!(
        MOTION_MS.reduced,
        ext["motionMs"]["reduced"].as_u64().unwrap() as u32
    );

    let l = &ext["layout"];
    assert_eq!(LAYOUT.two_pane_at, l["twoPaneAt"].as_f64().unwrap() as f32);
    assert_eq!(
        LAYOUT.three_pane_at,
        l["threePaneAt"].as_f64().unwrap() as f32
    );
    assert_eq!(LAYOUT.wide_at, l["wideAt"].as_f64().unwrap() as f32);
    assert_eq!(
        LAYOUT.dashboard_max,
        l["dashboardMax"].as_f64().unwrap() as f32
    );
    assert_eq!(LAYOUT.form_max, l["formMax"].as_f64().unwrap() as f32);
    assert_eq!(
        LAYOUT.prose_max_ch,
        l["proseMaxCh"].as_u64().unwrap() as u32
    );
    assert_eq!(
        LAYOUT.group_gap_max,
        l["groupGapMax"].as_f64().unwrap() as f32
    );
    assert_eq!(
        LAYOUT.graph_edge_gap_max,
        l["graphEdgeGapMax"].as_f64().unwrap() as f32
    );
    assert_eq!(
        LAYOUT.primary_target,
        l["primaryTarget"].as_f64().unwrap() as f32
    );
}

#[test]
fn req_0105_source_inspection_zero_literal_colors_and_sizes() {
    let mut files = Vec::new();
    collect_src_files(&crate_dir().join("src"), &mut files);
    let mut violations = Vec::new();
    for (path, text) in files {
        if path.ends_with("src/tokens.rs") || path.ends_with("-tests.rs") {
            continue;
        }
        for (idx, line) in text.lines().enumerate() {
            if has_literal_color(line) {
                violations.push(format!("{path}:{}: literal color: {line}", idx + 1));
            }
            if has_literal_px_or_rem(line) {
                violations.push(format!("{path}:{}: literal size: {line}", idx + 1));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "Found literal colors or sizes outside tokens.rs:\n{}",
        violations.join("\n")
    );
}

#[test]
fn req_0106_font_weights_equal_400_and_600_in_both_themes() {
    let mut weights = BTreeSet::new();
    for theme in Theme::ALL {
        for style in text_styles(theme) {
            weights.insert(style.font_weight);
        }
    }
    assert_eq!(weights, BTreeSet::from([400, 600]));
    assert_eq!(ALLOWED_FONT_WEIGHTS, [400, 600]);

    let mut files = Vec::new();
    collect_src_files(&crate_dir().join("src"), &mut files);
    for (path, text) in files {
        if path.ends_with("-tests.rs") {
            continue;
        }
        for (idx, line) in text.lines().enumerate() {
            if let Some(pos) = line.find("FontWeight::") {
                let after = &line[pos + "FontWeight::".len()..];
                let ident: String = after
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                assert!(
                    matches!(ident.as_str(), "NORMAL" | "SEMIBOLD"),
                    "{path}:{}: disallowed FontWeight::{ident}",
                    idx + 1
                );
            }
            assert!(
                !line.contains("FontWeight("),
                "{path}:{}: raw FontWeight(...) is disallowed",
                idx + 1
            );
        }
    }
}

#[test]
fn req_0123_artifact_kind_tokens_match_baseline3_and_are_distinct_in_both_themes() {
    let ext = read_json("specs/design/baseline-3/tokens.json");
    let kinds = ext["artifactKinds"]
        .as_object()
        .expect("artifactKinds object");
    assert_eq!(kinds.len(), ArtifactKind::ALL.len());

    for theme in Theme::ALL {
        let mut seen = BTreeSet::new();
        for &kind in ArtifactKind::ALL {
            let entry = kinds
                .get(kind.key())
                .unwrap_or_else(|| panic!("missing artifactKinds entry for {}", kind.key()));
            let expected = parse_hex(entry[theme.key()].as_str().expect("theme hex"));
            let actual = artifact_kind_color_value(kind, theme);
            assert_eq!(
                actual,
                expected,
                "{:?} {} color mismatch",
                kind,
                theme.key()
            );
            assert!(
                seen.insert(actual),
                "duplicate {} color {actual:#08x} for {:?}",
                theme.key(),
                kind
            );
        }
    }
}

#[test]
fn req_0123_artifact_kind_non_color_cues_are_distinct_and_use_lucide_icons() {
    let mut labels = BTreeSet::new();
    let mut descriptions = BTreeSet::new();
    let mut icon_ids = BTreeSet::new();
    let mut accessible_names = BTreeSet::new();

    for &kind in ArtifactKind::ALL {
        let label = kind.label();
        let desc = kind.description();
        assert!(!label.is_empty(), "{kind:?} empty label");
        assert!(!desc.is_empty(), "{kind:?} empty description");
        assert!(labels.insert(label), "duplicate label {label}");
        assert!(descriptions.insert(desc), "duplicate description {desc}");

        let icon = crate::icons::artifact_kind_icon(kind);
        assert_eq!(icon.family, crate::icons::ICON_FAMILY);
        assert!(
            icon_ids.insert(icon.lucide_id),
            "duplicate lucide_id {}",
            icon.lucide_id
        );
        assert!(
            accessible_names.insert(icon.accessible_name),
            "duplicate accessible_name {}",
            icon.accessible_name
        );
    }
}

#[test]
fn req_0123_req_0089_artifact_kind_text_mark_and_ribbon_contrast_zero_failures() {
    let ext = read_json("specs/design/baseline-3/tokens.json");
    let surfaces = ext["surfaces"].as_array().expect("surfaces array");
    let mut failures = Vec::new();

    for theme in Theme::ALL {
        let bg_1 = color_value("bg-1", theme).expect("bg-1");
        for &kind in ArtifactKind::ALL {
            let fg = artifact_kind_color_value(kind, theme);
            for surface in surfaces {
                let surface_name = surface.as_str().expect("surface name");
                let bg = color_value(surface_name, theme).expect("surface color");
                let ratio = contrast_ratio(fg, bg);
                if ratio < 4.5 {
                    failures.push(format!(
                        "{} {:?} text on {}: {ratio:.2}:1 < 4.5:1",
                        theme.key(),
                        kind,
                        surface_name
                    ));
                }
                if ratio < 3.0 {
                    failures.push(format!(
                        "{} {:?} mark on {}: {ratio:.2}:1 < 3.0:1",
                        theme.key(),
                        kind,
                        surface_name
                    ));
                }
            }
            let composited = alpha_composite(fg, bg_1, SANKEY_RIBBON_OPACITY);
            let ribbon_ratio = contrast_ratio(composited, bg_1);
            if ribbon_ratio < 3.0 {
                failures.push(format!(
                    "{} {:?} ribbon over bg-1: {ribbon_ratio:.2}:1 < 3.0:1",
                    theme.key(),
                    kind
                ));
            }
            let min_composited = alpha_composite(fg, bg_1, SANKEY_RIBBON_MIN_OPACITY);
            let min_ribbon_ratio = contrast_ratio(min_composited, bg_1);
            if min_ribbon_ratio < 3.0 {
                failures.push(format!(
                    "{} {:?} lowest-opacity ribbon ({SANKEY_RIBBON_MIN_OPACITY:.2}) over bg-1: {min_ribbon_ratio:.2}:1 < 3.0:1",
                    theme.key(),
                    kind
                ));
            }
        }
    }

    let overview_rs = fs::read_to_string(crate_dir().join("src/overview-baseline4.rs"))
        .expect("overview-baseline4.rs");
    assert!(
        !SANKEY_CHART_INTERACTIVE
            && overview_rs.contains(".interactive(tokens::SANKEY_CHART_INTERACTIVE)"),
        "SankeyChart must disable hover dimming so lowest rendered ribbon opacity stays >= 3.0:1"
    );

    assert!(
        failures.is_empty(),
        "REQ-0089/REQ-0123 contrast failures:\n{}",
        failures.join("\n")
    );
}

#[test]
fn req_0126_uhd_type_line_height_and_spacing_tokens_match_baseline4_json() {
    let ext = read_json("specs/design/baseline-4/tokens.json");
    assert_eq!(
        BASELINE4_RAIL_WIDTH,
        ext["railWidth"].as_f64().unwrap() as f32
    );
    assert_eq!(display_scale_for(1920.0, 1080.0), DisplayScale::Standard);
    assert_eq!(display_scale_for(2560.0, 1600.0), DisplayScale::Standard);
    assert_eq!(display_scale_for(3840.0, 2160.0), DisplayScale::Uhd4k);

    let uhd_type = ext["uhd"]["type"].as_object().expect("uhd.type object");
    for (name, spec_val) in uhd_type {
        let font_size = spec_val["fontSize"].as_f64().unwrap() as f32;
        let line_height = spec_val["lineHeight"].as_f64().unwrap() as f32;
        assert_eq!(
            length_for(name, DisplayScale::Uhd4k),
            Some(font_size),
            "4K fontSize mismatch for {name}"
        );
        assert_eq!(
            line_height_for(name, DisplayScale::Uhd4k),
            Some(line_height),
            "4K lineHeight mismatch for {name}"
        );
        let spec = type_spec_for(name, DisplayScale::Uhd4k).expect("type spec");
        assert_eq!(spec.font_size, font_size);
        assert_eq!(spec.line_height, line_height);
    }
    assert_eq!(length_for("body", DisplayScale::Uhd4k), Some(17.0));
    assert_eq!(line_height_for("body", DisplayScale::Uhd4k), Some(24.0));
    assert_eq!(length_for("caption", DisplayScale::Uhd4k), Some(15.0));
    assert_eq!(line_height_for("caption", DisplayScale::Uhd4k), Some(22.0));

    let uhd_spacing = ext["uhd"]["spacing"]
        .as_object()
        .expect("uhd.spacing object");
    for (name, val) in uhd_spacing {
        let px = val.as_f64().unwrap() as f32;
        assert_eq!(
            length_for(name, DisplayScale::Uhd4k),
            Some(px),
            "4K spacing mismatch for {name}"
        );
    }
    assert_eq!(length_for("space-2", DisplayScale::Uhd4k), Some(10.0));

    // Grown 4K row and bar heights fit line height + vertical padding
    let row_h = length_for("row-height", DisplayScale::Uhd4k).expect("4K row-height");
    let body_lh = line_height_for("body", DisplayScale::Uhd4k).expect("4K body lh");
    let pad_1 = length_for("space-1", DisplayScale::Uhd4k).expect("4K space-1");
    assert!(
        row_h >= body_lh + pad_1 * 2.0,
        "4K row-height ({row_h}) must fit body line-height ({body_lh}) + padding"
    );
    let titlebar_h = length_for("titlebar-height", DisplayScale::Uhd4k).expect("4K titlebar");
    let title_lh = line_height_for("title", DisplayScale::Uhd4k).expect("4K title lh");
    assert!(
        titlebar_h >= title_lh + pad_1 * 2.0,
        "4K titlebar-height ({titlebar_h}) must fit title line-height ({title_lh}) + padding"
    );
    let statusbar_h = length_for("statusbar-height", DisplayScale::Uhd4k).expect("4K statusbar");
    let caption_lh = line_height_for("caption", DisplayScale::Uhd4k).expect("4K caption lh");
    assert!(
        statusbar_h >= caption_lh + pad_1 * 2.0,
        "4K statusbar-height ({statusbar_h}) must fit caption line-height ({caption_lh}) + padding"
    );
}

fn extract_token_literal_calls(text: &str, fn_name: &str) -> Vec<(usize, String)> {
    let mut results = Vec::new();
    let needle = format!("{fn_name}(");
    let bytes = text.as_bytes();
    let mut offset = 0;
    while let Some(rel_idx) = text[offset..].find(&needle) {
        let idx = offset + rel_idx;
        let prefix_ok = idx == 0
            || (!bytes[idx - 1].is_ascii_alphanumeric()
                && bytes[idx - 1] != b'_'
                && bytes[idx - 1] != b'.');
        let after_paren = idx + needle.len();
        if prefix_ok {
            let trimmed = text[after_paren..].trim_start();
            if let Some(after_quote) = trimmed.strip_prefix('"')
                && let Some(end_quote) = after_quote.find('"')
            {
                let token = &after_quote[..end_quote];
                let line = text[..idx].bytes().filter(|&b| b == b'\n').count() + 1;
                results.push((line, token.to_string()));
            }
        }
        offset = after_paren;
    }
    results
}

#[test]
fn req_0128_req_0131_req_0133_all_gui_color_and_size_token_literals_resolve() {
    let mut files = Vec::new();
    collect_src_files(&crate_dir().join("src"), &mut files);
    let mut missing = Vec::new();

    for (path, text) in files {
        if path.ends_with("-tests.rs") {
            continue;
        }
        for (line, name) in extract_token_literal_calls(&text, "color") {
            for theme in Theme::ALL {
                if color_value(&name, theme).is_none() {
                    missing.push(format!("{path}:{line}: missing color({name:?}, {theme:?})"));
                }
            }
        }
        for (line, name) in extract_token_literal_calls(&text, "size") {
            if length(&name).is_none() {
                missing.push(format!("{path}:{line}: missing size({name:?})"));
            }
        }
        for (line, name) in extract_token_literal_calls(&text, "size_for") {
            for scale in [DisplayScale::Standard, DisplayScale::Uhd4k] {
                if length_for(&name, scale).is_none() {
                    missing.push(format!(
                        "{path}:{line}: missing size_for({name:?}, {scale:?})"
                    ));
                }
            }
        }
        for (line, name) in extract_token_literal_calls(&text, "line_height_for") {
            for scale in [DisplayScale::Standard, DisplayScale::Uhd4k] {
                if line_height_for(&name, scale).is_none() {
                    missing.push(format!(
                        "{path}:{line}: missing line_height_for({name:?}, {scale:?})"
                    ));
                }
            }
        }
    }

    assert!(
        missing.is_empty(),
        "Found unresolved GUI token literals:\n{}",
        missing.join("\n")
    );
}

#[test]
fn req_0126_maximized_4k_viewport_activates_uhd_scale() {
    assert_eq!(display_scale_for(3840.0, 2100.0), DisplayScale::Uhd4k);
    assert_eq!(display_scale_for(1920.0, 1080.0), DisplayScale::Standard);
    assert_eq!(display_scale_for(2560.0, 1600.0), DisplayScale::Standard);
}
