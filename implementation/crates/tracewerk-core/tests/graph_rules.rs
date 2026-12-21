//! Ticket tests for `graph::validate_graph`: REQ-0017, REQ-0018, REQ-0019. In-memory graphs only.

use tracewerk_core::error::{
    E_DEPRECATED_REF, E_DUPLICATE_DEF, E_MALFORMED_TOKEN, E_REFINEMENT_CYCLE, E_TEST_FAILED,
    E_UNRESOLVED_REF,
};
use tracewerk_core::graph::{Violation, validate_graph};
use tracewerk_core::intermediate::IntermediateFile;
use tracewerk_core::model::{Link, LinkRole, MalformedToken, Requirement, TestResult};
use tracewerk_core::policy::PolicyOrigin;

const PARENT: &str = "A000000000000001";
const CHILD: &str = "A000000000000002";
const OTHER: &str = "A000000000000003";
const UNKNOWN: &str = "FFFFFFFFFFFFFFFF";

fn req(id: &str, title: &str, status: &str, file: &str, line: u32) -> Requirement {
    Requirement {
        title: title.to_string(),
        status: status.to_string(),
        ..Requirement::new(id, file, line)
    }
}

fn link(role: LinkRole, target: &str, source: Option<&str>, file: &str, line: u32) -> Link {
    Link {
        role,
        target_id: target.to_string(),
        source_id: source.map(str::to_string),
        file: file.to_string(),
        line,
        origin: None,
    }
}

fn result(name: &str, outcome: &str, targets: &[&str], line: u32) -> TestResult {
    TestResult {
        classname: "Suite".to_string(),
        name: name.to_string(),
        outcome: outcome.to_string(),
        target_ids: targets.iter().map(|t| t.to_string()).collect(),
        file: "reports/t.xml".to_string(),
        line,
        origin: None,
    }
}

fn graph(requirements: Vec<Requirement>, links: Vec<Link>) -> IntermediateFile {
    IntermediateFile {
        requirements,
        links,
        ..IntermediateFile::new()
    }
}

fn places(found: &[Violation]) -> Vec<(&'static str, &str, u32)> {
    found
        .iter()
        .map(|v| (v.code, v.file.as_str(), v.line))
        .collect()
}

#[test]
fn req_0017_duplicate_def_reports_every_later_occurrence_with_id_and_title() {
    let g = graph(
        vec![
            req(CHILD, "Child", "active", "docs/d.md", 1),
            req(CHILD, "Child", "active", "docs/d.md", 2),
        ],
        vec![],
    );
    let found = validate_graph(&g, &[]);
    assert_eq!(places(&found), vec![(E_DUPLICATE_DEF, "docs/d.md", 2)]);
    assert!(found[0].message.contains(CHILD) && found[0].message.contains("(\"Child\")"));
    assert_eq!(found[0].target_id.as_deref(), Some(CHILD));
}

#[test]
fn req_0017_unresolved_ref_for_every_non_def_role_and_junit_target() {
    let mut g = graph(
        vec![req(PARENT, "Parent", "active", "docs/p.md", 1)],
        vec![
            link(LinkRole::Def, PARENT, None, "docs/p.md", 1),
            link(LinkRole::Ref, UNKNOWN, None, "src/l.txt", 1),
            link(LinkRole::Arch, UNKNOWN, None, "src/l.txt", 2),
            link(LinkRole::Impl, UNKNOWN, None, "src/l.txt", 3),
            link(LinkRole::Ver, UNKNOWN, None, "src/l.txt", 4),
            link(LinkRole::Ref, UNKNOWN, Some(PARENT), "docs/y.yaml", 4),
        ],
    );
    g.test_results.push(result("t", "passed", &[UNKNOWN], 2));
    let found = validate_graph(&g, &[]);
    assert_eq!(
        places(&found),
        [
            ("docs/y.yaml", 4),
            ("reports/t.xml", 2),
            ("src/l.txt", 1),
            ("src/l.txt", 2),
            ("src/l.txt", 3),
            ("src/l.txt", 4)
        ]
        .map(|(file, line)| (E_UNRESOLVED_REF, file, line))
    );
}

#[test]
fn req_0017_orphan_policy_is_unresolved_ref() {
    let orphan = PolicyOrigin {
        id: UNKNOWN.to_string(),
        file: format!(".tracewerk/policies/{UNKNOWN}.toml"),
    };
    let found = validate_graph(&IntermediateFile::new(), std::slice::from_ref(&orphan));
    assert_eq!(
        places(&found),
        vec![(E_UNRESOLVED_REF, orphan.file.as_str(), 1)]
    );
    assert!(found[0].message.contains(UNKNOWN));
}

