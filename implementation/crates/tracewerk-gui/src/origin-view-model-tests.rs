use std::collections::BTreeMap;

use tracewerk_core::coverage::{Location, VerTest};
use tracewerk_core::report::{CheckReport, ReportRequirement, ReportSummary};
use tracewerk_core::verdict::VerificationState;

use super::ViewModel;
use crate::origin_icons::{EvidenceRole, origin_icon_element_id, refine_card_origin};

fn req_with_origin(id: &str, title: &str, origin: &str) -> ReportRequirement {
    ReportRequirement {
        id: id.to_string(),
        title: title.to_string(),
        status: "active".to_string(),
        coverage_rule: "all".to_string(),
        covered: true,
        verification_state: VerificationState::Verified,
        note: String::new(),
        attributes: BTreeMap::new(),
        file: "reqs/spec.md".to_string(),
        line: 1,
        origin: origin.to_string(),
        parent_ids: Vec::new(),
        child_ids: Vec::new(),
        arch_links: Vec::new(),
        impl_links: Vec::new(),
        ver_static_links: Vec::new(),
        ver_tests: Vec::new(),
    }
}

fn fixture_report() -> CheckReport {
    let mut parent = req_with_origin("0123456789ABCDEF", "Parent Req", "doors");
    parent
        .attributes
        .insert("source_format".to_string(), "reqif".to_string());
    parent.child_ids = vec!["1123456789ABCDEF".to_string()];
    parent.arch_links.push(Location {
        file: "arch/design.md".to_string(),
        line: 10,
        origin: "workspace".to_string(),
    });
    parent.impl_links.push(Location {
        file: "src/app.rs".to_string(),
        line: 20,
        origin: "jama".to_string(),
    });
    parent.ver_static_links.push(Location {
        file: "tests/check.rs".to_string(),
        line: 30,
        origin: "unknownx".to_string(),
    });
    parent.ver_tests.push(VerTest {
        classname: "suite.origin".to_string(),
        name: "test_origin_flow".to_string(),
        outcome: "passed",
        origin: "workspace".to_string(),
    });

    let mut child = req_with_origin("1123456789ABCDEF", "Child Req", "jama");
    child.parent_ids = vec!["0123456789ABCDEF".to_string()];

    CheckReport {
        schema_version: 1,
        status: "pass",
        gate_mode: "strict",
        coverage_threshold: 0.0,
        summary: ReportSummary {
            total: 2,
            active: 2,
            waived: 0,
            deprecated: 0,
            covered: 2,
            uncovered: 0,
            coverage_percent: 100.0,
        },
        requirements: vec![parent, child],
        violations: Vec::new(),
        warnings: Vec::new(),
    }
}

#[test]
fn fixture_intermediate_records_resolve_origins() {
    let report = fixture_report();
    let parent_icon = refine_card_origin(&report.requirements[0]);
    assert_eq!(parent_icon.asset_path, "origin/origin-doors.svg");
    assert_eq!(parent_icon.display_name, "DOORS");

    let child_icon = refine_card_origin(&report.requirements[1]);
    assert_eq!(child_icon.asset_path, "origin/origin-jama.svg");
    assert_eq!(child_icon.display_name, "Jama");

    let model = ViewModel {
        report: Some(report),
        selected: Some("0123456789ABCDEF".to_string()),
        ..Default::default()
    };
    let trace = model.layered_trace_view().expect("layered trace view");
    let cards: Vec<_> = trace.lanes.iter().flat_map(|lane| &lane.cards).collect();

    let by_id: BTreeMap<&str, _> = cards.iter().map(|c| (c.id.as_str(), *c)).collect();

    let parent_card = by_id["0123456789ABCDEF"];
    assert_eq!(
        parent_card.origin_icon().asset_path,
        "origin/origin-doors.svg"
    );
    assert_eq!(parent_card.origin_icon().display_name, "DOORS");

    let arch_card = by_id["ARCH:arch/design.md:10"];
    assert_eq!(arch_card.origin_role, EvidenceRole::Arch);
    assert_eq!(arch_card.origin_icon().asset_path, "origin/origin-code.svg");
    assert_eq!(arch_card.origin_icon().display_name, "Workspace");

    let impl_card = by_id["IMPL:src/app.rs:20"];
    assert_eq!(impl_card.origin_role, EvidenceRole::Impl);
    assert_eq!(impl_card.origin_icon().asset_path, "origin/origin-jama.svg");
    assert_eq!(impl_card.origin_icon().display_name, "Jama");

    let ver_card = by_id["VER:tests/check.rs:30"];
    assert_eq!(ver_card.origin_role, EvidenceRole::Ver);
    assert_eq!(
        ver_card.origin_icon().asset_path,
        "origin/origin-default.svg"
    );
    assert_eq!(ver_card.origin_icon().display_name, "unknownx");

    let junit_card = by_id["JUNIT:suite.origin::test_origin_flow"];
    assert_eq!(junit_card.origin_role, EvidenceRole::Junit);
    assert_eq!(
        junit_card.origin_icon().asset_path,
        "origin/origin-test.svg"
    );
    assert_eq!(junit_card.origin_icon().display_name, "Workspace");
}

#[test]
fn graph_evidence_nodes_resolve_origin_icons() {
    let mut model = ViewModel {
        report: Some(fixture_report()),
        ..Default::default()
    };
    model.cache.reset_for_report(model.report.as_ref());
    model.select("0123456789ABCDEF");
    let graph = model.graph().expect("neighbor graph");
    let find = |kind, id| {
        graph
            .nodes
            .iter()
            .find(|n| n.kind == kind && n.id == id)
            .expect("graph node")
    };

    use crate::model::GraphNodeKind;
    let arch = find(GraphNodeKind::Arch, "arch/design.md:10");
    assert_eq!(arch.origin_icon().asset_path, "origin/origin-code.svg");
    assert_eq!(arch.origin_icon().display_name, "Workspace");

    let impl_node = find(GraphNodeKind::Impl, "src/app.rs:20");
    assert_eq!(impl_node.origin_icon().asset_path, "origin/origin-jama.svg");
    assert_eq!(impl_node.origin_icon().display_name, "Jama");

    let ver = find(GraphNodeKind::Ver, "tests/check.rs:30");
    assert_eq!(ver.origin_icon().asset_path, "origin/origin-default.svg");
    assert_eq!(ver.origin_icon().display_name, "unknownx");

    let req = find(GraphNodeKind::Requirement, "0123456789ABCDEF");
    assert_eq!(req.origin_icon().asset_path, "origin/origin-doors.svg");
    assert_eq!(req.origin_icon().display_name, "DOORS");
}

#[test]
fn every_refine_and_trace_card_has_exactly_one_origin_icon() {
    let report = fixture_report();
    for req in &report.requirements {
        let icon = refine_card_origin(req);
        let elem_id = origin_icon_element_id(&req.id);
        assert!(elem_id.starts_with("origin-icon-"));
        assert!(!icon.asset_path.is_empty());
        assert!(!icon.tooltip().is_empty());
    }

    let model = ViewModel {
        report: Some(report),
        selected: Some("0123456789ABCDEF".to_string()),
        ..Default::default()
    };
    let trace = model.layered_trace_view().expect("layered trace view");
    for lane in &trace.lanes {
        for card in &lane.cards {
            let icon = card.origin_icon();
            let elem_id = origin_icon_element_id(&card.id);
            assert!(elem_id.starts_with("origin-icon-"));
            assert!(!icon.asset_path.is_empty());
            assert_ne!(icon.tooltip(), card.kind.as_str());
        }
    }
}
