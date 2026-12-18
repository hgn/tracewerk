//! REQ-0044 and REQ-0052: the view model equals `tracewerk check --format json`.
use crate::common;

use std::process::Command;

use serde_json::{Value, json};
use tracewerk_gui::model::ViewModel;

fn cli_report(manifest: &std::path::Path) -> Value {
    let implementation = common::crate_dir().join("../..");
    let built = Command::new(env!("CARGO"))
        .args(["build", "-q", "-p", "tracewerk-cli"])
        .current_dir(&implementation)
        .status()
        .unwrap();
    assert!(built.success());
    let target = std::env::var("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| implementation.join("target"));
    let output = Command::new(target.join("debug/tracewerk"))
        .args(["check", "--format", "json", "--manifest"])
        .arg(manifest)
        .output()
        .unwrap();
    serde_json::from_slice(&output.stdout).expect("CLI prints JSON")
}

#[test]
fn view_model_equals_the_cli_report() {
    for manifest in common::fixture_manifests() {
        let cli = cli_report(&manifest);
        let model = ViewModel::open(&manifest);
        let report = model.report().expect("report");
        assert_eq!(
            json!(report.summary),
            cli["summary"],
            "{manifest:?} summary"
        );
        assert_eq!(
            json!(model.violations()),
            cli["violations"],
            "{manifest:?} violations"
        );
        let cli_reqs = cli["requirements"].as_array().unwrap();
        assert_eq!(model.requirements().len(), cli_reqs.len());
        for (mine, theirs) in model.requirements().iter().zip(cli_reqs) {
            let mine = json!(mine);
            for field in [
                "id",
                "title",
                "status",
                "covered",
                "verification_state",
                "parent_ids",
                "child_ids",
                "arch_links",
                "impl_links",
                "ver_static_links",
                "ver_tests",
            ] {
                assert_eq!(mine[field], theirs[field], "{manifest:?} {field}");
            }
        }
    }
}

#[test]
fn tree_relations_equal_parent_and_child_ids() {
    for manifest in common::fixture_manifests() {
        let cli = cli_report(&manifest);
        let model = ViewModel::open(&manifest);
        let cli_reqs = cli["requirements"].as_array().unwrap();
        let cli_roots: Vec<&str> = cli_reqs
            .iter()
            .filter(|r| r["parent_ids"].as_array().unwrap().is_empty())
            .map(|r| r["id"].as_str().unwrap())
            .collect();
        assert_eq!(model.root_ids(), cli_roots);

        let rows = model.tree_rows();
        for req in cli_reqs {
            let id = req["id"].as_str().unwrap();
            for parent in req["parent_ids"].as_array().unwrap() {
                let parent = parent.as_str().unwrap();
                // The child appears directly below an instance of each parent.
                let found = rows.iter().enumerate().any(|(i, row)| {
                    row.id == id
                        && row.depth > 0
                        && rows[..i]
                            .iter()
                            .rev()
                            .find(|r| r.depth + 1 == row.depth)
                            .is_some_and(|r| r.id == parent)
                });
                assert!(found, "{id} not under {parent}");
            }
            let in_tree = rows.iter().any(|r| r.id == id);
            assert!(in_tree, "{id} missing from tree");
        }
    }
}
