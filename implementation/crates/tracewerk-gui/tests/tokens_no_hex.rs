//! REQ-0050: no literal hex color outside the token module; tokens match tokens.json.
use crate::common;

use std::fs;
use std::path::Path;

use serde_json::Value;
use tracewerk_gui::tokens;

fn sources(dir: &Path, out: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push((
                path.display().to_string(),
                fs::read_to_string(&path).unwrap(),
            ));
        }
    }
}

fn has_hex_color(line: &str) -> bool {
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
    false
}

#[test]
fn no_hex_literals_outside_the_token_module() {
    let mut files = Vec::new();
    sources(&common::crate_dir().join("src"), &mut files);
    for (name, text) in files {
        if name.ends_with("src/tokens.rs") {
            continue;
        }
        for (i, line) in text.lines().enumerate() {
            assert!(!has_hex_color(line), "{name}:{}: {line}", i + 1);
            // Hand-typed `rgb(0x...)` colors are hex colors too.
            assert!(
                !line.contains("rgb(0x") && !line.contains("rgba(0x"),
                "{name}:{}",
                i + 1
            );
        }
    }
}

fn parse_hex(s: &str) -> u32 {
    u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap()
}

fn px(s: &Value) -> f32 {
    s.as_str().unwrap().trim_end_matches("px").parse().unwrap()
}

#[test]
fn tokens_match_the_design_source() {
    let json: Value = serde_json::from_str(
        &fs::read_to_string(common::repo_root().join("specs/design/tokens.json")).unwrap(),
    )
    .unwrap();
    let colors = json["color"]["tokens"].as_array().unwrap();
    assert_eq!(colors.len(), tokens::COLORS.len());
    for source in colors {
        let name = source["name"].as_str().unwrap();
        let token = tokens::color(name).unwrap_or_else(|| panic!("missing token {name}"));
        assert_eq!(
            token.dark,
            parse_hex(source["value"]["dark"].as_str().unwrap()),
            "{name}"
        );
        assert_eq!(
            token.light,
            parse_hex(source["value"]["light"].as_str().unwrap()),
            "{name}"
        );
    }
    for (group, table) in [
        (&json["spacing"]["tokens"], tokens::SPACING),
        (&json["radius"]["tokens"], tokens::RADIUS),
        (&json["size"]["tokens"], tokens::SIZES),
    ] {
        let group = group.as_array().unwrap();
        assert_eq!(group.len(), table.len());
        for source in group {
            let name = source["name"].as_str().unwrap();
            assert_eq!(tokens::length(name), Some(px(&source["value"])), "{name}");
        }
    }
    let styles: Vec<&Value> = json["type"]["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|g| g["styles"].as_array().unwrap())
        .collect();
    assert_eq!(styles.len(), tokens::TYPE_SIZES.len());
    for style in styles {
        let name = style["name"].as_str().unwrap();
        assert_eq!(tokens::length(name), Some(px(&style["fontSize"])), "{name}");
    }
}
