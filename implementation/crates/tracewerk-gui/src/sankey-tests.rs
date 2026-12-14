//! REQ-0115: headless 3-column Sankey traceability flow tests.

use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::*;

fn market_bell_manifest() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace/tracewerk.toml")
}

fn northline_manifest() -> PathBuf {
    let scenarios_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/scenarios");
    for entry in fs::read_dir(&scenarios_dir).expect("read scenarios dir") {
        let entry = entry.expect("dir entry");
        let manifest = entry.path().join("workspace/tracewerk.toml");
        if !manifest.is_file() {
            continue;
        }
        if entry
            .file_name()
            .to_string_lossy()
            .to_lowercase()
            .contains("northline")
        {
            return manifest;
        }
    }
    panic!("Northline manifest not found under {:?}", scenarios_dir);
}

fn cli_report(manifest: &Path) -> Value {
    let implementation = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let built = Command::new(env!("CARGO"))
        .args(["build", "-q", "-p", "tracewerk-cli"])
        .current_dir(&implementation)
        .status()
        .expect("build tracewerk-cli");
    assert!(built.success(), "tracewerk-cli build failed");
    let target = std::env::var("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| implementation.join("target"));
    let bin = target.join("debug/tracewerk");
    let out = Command::new(bin)
        .args([
            "check",
            "--manifest",
            manifest.to_str().expect("utf-8 manifest path"),
            "--format",
            "json",
        ])
        .output()
        .expect("run tracewerk check");
    assert!(
        matches!(out.status.code(), Some(0 | 1)),
        "tracewerk check exited with {:?}: {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).expect("parse check JSON")
}

fn assert_sankey_matches_cli(manifest: &Path) {
    let model = ViewModel::open(manifest);
    let summary = model.summary().expect("summary");
    let flow = model.sankey_flow().expect("sankey flow");

    assert_eq!(flow.total, summary.total);

    let col1_to_2: usize = flow
        .edges
        .iter()
        .filter(|e| {
            e.source_column == SankeyColumn::RootGroup && e.target_column == SankeyColumn::Binding
        })
        .map(|e| e.weight)
        .sum();
    let col2_to_3: usize = flow
        .edges
        .iter()
        .filter(|e| {
            e.source_column == SankeyColumn::Binding
                && e.target_column == SankeyColumn::VerificationState
        })
        .map(|e| e.weight)
        .sum();

    assert_eq!(col1_to_2, summary.total, "col 1->2 weight mismatch");
    assert_eq!(col2_to_3, summary.total, "col 2->3 weight mismatch");
    assert!(flow.edges.iter().all(|e| e.weight > 0), "zero-weight edge");

    let mut gui_col3: BTreeMap<String, usize> = BTreeMap::new();
    for node in flow
        .nodes
        .iter()
        .filter(|n| n.column == SankeyColumn::VerificationState)
    {
        *gui_col3.entry(node.id.clone()).or_insert(0) += node.count;
    }

    let json = cli_report(manifest);
    let mut cli_col3: BTreeMap<String, usize> = BTreeMap::new();
    for req in json["requirements"].as_array().expect("requirements array") {
        let state = req["verification_state"]
            .as_str()
            .expect("verification_state")
            .to_string();
        *cli_col3.entry(state).or_insert(0) += 1;
    }
    assert_eq!(
        gui_col3, cli_col3,
        "Sankey col 3 totals must match CLI check JSON"
    );
}

#[test]
fn sankey_market_bell_and_northline_weights_and_cli_parity() {
    assert!(ViewModel::empty().sankey_flow().is_none());
    assert_sankey_matches_cli(&market_bell_manifest());
    assert_sankey_matches_cli(&northline_manifest());
}

#[test]
fn sankey_multi_parent_requirement_counted_once_under_smallest_root() {
    let temp = tempfile::tempdir().expect("tempdir");
    fs::write(
        temp.path().join("tracewerk.toml"),
        "coverage_threshold = 0.0\ngate_mode = \"advisory\"\n\n[[sources]]\nname = \"reqs\"\nkind = \"markdown\"\nroot = \".\"\ninclude = [\"requirements.md\"]\n",
    )
    .expect("write manifest");
    fs::write(
        temp.path().join("requirements.md"),
        r#"# Requirements

## TW:DEF:0000000000000002 Root B

## TW:DEF:0000000000000001 Root A

## TW:DEF:0000000000000003 Multi-parent child
TW:REF:0000000000000002
TW:REF:0000000000000001
"#,
    )
    .expect("write requirements");

    let model = ViewModel::open(&temp.path().join("tracewerk.toml"));
    assert!(
        model.diagnostics().is_empty(),
        "unexpected diagnostics: {:?}",
        model.diagnostics()
    );
    let summary = model.summary().expect("summary");
    assert_eq!(summary.total, 3);

    let flow = model.sankey_flow().expect("sankey flow");
    let root_a_count = flow
        .nodes
        .iter()
        .find(|n| n.column == SankeyColumn::RootGroup && n.id == "0000000000000001")
        .map(|n| n.count)
        .unwrap_or(0);
    let root_b_count = flow
        .nodes
        .iter()
        .find(|n| n.column == SankeyColumn::RootGroup && n.id == "0000000000000002")
        .map(|n| n.count)
        .unwrap_or(0);

    // REQ-CHILD has parents REQ-B and REQ-A, so it belongs once to REQ-A (lexicographically smallest).
    assert_eq!(root_a_count, 2);
    assert_eq!(root_b_count, 1);

    let col1_to_2: usize = flow
        .edges
        .iter()
        .filter(|e| e.source_column == SankeyColumn::RootGroup)
        .map(|e| e.weight)
        .sum();
    assert_eq!(col1_to_2, 3);
}

#[test]
fn req_0123_sankey_nodes_ribbons_and_legend_carry_artifact_kind_bindings() {
    use crate::tokens::{ArtifactKind, Theme, artifact_kind_color_value};

    let model = ViewModel::open(&market_bell_manifest());
    let flow = model.sankey_flow().expect("sankey flow");

    assert!(!flow.legend.is_empty(), "legend must not be empty");
    let mut unique_legend = std::collections::BTreeSet::new();
    for &kind in &flow.legend {
        assert!(unique_legend.insert(kind), "duplicate legend kind {kind:?}");
        for theme in Theme::ALL {
            let _ = artifact_kind_color_value(kind, theme);
        }
    }

    for node in &flow.nodes {
        assert!(
            !node.kinds.is_empty(),
            "SankeyNode {:?} has empty kinds",
            node.id
        );
        let primary = node.primary_kind();
        assert!(node.kinds.contains(&primary));
        match node.column {
            SankeyColumn::RootGroup => {
                assert!(matches!(
                    primary,
                    ArtifactKind::Hlr | ArtifactKind::Adr | ArtifactKind::Req
                ));
            }
            SankeyColumn::Binding => {
                if node.id == "impl_and_ver" {
                    assert_eq!(node.kinds, vec![ArtifactKind::Impl, ArtifactKind::Ver]);
                    assert_eq!(
                        node.mark_labels(),
                        vec![
                            (ArtifactKind::Impl, "[IMPL]".to_string()),
                            (ArtifactKind::Ver, "[VER]".to_string()),
                        ]
                    );
                } else if node.id == "impl_only" {
                    assert_eq!(node.kinds, vec![ArtifactKind::Impl]);
                } else if node.id == "ver_only" {
                    assert_eq!(node.kinds, vec![ArtifactKind::Ver]);
                } else {
                    assert_eq!(node.kinds, vec![ArtifactKind::Req]);
                }
            }
            SankeyColumn::VerificationState => {
                assert_eq!(node.kinds, vec![ArtifactKind::Ver]);
            }
        }
    }

    for edge in &flow.edges {
        assert!(
            !edge.source_kinds.is_empty(),
            "ribbon {} -> {} missing source_kinds",
            edge.source_id,
            edge.target_id
        );
        assert!(
            !edge.label.is_empty(),
            "ribbon {} -> {} missing label",
            edge.source_id,
            edge.target_id
        );
    }

    let overview_rs = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/overview.rs"),
    )
    .expect("overview.rs");
    assert!(
        overview_rs.contains(".labels(") && overview_rs.contains("mark_labels()"),
        "overview.rs must render separate mark labels for every node kind"
    );
    assert!(
        overview_rs.contains("Self::sankey_ribbon_list(&edges, theme, scale)"),
        "overview.rs must render ribbon source marks and endpoint labels"
    );
}
