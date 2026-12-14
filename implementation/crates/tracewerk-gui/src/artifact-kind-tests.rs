//! REQ-0123: artifact-kind visual identity bindings across dashboard, tree, graph, and inspector.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::icons::artifact_kind_icon;
use crate::model::{GraphNodeKind, HealthCategory, ViewModel};
use crate::tokens::{ArtifactKind, Theme, artifact_kind_color_value};

fn market_bell_manifest() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace/tracewerk.toml")
}

#[test]
fn req_0123_dashboard_tree_graph_and_inspector_resolve_artifact_kind_bindings() {
    let mut model = ViewModel::open(&market_bell_manifest());

    let dashboard = model.dashboard().expect("dashboard");
    assert!(!dashboard.categories.is_empty());
    let failed = dashboard
        .categories
        .iter()
        .find(|c| c.category == HealthCategory::Failed)
        .expect("Failed category");
    assert_eq!(failed.artifact_kind, ArtifactKind::Req);

    for cat in &dashboard.categories {
        assert!(!cat.artifact_kind.label().is_empty());
        let icon = artifact_kind_icon(cat.artifact_kind);
        assert!(!icon.accessible_name.is_empty());
        for theme in Theme::ALL {
            let _ = artifact_kind_color_value(cat.artifact_kind, theme);
        }
    }

    let drilldown = model
        .open_category(HealthCategory::Uncovered)
        .expect("uncovered drilldown");
    assert!(!drilldown.items.is_empty());
    for item in &drilldown.items {
        assert!(!item.artifact_kind.label().is_empty());
    }

    let rows = model.tree_rows();
    assert!(!rows.is_empty());
    for row in &rows {
        assert!(!row.artifact_kind.label().is_empty());
        if row.is_draft {
            assert_eq!(row.artifact_kind, ArtifactKind::Draft);
        }
    }

    let first_id = rows[0].id.clone();
    model.select(&first_id);

    let graph = model.graph().expect("neighbor graph");
    let mut graph_kinds = BTreeSet::new();
    for node in &graph.nodes {
        graph_kinds.insert(node.artifact_kind);
        match node.kind {
            GraphNodeKind::Arch => assert_eq!(node.artifact_kind, ArtifactKind::Arch),
            GraphNodeKind::Impl => assert_eq!(node.artifact_kind, ArtifactKind::Impl),
            GraphNodeKind::Ver => assert_eq!(node.artifact_kind, ArtifactKind::Ver),
            GraphNodeKind::Requirement => assert!(matches!(
                node.artifact_kind,
                ArtifactKind::Hlr | ArtifactKind::Adr | ArtifactKind::Req
            )),
        }
    }
    assert!(!graph_kinds.is_empty());

    let inspector = model.inspector().expect("inspector");
    assert!(!inspector.artifact_kind.label().is_empty());
    for loc in &inspector.locations {
        match loc.kind {
            "architecture" => assert_eq!(loc.artifact_kind, ArtifactKind::Arch),
            "implementation" => assert_eq!(loc.artifact_kind, ArtifactKind::Impl),
            "verification" => assert_eq!(loc.artifact_kind, ArtifactKind::Ver),
            _ => {}
        }
    }
    for test in &inspector.tests {
        assert_eq!(test.artifact_kind, ArtifactKind::Testcase);
    }
}
