use std::collections::BTreeSet;
use std::path::PathBuf;

use tracewerk_core::{
    TraceDepth, TraceDirection, TraceQuery, query_trace_expanded_workspace, query_trace_workspace,
};

fn scenario_manifest(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join("tests/scenarios")
        .join(name)
        .join("workspace/tracewerk.toml")
}

#[test]
fn req_0133_northline_bounded_trace_depths_and_directions() {
    let manifest = scenario_manifest("northline");
    let ops_3013 = "002072C6FE034A0E";
    let ops_0602 = "E53F9644B39E4DF2";
    let ops_0120 = "3F4B1A70C074718E";

    // Default depth (1) from OPS-003013 includes OPS-000602 and hides its ancestor OPS-000120.
    let d1 = query_trace_workspace(
        &manifest,
        &TraceQuery {
            focus_id: ops_3013.to_string(),
            depth: TraceDepth::One,
            direction: TraceDirection::Both,
        },
    )
    .expect("depth 1 trace");
    let d1_ids: BTreeSet<&str> = d1.nodes.iter().map(|n| n.id.as_str()).collect();
    assert!(d1_ids.contains(ops_3013));
    assert!(d1_ids.contains(ops_0602));
    assert!(!d1_ids.contains(ops_0120));
    assert_eq!(d1.hidden_upstream, 1);

    // Depth 2 includes the next ancestor (OPS-000120).
    let d2 = query_trace_workspace(
        &manifest,
        &TraceQuery {
            focus_id: ops_3013.to_string(),
            depth: TraceDepth::Two,
            direction: TraceDirection::Both,
        },
    )
    .expect("depth 2 trace");
    let d2_ids: BTreeSet<&str> = d2.nodes.iter().map(|n| n.id.as_str()).collect();
    assert!(d2_ids.contains(ops_3013));
    assert!(d2_ids.contains(ops_0602));
    assert!(d2_ids.contains(ops_0120));
    assert_eq!(d2.hidden_upstream, 1);

    // Depth all in upstream, downstream, and both directions has zero hidden neighbors in that direction.
    let all_up = query_trace_workspace(
        &manifest,
        &TraceQuery {
            focus_id: ops_3013.to_string(),
            depth: TraceDepth::All,
            direction: TraceDirection::Upstream,
        },
    )
    .expect("all upstream trace");
    let all_up_ids: BTreeSet<&str> = all_up.nodes.iter().map(|n| n.id.as_str()).collect();
    assert!(all_up_ids.contains(ops_3013));
    assert!(all_up_ids.contains(ops_0602));
    assert!(all_up_ids.contains(ops_0120));
    assert!(all_up_ids.contains("956269F0E5D7B875"));
    assert_eq!(all_up.hidden_upstream, 0);
    assert!(all_up.edges.iter().all(|e| e.role == "REF"));

    let all_down = query_trace_workspace(
        &manifest,
        &TraceQuery {
            focus_id: ops_0602.to_string(),
            depth: TraceDepth::All,
            direction: TraceDirection::Downstream,
        },
    )
    .expect("all downstream trace");
    let all_down_ids: BTreeSet<&str> = all_down.nodes.iter().map(|n| n.id.as_str()).collect();
    assert!(all_down_ids.contains(ops_0602));
    assert!(all_down_ids.contains(ops_3013));
    assert!(!all_down_ids.contains(ops_0120));
    assert_eq!(all_down.hidden_downstream, 0);

    let all_both = query_trace_workspace(
        &manifest,
        &TraceQuery {
            focus_id: ops_3013.to_string(),
            depth: TraceDepth::All,
            direction: TraceDirection::Both,
        },
    )
    .expect("all both trace");
    assert_eq!(all_both.hidden_upstream, 0);
    assert_eq!(all_both.hidden_downstream, 0);
}

