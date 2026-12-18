//! REQ-0048: exact toolkit versions, no other GUI toolkit.
use crate::common;

use std::fs;

const OTHER_TOOLKITS: [&str; 14] = [
    "egui", "eframe", "iced", "slint", "tauri", "wry", "druid", "floem", "xilem", "gtk", "gtk4",
    "qt", "fltk", "relm4",
];

#[test]
fn manifest_pins_gpui_kit_and_gpui_pre() {
    let manifest = fs::read_to_string(common::crate_dir().join("Cargo.toml")).unwrap();
    assert!(
        manifest
            .lines()
            .any(|l| l.starts_with("gpui-kit") && l.contains("\"=0.13.0\"")),
        "{manifest}"
    );
    assert!(
        manifest
            .lines()
            .any(|l| l.contains("gpui-pre") && l.contains("\"=0.3.16\"")),
        "{manifest}"
    );
    for line in manifest.lines() {
        let name = line.split('=').next().unwrap().trim();
        assert!(!OTHER_TOOLKITS.contains(&name), "other toolkit: {line}");
    }
}

#[test]
fn lock_file_pins_gpui_kit_and_gpui_pre() {
    let lock = fs::read_to_string(common::crate_dir().join("../../Cargo.lock")).unwrap();
    let version_of = |name: &str| -> Option<String> {
        let marker = format!("name = \"{name}\"\nversion = \"");
        let at = lock.find(&marker)? + marker.len();
        Some(lock[at..].split('"').next()?.to_string())
    };
    assert_eq!(version_of("gpui-kit").as_deref(), Some("0.13.0"));
    assert_eq!(version_of("gpui-pre").as_deref(), Some("0.3.16"));
    for toolkit in OTHER_TOOLKITS {
        assert!(version_of(toolkit).is_none(), "lock lists {toolkit}");
    }
}
