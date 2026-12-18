//! REQ-0156: approved desktop app icons and the Linux .desktop launcher.
use crate::common;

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