#[test]
fn req_0133_edge_source_token_locations_and_exact_hidden_counts() {
    let manifest = scenario_manifest("northline");
    let ops_3013 = "002072C6FE034A0E";
    let ops_0602 = "E53F9644B39E4DF2";
    let ops_0120 = "3F4B1A70C074718E";

    let d2 = query_trace_workspace(
        &manifest,
        &TraceQuery {
            focus_id: ops_3013.to_string(),
            depth: TraceDepth::Two,
            direction: TraceDirection::Both,
        },
    )
    .expect("depth 2 trace");

    // Requirement descriptions must be populated from Requirement.description.
    let node_3013 = d2
        .nodes
        .iter()
        .find(|n| n.id == ops_3013)
        .expect("OPS-003013 node");
    assert_eq!(
        node_3013.description.as_deref(),
        Some("Dispatch orders before the terminal cutoff.\nTW:REF:E53F9644B39E4DF2")
    );
    let node_0602 = d2
        .nodes
        .iter()
        .find(|n| n.id == ops_0602)
        .expect("OPS-000602 node");
    assert_eq!(
        node_0602.description.as_deref(),
        Some("Coordinate dispatch work at the terminal.\nTW:REF:3F4B1A70C074718E")
    );

    // Every REF edge must map to its exact TW:REF source token line, not the TW:DEF line.
    let ref_3013_0602 = d2
        .edges
        .iter()
        .find(|e| e.source == ops_3013 && e.target == ops_0602 && e.role == "REF")
        .expect("REF edge OPS-003013 -> OPS-000602");
    let loc = ref_3013_0602.location.as_ref().expect("REF location");
    assert_eq!(loc.file, "requirements.md");
    assert_eq!(loc.line, 11737);

    let ref_0602_0120 = d2
        .edges
        .iter()
        .find(|e| e.source == ops_0602 && e.target == ops_0120 && e.role == "REF")
        .expect("REF edge OPS-000602 -> OPS-000120");
    let loc = ref_0602_0120.location.as_ref().expect("REF location");
    assert_eq!(loc.file, "requirements.md");
    assert_eq!(loc.line, 2348);

    // ARCH, IMPL, VER, and JUNIT edges must map to their exact source/report file and line.
    let arch_edge = d2
        .edges
        .iter()
        .find(|e| e.source == ops_3013 && e.role == "ARCH")
        .expect("ARCH edge");
    let arch_loc = arch_edge.location.as_ref().expect("ARCH location");
    assert_eq!(arch_loc.file, "architecture/scheduler.md");
    assert_eq!(arch_loc.line, 3);

    let impl_edge = d2
        .edges
        .iter()
        .find(|e| e.source == ops_3013 && e.role == "IMPL")
        .expect("IMPL edge");
    let impl_loc = impl_edge.location.as_ref().expect("IMPL location");
    assert_eq!(impl_loc.file, "src/dispatch.py");
    assert_eq!(impl_loc.line, 1);

    let ver_edges: Vec<_> = d2
        .edges
        .iter()
        .filter(|e| e.source == ops_3013 && e.role == "VER")
        .collect();
    assert!(
        ver_edges.iter().any(|e| {
            e.location
                .as_ref()
                .is_some_and(|l| l.file == "tests/test_dispatch.py" && l.line == 3)
        }),
        "expected VER edge at tests/test_dispatch.py:3, got {:?}",
        ver_edges
    );

    let junit_edge = d2
        .edges
        .iter()
        .find(|e| e.source == ops_3013 && e.role == "JUNIT")
        .expect("JUNIT edge");
    let junit_loc = junit_edge.location.as_ref().expect("JUNIT location");
    assert_eq!(junit_loc.file, "results.xml");
    assert_eq!(junit_loc.line, 3194);
    assert_eq!(junit_loc.editability, "generated");

    // Every displayed edge must have a populated file:line location.
    for edge in &d2.edges {
        let loc = edge.location.as_ref().expect("edge location");
        assert!(!loc.file.is_empty(), "empty file for edge {:?}", edge);
        assert!(loc.line > 0, "zero line for edge {:?}", edge);
    }

    // Hidden downstream from OPS-000602 at depth 1 must equal omitted direct children + evidence.
    let d1_0602 = query_trace_workspace(
        &manifest,
        &TraceQuery {
            focus_id: ops_0602.to_string(),
            depth: TraceDepth::One,
            direction: TraceDirection::Downstream,
        },
    )
    .expect("OPS-000602 depth 1 downstream");
    let all_0602 = query_trace_workspace(
        &manifest,
        &TraceQuery {
            focus_id: ops_0602.to_string(),
            depth: TraceDepth::All,
            direction: TraceDirection::Downstream,
        },
    )
    .expect("OPS-000602 all downstream");
    let d1_ids: BTreeSet<&str> = d1_0602.nodes.iter().map(|n| n.id.as_str()).collect();
    let omitted: usize = all_0602
        .nodes
        .iter()
        .filter(|n| !d1_ids.contains(n.id.as_str()))
        .count();
    assert_eq!(d1_0602.hidden_downstream, omitted);
}

#[test]
fn req_0133_expanded_branch_updates_hidden_counts() {
    let manifest = scenario_manifest("northline");
    let ops_3013 = "002072C6FE034A0E";
    let ops_0602 = "E53F9644B39E4DF2";
    let ops_0120 = "3F4B1A70C074718E";

    let query = TraceQuery {
        focus_id: ops_3013.to_string(),
        depth: TraceDepth::One,
        direction: TraceDirection::Both,
    };

    let base = query_trace_workspace(&manifest, &query).expect("base trace");
    assert_eq!(base.hidden_upstream, 1);
    assert!(!base.nodes.iter().any(|n| n.id == ops_0120));

    let expanded =
        query_trace_expanded_workspace(&manifest, &query, &BTreeSet::from([ops_0602.to_string()]))
            .expect("expanded trace");
    assert!(expanded.nodes.iter().any(|n| n.id == ops_0120));
    assert_eq!(expanded.hidden_upstream, 1);

    let expanded_both = query_trace_expanded_workspace(
        &manifest,
        &query,
        &BTreeSet::from([ops_0602.to_string(), ops_0120.to_string()]),
    )
    .expect("expanded both");
    let all_up = query_trace_workspace(
        &manifest,
        &TraceQuery {
            focus_id: ops_3013.to_string(),
            depth: TraceDepth::All,
            direction: TraceDirection::Upstream,
        },
    )
    .expect("all upstream");
    let expanded_ids: BTreeSet<&str> = expanded_both.nodes.iter().map(|n| n.id.as_str()).collect();
    let omitted_upstream = all_up
        .nodes
        .iter()
        .filter(|n| !expanded_ids.contains(n.id.as_str()))
        .count();
    assert!(expanded_both.nodes.len() > expanded.nodes.len());
    assert_eq!(expanded_both.hidden_upstream, omitted_upstream);
}
