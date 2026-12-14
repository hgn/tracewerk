//! REQ-0156 & REQ-0157: approved desktop app icons, Linux .desktop launcher, and root README.
mod common;

use std::fs;
use std::process::Command;

use tracewerk_gui::icons::{APP_ID, install_linux_desktop_assets};

#[test]
fn req_0156_linux_install_places_both_svgs_and_resolves_desktop_icon() {
    let temp = tempfile::tempdir().expect("create tempdir");
    let installed = install_linux_desktop_assets(temp.path()).expect("install desktop assets");

    let spec_light =
        fs::read(common::repo_root().join("specs/design/logo/tracewerk-app-icon-light.svg"))
            .expect("read spec light svg");
    let spec_dark =
        fs::read(common::repo_root().join("specs/design/logo/tracewerk-app-icon-dark.svg"))
            .expect("read spec dark svg");

    assert_eq!(
        fs::read(&installed.light_icon).expect("read installed light svg"),
        spec_light
    );
    assert_eq!(
        fs::read(&installed.dark_icon).expect("read installed dark svg"),
        spec_dark
    );

    let desktop_text = fs::read_to_string(&installed.desktop_file).expect("read .desktop");
    let icon_name = desktop_text
        .lines()
        .find_map(|line| line.strip_prefix("Icon="))
        .expect("Icon= line in .desktop")
        .trim();
    let wm_class = desktop_text
        .lines()
        .find_map(|line| line.strip_prefix("StartupWMClass="))
        .expect("StartupWMClass= line in .desktop")
        .trim();
    assert_eq!(wm_class, APP_ID);

    let resolved_icon = temp
        .path()
        .join("share/icons/hicolor/scalable/apps")
        .join(format!("{icon_name}.svg"));
    assert!(
        resolved_icon.is_file(),
        "Icon={icon_name} did not resolve to {}",
        resolved_icon.display()
    );

    let script_prefix = tempfile::tempdir().expect("create script tempdir");
    let script_path = common::crate_dir().join("scripts/install-linux.sh");
    let status = Command::new("bash")
        .arg(&script_path)
        .arg("--prefix")
        .arg(script_prefix.path())
        .status()
        .expect("run install-linux.sh");
    assert!(status.success(), "install-linux.sh failed: {status}");

    let script_light = script_prefix
        .path()
        .join("share/icons/hicolor/scalable/apps/tracewerk-app-icon-light.svg");
    let script_dark = script_prefix
        .path()
        .join("share/icons/hicolor/scalable/apps/tracewerk-app-icon-dark.svg");
    assert_eq!(
        fs::read(script_light).expect("read script light"),
        spec_light
    );
    assert_eq!(fs::read(script_dark).expect("read script dark"), spec_dark);

    let script_desktop = fs::read_to_string(
        script_prefix
            .path()
            .join("share/applications/tracewerk.desktop"),
    )
    .expect("read script .desktop");
    let script_icon_name = script_desktop
        .lines()
        .find_map(|line| line.strip_prefix("Icon="))
        .expect("Icon= line in script .desktop")
        .trim();
    let script_resolved_icon = script_prefix
        .path()
        .join("share/icons/hicolor/scalable/apps")
        .join(format!("{script_icon_name}.svg"));
    let script_resolved_bytes = fs::read(&script_resolved_icon).expect("read resolved script icon");
    assert!(
        script_resolved_bytes == spec_light || script_resolved_bytes == spec_dark,
        "installed Icon={script_icon_name} must match an approved app icon byte for byte"
    );
}

#[test]
fn req_0157_root_readme_displays_approved_logo_at_top() {
    let readme_path = common::repo_root().join("README.md");
    let readme = fs::read_to_string(&readme_path).expect("read root README.md");
    let spec_logo_path = common::repo_root().join("specs/design/logo/tracewerk-logo.svg");
    assert!(spec_logo_path.is_file(), "approved logo spec must exist");

    let img_pos = readme
        .find("specs/design/logo/tracewerk-logo.svg")
        .expect("README must reference specs/design/logo/tracewerk-logo.svg");
    let title_pos = readme
        .find("# Tracewerk")
        .expect("README must have # Tracewerk title");

    // Logo must appear before the first paragraph and above or alongside the title.
    let first_paragraph_pos = readme
        .lines()
        .scan(0usize, |offset, line| {
            let start = *offset;
            *offset += line.len() + 1;
            Some((start, line.trim()))
        })
        .find(|(_, line)| {
            !line.is_empty()
                && !line.starts_with('#')
                && !line.starts_with("<img")
                && !line.starts_with("![")
        })
        .map(|(start, _)| start)
        .unwrap_or(usize::MAX);

    assert!(
        img_pos < first_paragraph_pos,
        "logo must appear before first paragraph"
    );
    assert!(
        img_pos <= title_pos + 120,
        "logo must appear above or alongside # Tracewerk"
    );

    let img_tag_end = readme[img_pos..]
        .find('>')
        .map(|offset| img_pos + offset + 1)
        .unwrap_or_else(|| readme.len().min(img_pos + 120));
    let width_attr = readme[..img_tag_end]
        .split("width=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .and_then(|val| val.parse::<u32>().ok())
        .expect("logo <img> must specify numeric width >= 24");
    assert!(width_attr >= 24, "logo width {width_attr} must be >= 24");
}