#[test]
fn req_0017_malformed_token_becomes_violation_with_raw_text() {
    let mut g = IntermediateFile::new();
    g.malformed_tokens.push(MalformedToken {
        raw: format!("TW:BAD:{PARENT}"),
        file: "src/c.txt".to_string(),
        line: 2,
    });
    let found = validate_graph(&g, &[]);
    assert_eq!(places(&found), vec![(E_MALFORMED_TOKEN, "src/c.txt", 2)]);
    assert!(found[0].message.contains(&format!("TW:BAD:{PARENT}")));
}

#[test]
fn req_0017_self_refinement_is_cycle() {
    let g = graph(
        vec![req(PARENT, "Parent", "active", "docs/cycle.md", 1)],
        vec![link(
            LinkRole::Ref,
            PARENT,
            Some(PARENT),
            "docs/cycle.md",
            2,
        )],
    );
    let found = validate_graph(&g, &[]);
    assert_eq!(
        places(&found),
        vec![(E_REFINEMENT_CYCLE, "docs/cycle.md", 2)]
    );
    assert!(found[0].message.contains(PARENT) && found[0].message.contains("(\"Parent\")"));
}

fn chain(count: usize, close: bool) -> IntermediateFile {
    let id = |n: usize| format!("{n:016X}");
    let requirements = (0..count)
        .map(|n| req(&id(n), "", "active", "docs/c.md", 1 + n as u32))
        .collect();
    let edges = if close { count } else { count - 1 };
    let links = (0..edges)
        .map(|n| {
            link(
                LinkRole::Ref,
                &id((n + 1) % count),
                Some(&id(n)),
                "docs/c.md",
                1 + n as u32,
            )
        })
        .collect();
    graph(requirements, links)
}

#[test]
fn req_0017_two_node_cycle_reports_each_edge_and_acyclic_chain_reports_none() {
    assert_eq!(validate_graph(&chain(2, true), &[]).len(), 2);
    assert!(validate_graph(&chain(3, false), &[]).is_empty());
}

#[test]
fn req_0017_cycle_detection_is_iterative_on_deep_chain() {
    let found = validate_graph(&chain(20_000, true), &[]);
    assert_eq!(found.len(), 20_000);
}

#[test]
fn req_0017_violations_sorted_by_code_file_line_target_message() {
    let mut g = graph(
        vec![req(PARENT, "Parent", "active", "docs/p.md", 1)],
        vec![
            link(LinkRole::Ref, UNKNOWN, None, "src/b.txt", 1),
            link(LinkRole::Ref, UNKNOWN, None, "src/a.txt", 9),
            link(LinkRole::Ref, PARENT, Some(PARENT), "docs/p.md", 2),
        ],
    );
    g.malformed_tokens.push(MalformedToken {
        raw: "TW:BAD:X".to_string(),
        file: "src/z.txt".to_string(),
        line: 1,
    });
    let found = validate_graph(&g, &[]);
    let key = |v: &Violation| {
        (
            v.code,
            v.file.clone(),
            v.line,
            v.target_id.clone().unwrap_or_default(),
            v.message.clone(),
        )
    };
    let mut sorted: Vec<_> = found.iter().map(key).collect();
    sorted.sort();
    assert_eq!(found.iter().map(key).collect::<Vec<_>>(), sorted);
    assert_eq!(found.len(), 4);
    assert_eq!(
        found[0].to_diagnostic().to_string(),
        format!(
            "ERROR: E_MALFORMED_TOKEN: src/z.txt:1: {}",
            found[0].message
        )
    );
}

fn deprecated_graph(source_status: &str) -> IntermediateFile {
    let mut g = graph(
        vec![
            req(PARENT, "Parent", "deprecated", "docs/d.md", 1),
            req(CHILD, "Child", source_status, "docs/c.md", 1),
        ],
        vec![
            link(LinkRole::Ref, PARENT, Some(CHILD), "docs/c.md", 4),
            link(LinkRole::Impl, PARENT, None, "src/l.txt", 1),
        ],
    );
    g.test_results.push(result("t", "passed", &[PARENT], 2));
    g
}

#[test]
fn req_0018_deprecated_targets_from_active_waived_source_and_testcase() {
    for status in ["active", "waived"] {
        let found = validate_graph(&deprecated_graph(status), &[]);
        assert_eq!(
            places(&found),
            vec![
                (E_DEPRECATED_REF, "docs/c.md", 4),
                (E_DEPRECATED_REF, "reports/t.xml", 2),
                (E_DEPRECATED_REF, "src/l.txt", 1),
            ],
            "{status}"
        );
        assert!(
            found
                .iter()
                .all(|v| v.message.contains(PARENT) && v.message.contains("(\"Parent\")"))
        );
    }
}

