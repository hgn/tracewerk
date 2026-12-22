//! Regression tests for Issue #365: opening a workspace manifest by a bare file name.

use std::path::Path;

use tempfile::TempDir;
use tracewerk_gui::model::ViewModel;

#[test]
fn issue_365_bare_manifest_path_resolves_workspace_directory_name() {
    let temp = TempDir::new().expect("create temp dir");
    let pickup = temp.path().join("pickup");
    std::fs::create_dir_all(&pickup).expect("create pickup dir");
    std::fs::write(
        pickup.join("tracewerk.toml"),
        "version = 1\n\n[[sources]]\nname = \"specs\"\nkind = \"markdown\"\nroot = \".\"\n",
    )
    .expect("write manifest");

    let original_dir = std::env::current_dir().expect("read current dir");
    struct RestoreDir(std::path::PathBuf);
    impl Drop for RestoreDir {
        fn drop(&mut self) {
            let _ = std::env::set_current_dir(&self.0);
        }
    }
    let _restore = RestoreDir(original_dir);
    std::env::set_current_dir(&pickup).expect("enter pickup dir");

    let bare_model = ViewModel::open(Path::new("tracewerk.toml"));
    let dot_model = ViewModel::open(Path::new("./tracewerk.toml"));
    drop(_restore);

    for (label, model) in [("bare", bare_model), ("dot-relative", dot_model)] {
        let manifest_path = model.manifest_path().expect("manifest path should be set");
        assert!(
            manifest_path.is_absolute(),
            "{label}: expected absolute manifest path, got {}",
            manifest_path.display()
        );
        assert_eq!(
            manifest_path
                .parent()
                .and_then(Path::file_name)
                .and_then(|n| n.to_str()),
            Some("pickup"),
            "{label}: expected parent dir 'pickup' for {}",
            manifest_path.display()
        );
        assert_eq!(
            manifest_path.file_name().and_then(|n| n.to_str()),
            Some("tracewerk.toml"),
            "{label}: expected manifest file name for {}",
            manifest_path.display()
        );
    }
}
