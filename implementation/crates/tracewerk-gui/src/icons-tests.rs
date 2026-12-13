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

    let mut files = Vec::new();
    collect_src_files(&crate_dir().join("src"), &mut files);
    for (path, text) in files {
        if path.ends_with("-tests.rs") {
            continue;
        }
        for (idx, line) in text.lines().enumerate() {
            for forbidden in [
                "img(",
                "svg(",
                "IconName::", // wait: `crate::icons::IconName` is fine; check ad hoc image/icon libs
                "FontAwesome",
                "MaterialIcons",
                "Heroicons",
                "Octicons",
                ".png",
                ".jpg",
                ".jpeg",
                ".webp",
                ".svg",
            ] {
                if forbidden == "IconName::" {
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