#[test]
fn req_0018_deprecated_to_deprecated_ref_is_allowed() {
    let g = graph(
        vec![
            req(PARENT, "Parent", "deprecated", "docs/d.md", 1),
            req(OTHER, "Other", "deprecated", "docs/d.md", 4),
        ],
        vec![link(LinkRole::Ref, PARENT, Some(OTHER), "docs/d.md", 7)],
    );
    assert!(validate_graph(&g, &[]).is_empty());
}

#[test]
fn req_0019_failed_and_errored_linked_testcases_report_test_failed() {
    let mut g = graph(
        vec![
            req(PARENT, "Parent", "active", "docs/r.md", 1),
            req(CHILD, "Child", "waived", "docs/r.md", 2),
        ],
        vec![],
    );
    g.test_results = vec![
        result("a-fail", "failed", &[PARENT], 4),
        result("a-error", "errored", &[PARENT], 5),
        result("w-fail", "failed", &[CHILD], 6),
        result("w-error", "errored", &[CHILD], 7),
    ];
    let found = validate_graph(&g, &[]);
    assert_eq!(
        places(&found),
        (4..8)
            .map(|l| (E_TEST_FAILED, "reports/t.xml", l))
            .collect::<Vec<_>>()
    );
    for (v, (target, name)) in found.iter().zip([
        (PARENT, "a-fail"),
        (PARENT, "a-error"),
        (CHILD, "w-fail"),
        (CHILD, "w-error"),
    ]) {
        assert!(
            v.message.contains(target) && v.message.contains(name),
            "{}",
            v.message
        );
    }
}

#[test]
fn req_0019_unlinked_failure_and_linked_skip_are_not_violations() {
    let mut g = graph(vec![req(CHILD, "Child", "active", "docs/r.md", 1)], vec![]);
    g.test_results = vec![
        result("unlinked", "failed", &[], 1),
        result("skipped", "skipped", &[CHILD], 2),
    ];
    assert!(validate_graph(&g, &[]).is_empty());
}

#[test]
fn issue5_malformed_token_with_valid_id_carries_id_and_defined_title() {
    let mut g = graph(
        vec![req(PARENT, "Parent", "active", "docs/r.md", 1)],
        vec![],
    );
    for raw in [format!("TW:BAD:{PARENT}"), format!("TW_BAD_{PARENT}")] {
        g.malformed_tokens = vec![MalformedToken {
            raw: raw.clone(),
            file: "src/c.txt".to_string(),
            line: 2,
        }];
        let found = validate_graph(&g, &[]);
        assert_eq!(found.len(), 1);
        let v = &found[0];
        assert_eq!(v.target_id.as_deref(), Some(PARENT));
        assert_eq!(v.target_title.as_deref(), Some("Parent"));
        assert!(v.message.contains(&raw) && v.message.contains("\"Parent\""));
    }
    // A token with no valid ID, or an undefined ID, has no title.
    g.malformed_tokens = vec![
        MalformedToken {
            raw: "TW:BAD:nothex".to_string(),
            file: "src/c.txt".to_string(),
            line: 3,
        },
        MalformedToken {
            raw: format!("TW:BAD:{UNKNOWN}"),
            file: "src/c.txt".to_string(),
            line: 4,
        },
    ];
    let found = validate_graph(&g, &[]);
    assert_eq!(found[0].target_id, None);
    assert_eq!(found[1].target_id.as_deref(), Some(UNKNOWN));
    assert_eq!(found[1].target_title, None);
}

#[test]
fn issue5_failed_testcases_with_same_name_and_line_keep_distinct_classnames() {
    let mut g = graph(
        vec![req(PARENT, "Parent", "active", "docs/r.md", 1)],
        vec![],
    );
    let mut first = result("same", "failed", &[PARENT], 2);
    first.classname = "pkg.One".to_string();
    let mut second = first.clone();
    second.classname = "pkg.Two".to_string();
    g.test_results = vec![first, second];
    let found = validate_graph(&g, &[]);
    assert_eq!(found.len(), 2);
    assert!(found[0].message.contains("pkg.One.same"));
    assert!(found[1].message.contains("pkg.Two.same"));
}

/// REQ-0019, REQ-0020
#[test]
fn issue29_keeps_distinct_testcases_with_the_same_rendered_name() {
    let mut g = graph(
        vec![req(PARENT, "Parent", "active", "docs/r.md", 1)],
        vec![],
    );
    let mut first = result("test", "failed", &[PARENT], 2);
    first.classname = "pkg.Suite".to_string();
    let mut second = result("pkg.Suite.test", "failed", &[PARENT], 2);
    second.classname.clear();
    g.test_results = vec![first.clone(), second, first];

    let found = validate_graph(&g, &[]);
    assert_eq!(places(&found), vec![(E_TEST_FAILED, "reports/t.xml", 2); 2]);
    for violation in found {
        assert_eq!(violation.target_id.as_deref(), Some(PARENT));
        assert!(violation.message.contains("pkg.Suite.test"));
    }
}
