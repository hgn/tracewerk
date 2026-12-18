//! REQ-0041: Reload shows only the new results.
use crate::common;

use std::fs;

use tracewerk_gui::model::ViewModel;

fn copy_fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    common::copy_dir(common::market_bell_manifest().parent().unwrap(), dir.path());
    dir
}

#[test]
fn reload_shows_the_new_covered_count() {
    let dir = copy_fixture();
    let manifest = dir.path().join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    assert_eq!(model.covered(), 3);

    // The skipped test now passes.
    let junit = dir.path().join("reports/junit.xml");
    let text = fs::read_to_string(&junit).unwrap();
    let start = text.find("<skipped").unwrap();
    let end = text.find("</skipped>").unwrap() + "</skipped>".len();
    fs::write(&junit, format!("{}{}", &text[..start], &text[end..])).unwrap();

    assert_eq!(model.covered(), 3, "no change before reload");
    model.reload();
    assert_eq!(model.covered(), 4);
    assert_eq!(model.total(), 5);
}

#[test]
fn reload_keeps_nothing_of_the_old_results() {
    let dir = copy_fixture();
    let manifest = dir.path().join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    let old_ids: Vec<String> = model.requirements().iter().map(|r| r.id.clone()).collect();
    assert_eq!(old_ids.len(), 5);

    // Point the manifest at the markdown requirements only: the YAML ones leave.
    let toml = fs::read_to_string(&manifest).unwrap();
    let cut = toml
        .find("[[sources]]\nname = \"pickup-requirements\"")
        .unwrap();
    let next = toml[cut + 5..].find("[[sources]]").unwrap() + cut + 5;
    fs::write(&manifest, format!("{}{}", &toml[..cut], &toml[next..])).unwrap();
    fs::remove_file(dir.path().join("requirements/pickup.yaml")).unwrap();

    model.reload();
    let new_ids: Vec<String> = model.requirements().iter().map(|r| r.id.clone()).collect();
    assert!(new_ids.len() < old_ids.len(), "{new_ids:?}");
    let on_disk_only: Vec<&String> = new_ids.iter().filter(|id| !old_ids.contains(id)).collect();
    assert!(on_disk_only.is_empty());
    assert_eq!(model.tree_rows().len(), model.total());
    assert_eq!(model.requirements().len(), model.total());
}

#[test]
fn reload_on_a_broken_workspace_drops_old_results() {
    let dir = copy_fixture();
    let manifest = dir.path().join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    fs::write(&manifest, "this is not [valid").unwrap();
    model.reload();
    assert!(model.error().is_some());
    assert!(model.report().is_none());
    assert!(model.tree_rows().is_empty());
}
