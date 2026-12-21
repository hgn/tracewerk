//! REQ-0015, REQ-0027: query validation, transitive traversal and linked artifacts.

use tracewerk_core::impact::{ImpactDirection, query_impact};
use tracewerk_core::intermediate::IntermediateFile;
use tracewerk_core::model::{Link, LinkRole, Requirement, TestResult};

const TOP: &str = "A000000000000001";
const PARENT: &str = "A000000000000002";
const QUERY: &str = "A000000000000003";
const CHILD: &str = "A000000000000004";
const LEAF: &str = "A000000000000005";
const SIBLING: &str = "A000000000000006";

fn refinement(child: &str, parent: &str) -> Link {
    Link {
        role: LinkRole::Ref,
        target_id: parent.into(),
        source_id: Some(child.into()),
        file: "requirements.md".into(),
        line: 2,
        origin: None,
    }
}

fn artifact(role: LinkRole, target: &str, file: &str, line: u32) -> Link {
    Link {
        role,
        target_id: target.into(),
        source_id: None,
        file: file.into(),
        line,
        origin: None,
    }
}

fn testcase(file: &str, outcome: &str, targets: &[&str]) -> TestResult {
    TestResult {
        classname: "Suite".into(),
        name: "test".into(),
        outcome: outcome.into(),
        target_ids: targets.iter().map(|id| (*id).into()).collect(),
        file: file.into(),
        line: 2,
        origin: None,
    }
}

fn graph() -> IntermediateFile {
    IntermediateFile {
        requirements: [LEAF, QUERY, TOP, CHILD, PARENT, SIBLING]
            .iter()
            .map(|id| Requirement::new(id, "requirements.md", 1))
            .collect(),
        links: vec![
            refinement(LEAF, CHILD),
            refinement(CHILD, QUERY),
            refinement(QUERY, PARENT),
            refinement(PARENT, TOP),
            refinement(SIBLING, PARENT),
            artifact(LinkRole::Arch, SIBLING, "sibling.md", 5),
            artifact(LinkRole::Arch, TOP, "z.md", 3),
            artifact(LinkRole::Arch, TOP, "a.md", 2),
            artifact(LinkRole::Impl, LEAF, "leaf.txt", 1),
            artifact(LinkRole::Impl, QUERY, "src.txt", 4),
            artifact(LinkRole::Ver, QUERY, "static.txt", 3),
        ],
        ..IntermediateFile::new()
    }
}

#[test]
fn req_0027_directions_walk_independently_and_include_links_for_query_ids() {
    let graph = graph();
    let ids = [QUERY.into(), QUERY.into()];
    for (direction, upstream, downstream, arch_count, impl_count) in [
        (ImpactDirection::Upstream, vec![TOP, PARENT], vec![], 2, 1),
        (ImpactDirection::Downstream, vec![], vec![CHILD, LEAF], 0, 2),
        (
            ImpactDirection::Both,
            vec![TOP, PARENT],
            vec![CHILD, LEAF],
            2,
            2,
        ),
    ] {
        let report = query_impact(&graph, &ids, direction).expect("report");
        assert_eq!(report.query_ids, [QUERY]);
        assert_eq!(
            report
                .upstream
                .iter()
                .map(|r| r.id.as_str())
                .collect::<Vec<_>>(),
            upstream
        );
        assert_eq!(
            report
                .downstream
                .iter()
                .map(|r| r.id.as_str())
                .collect::<Vec<_>>(),
            downstream
        );
        assert_eq!(report.arch_links.len(), arch_count);
        assert_eq!(report.impl_links.len(), impl_count);
        assert_eq!(report.impl_links[0].target_id, QUERY);
        assert_eq!(report.ver_links[0].target_id, QUERY);
        if arch_count > 0 {
            assert_eq!(report.arch_links[0].file, "a.md");
        }
    }

    let report =
        query_impact(&graph, &[CHILD.into(), QUERY.into()], ImpactDirection::Both).expect("report");
    assert_eq!(report.query_ids, [QUERY, CHILD]);
    assert_eq!(report.upstream.len(), 2);
    assert_eq!(
        report
            .downstream
            .iter()
            .map(|r| r.id.as_str())
            .collect::<Vec<_>>(),
        [LEAF]
    );
}

#[test]
fn req_0027_aggregates_verdict_across_files_but_keeps_locations_per_target() {
    let mut graph = graph();
    graph.test_results = vec![
        testcase("z.xml", "passed", &[QUERY]),
        testcase("a.xml", "passed", &[LEAF]),
        testcase("b.xml", "skipped", &[LEAF, QUERY]),
    ];
    let report = query_impact(&graph, &[QUERY.into()], ImpactDirection::Both).expect("report");
    assert_eq!(
        report
            .ver_links
            .iter()
            .map(|row| (row.target_id.as_str(), row.file.as_str(), row.outcome))
            .collect::<Vec<_>>(),
        [
            (QUERY, "b.xml", Some("skipped")),
            (QUERY, "static.txt", None),
            (LEAF, "a.xml", Some("skipped"))
        ]
    );
}

#[test]
fn req_0015_rejects_all_unknown_or_malformed_ids_in_canonical_order() {
    let ids = [
        "FFFFFFFFFFFFFFFF",
        "a000000000000003",
        "A00000000000000",
        "TW:DEF:A000000000000003",
    ];
    let result = query_impact(&graph(), &ids.map(str::to_string), ImpactDirection::Both)
        .expect_err("invalid queries");
    let mut sorted = ids;
    sorted.sort();
    assert_eq!(result.len(), sorted.len());
    for (diagnostic, id) in result.iter().zip(sorted) {
        assert_eq!(diagnostic.code, "E_UNKNOWN_ID");
        assert_eq!(diagnostic.target_id.as_deref(), Some(id));
        assert!(diagnostic.message.contains(id));
    }
}
