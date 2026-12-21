//! Ticket tests for `coverage::evaluate_coverage`: REQ-0021 to REQ-0025. In-memory graphs only.

use tracewerk_core::coverage::{
    Coverage, RequirementCoverage, coverage_percent_exact, evaluate_coverage, round2,
};
use tracewerk_core::intermediate::IntermediateFile;
use tracewerk_core::model::{Link, LinkRole, Requirement, TestResult};
use tracewerk_core::verdict::VerificationState;

const GRAND: &str = "A000000000000001";
const PARENT: &str = "A000000000000002";
const C1: &str = "A000000000000003";
const C2: &str = "A000000000000004";

fn req(id: &str, status: &str, rule: &str, line: u32) -> Requirement {
    Requirement {
        status: status.to_string(),
        coverage_rule: rule.to_string(),
        ..Requirement::new(id, "docs/r.md", line)
    }
}

fn link(role: LinkRole, target: &str, source: Option<&str>, line: u32) -> Link {
    Link {
        role,
        target_id: target.to_string(),
        source_id: source.map(str::to_string),
        file: "src/a.txt".to_string(),
        line,
        origin: None,
    }
}

fn refines(child: &str, parent: &str) -> Link {
    link(LinkRole::Ref, parent, Some(child), 1)
}

fn imp(target: &str) -> Link {
    link(LinkRole::Impl, target, None, 2)
}

fn run(name: &str, outcome: &str, targets: &[&str]) -> TestResult {
    TestResult {
        classname: "Suite".to_string(),
        name: name.to_string(),
        outcome: outcome.to_string(),
        target_ids: targets.iter().map(|t| t.to_string()).collect(),
        file: "reports/t.xml".to_string(),
        line: 1,
        origin: None,
    }
}

fn graph(
    requirements: Vec<Requirement>,
    links: Vec<Link>,
    test_results: Vec<TestResult>,
) -> IntermediateFile {
    let mut file = IntermediateFile {
        requirements,
        links,
        test_results,
        ..IntermediateFile::new()
    };
    file.canonicalize();
    file
}

fn of<'a>(coverage: &'a Coverage, id: &str) -> &'a RequirementCoverage {
    coverage
        .requirements
        .iter()
        .find(|r| r.id == id)
        .expect("requirement present")
}

/// A leaf with a passing test and an implementation link.
fn covered_leaf(id: &str, test: &str) -> (Vec<Link>, Vec<TestResult>) {
    (vec![imp(id)], vec![run(test, "passed", &[id])])
}

#[test]
fn req_0021_active_leaf_truth_table_all_8_combinations() {
    for implemented in [0, 1] {
        for passing in [0, 1] {
            for failing in [0, 1] {
                let mut links = Vec::new();
                let mut results = Vec::new();
                if implemented == 1 {
                    links.push(imp(C1));
                }
                if passing == 1 {
                    results.push(run("ok", "passed", &[C1]));
                }
                if failing == 1 {
                    results.push(run("bad", "errored", &[C1]));
                }
                let coverage =
                    evaluate_coverage(&graph(vec![req(C1, "active", "all", 1)], links, results));
                let expected = (implemented, passing, failing) == (1, 1, 0);
                assert_eq!(
                    of(&coverage, C1).covered,
                    expected,
                    "impl={implemented} pass={passing} fail={failing}"
                );
            }
        }
    }
}

#[test]
fn req_0021_skipped_only_and_static_ver_link_alone_never_cover() {
    let skipped = graph(
        vec![req(C1, "active", "all", 1)],
        vec![imp(C1)],
        vec![run("s", "skipped", &[C1])],
    );
    assert!(!of(&evaluate_coverage(&skipped), C1).covered);
    let static_only = graph(
        vec![req(C1, "active", "all", 1)],
        vec![imp(C1), link(LinkRole::Ver, C1, None, 3)],
        vec![],
    );
    let coverage = evaluate_coverage(&static_only);
    assert!(!of(&coverage, C1).covered);
    assert_eq!(
        of(&coverage, C1).verification_state,
        VerificationState::StaticOnly
    );
}

#[test]
fn req_0022_waived_leaf_covered_with_state_waived_when_no_linked_failure() {
    let coverage = evaluate_coverage(&graph(vec![req(C1, "waived", "all", 1)], vec![], vec![]));
    assert!(of(&coverage, C1).covered);
    assert_eq!(
        of(&coverage, C1).verification_state,
        VerificationState::Waived
    );
    assert_eq!(coverage.summary.waived, 1);
    assert_eq!(coverage.summary.denominator, 1);
    assert_eq!(coverage.summary.covered, 1);
}

#[test]
fn req_0022_waived_leaf_with_failed_or_errored_test_is_covered_but_state_failed() {
    for outcome in ["failed", "errored"] {
        let coverage = evaluate_coverage(&graph(
            vec![req(C1, "waived", "all", 1)],
            vec![],
            vec![run("t", outcome, &[C1])],
        ));
        assert!(of(&coverage, C1).covered, "{outcome}");
        assert_eq!(
            of(&coverage, C1).verification_state,
            VerificationState::Failed
        );
    }
}

#[test]
fn req_0022_waived_refining_child_counts_as_covered_for_all_parent() {
    let (links, results) = covered_leaf(C2, "t2");
    let mut all_links = vec![refines(C1, PARENT), refines(C2, PARENT)];
    all_links.extend(links);
    let coverage = evaluate_coverage(&graph(
        vec![
            req(PARENT, "active", "all", 1),
            req(C1, "waived", "all", 2),
            req(C2, "active", "all", 3),
        ],
        all_links,
        results,
    ));
    assert!(of(&coverage, PARENT).covered);
    assert_eq!(
        of(&coverage, PARENT).verification_state,
        VerificationState::Transitive
    );
}

#[test]
fn req_0023_deprecated_excluded_from_covered_denominator_and_percent() {
    let (links, results) = covered_leaf(C1, "t1");
    let base = evaluate_coverage(&graph(
        vec![req(C1, "active", "all", 1), req(C2, "active", "all", 2)],
        links.clone(),
        results.clone(),
    ));
    for extra_covered in [false, true] {
        let mut requirements = vec![
            req(C1, "active", "all", 1),
            req(C2, "active", "all", 2),
            req(PARENT, "deprecated", "all", 3),
        ];
        requirements.sort_by(|a, b| a.id.cmp(&b.id));
        let mut all_links = links.clone();
        let mut all_results = results.clone();
        if extra_covered {
            all_links.push(imp(PARENT));
            all_results.push(run("tp", "passed", &[PARENT]));
        }
        let coverage = evaluate_coverage(&graph(requirements, all_links, all_results));
        assert_eq!(coverage.summary.covered, base.summary.covered);
        assert_eq!(coverage.summary.denominator, base.summary.denominator);
        assert_eq!(
            coverage.summary.coverage_percent_exact,
            base.summary.coverage_percent_exact
        );
        assert_eq!(coverage.summary.deprecated, 1);
        assert_eq!(coverage.summary.total, 3);
        assert_eq!(coverage.summary.active, 2);
        let deprecated = of(&coverage, PARENT);
        assert!(!deprecated.covered);
        assert_eq!(deprecated.verification_state, VerificationState::Deprecated);
    }
}

#[test]
fn req_0024_parent_all_rule_multi_level() {
    let requirements = vec![
        req(GRAND, "active", "all", 1),
        req(PARENT, "active", "all", 2),
        req(C1, "active", "all", 3),
        req(C2, "active", "all", 4),
    ];
    let mut links = vec![
        refines(PARENT, GRAND),
        refines(C1, PARENT),
        refines(C2, PARENT),
        imp(C1),
    ];
    let mut results = vec![run("t1", "passed", &[C1])];
    let open = evaluate_coverage(&graph(requirements.clone(), links.clone(), results.clone()));
    assert!(of(&open, C1).covered);
    assert!(!of(&open, PARENT).covered);
    assert!(!of(&open, GRAND).covered);
    links.push(imp(C2));
    results.push(run("t2", "passed", &[C2]));
    let closed = evaluate_coverage(&graph(requirements, links, results));
    for id in [PARENT, GRAND] {
        assert!(of(&closed, id).covered, "{id}");
        assert_eq!(
            of(&closed, id).verification_state,
            VerificationState::Transitive
        );
    }
    assert_eq!(of(&closed, GRAND).child_ids, vec![PARENT.to_string()]);
    assert_eq!(of(&closed, PARENT).parent_ids, vec![GRAND.to_string()]);
}

#[test]
fn req_0024_parent_any_rule_one_covered_child_suffices() {
    let (links, results) = covered_leaf(C1, "t1");
    let mut all_links = vec![refines(C1, PARENT), refines(C2, PARENT)];
    all_links.extend(links);
    let requirements = |rule: &str| {
        vec![
            req(PARENT, "active", rule, 1),
            req(C1, "active", "all", 2),
            req(C2, "active", "all", 3),
        ]
    };
    let any = evaluate_coverage(&graph(
        requirements("any"),
        all_links.clone(),
        results.clone(),
    ));
    assert!(of(&any, PARENT).covered);
    let all = evaluate_coverage(&graph(requirements("all"), all_links, results));
    assert!(!of(&all, PARENT).covered);
}

#[test]
fn req_0024_any_rule_ignores_deprecated_child_and_all_rule_ignores_deprecated_child() {
    let (links, results) = covered_leaf(C1, "t1");
    let mut all_links = vec![refines(C1, PARENT), refines(C2, PARENT)];
    all_links.extend(links);
    for rule in ["all", "any"] {
        let coverage = evaluate_coverage(&graph(
            vec![
                req(PARENT, "active", rule, 1),
                req(C1, "active", "all", 2),
                req(C2, "deprecated", "all", 3),
            ],
            all_links.clone(),
            results.clone(),
        ));
        assert!(of(&coverage, PARENT).covered, "{rule}");
    }
    // An uncovered, non-deprecated child still blocks the all rule.
    let blocked = evaluate_coverage(&graph(
        vec![
            req(PARENT, "active", "all", 1),
            req(C1, "active", "all", 2),
            req(C2, "active", "all", 3),
        ],
        vec![refines(C1, PARENT), refines(C2, PARENT)],
        vec![],
    ));
    assert!(!of(&blocked, PARENT).covered);
}

#[test]
fn req_0024_parent_with_only_deprecated_children_evaluates_as_leaf() {
    let requirements = vec![
        req(PARENT, "active", "all", 1),
        req(C1, "deprecated", "all", 2),
    ];
    let links = vec![refines(C1, PARENT)];
    let bare = evaluate_coverage(&graph(requirements.clone(), links.clone(), vec![]));
    assert!(!of(&bare, PARENT).covered);
    assert_eq!(
        of(&bare, PARENT).verification_state,
        VerificationState::Unverified
    );
    let mut with_links = links;
    with_links.push(imp(PARENT));
    let covered = evaluate_coverage(&graph(
        requirements,
        with_links,
        vec![run("t", "passed", &[PARENT])],
    ));
    assert!(of(&covered, PARENT).covered);
    assert_eq!(
        of(&covered, PARENT).verification_state,
        VerificationState::Verified
    );
}

#[test]
fn req_0024_waived_child_under_any_and_all_rules_covers_parent() {
    for rule in ["all", "any"] {
        let coverage = evaluate_coverage(&graph(
            vec![req(PARENT, "active", rule, 1), req(C1, "waived", "all", 2)],
            vec![refines(C1, PARENT)],
            vec![],
        ));
        assert!(of(&coverage, PARENT).covered, "{rule}");
    }
}

#[test]
fn req_0024_refinement_cycle_terminates_deterministically() {
    let build = || {
        graph(
            vec![req(C1, "active", "all", 1), req(C2, "active", "all", 2)],
            vec![refines(C1, C2), refines(C2, C1), imp(C1)],
            vec![run("t", "passed", &[C1])],
        )
    };
    let first = evaluate_coverage(&build());
    let second = evaluate_coverage(&build());
    assert_eq!(first, second);
    assert!(of(&first, C1).covered);
    assert!(!of(&first, C2).covered);
}

#[test]
fn req_0024_parent_ids_child_ids_sorted_dedup_from_ref_links_with_source_id() {
    let mut standalone = link(LinkRole::Ref, GRAND, None, 9);
    standalone.file = "src/b.txt".to_string();
    let coverage = evaluate_coverage(&graph(
        vec![
            req(GRAND, "active", "all", 1),
            req(PARENT, "active", "all", 2),
            req(C1, "active", "all", 3),
        ],
        vec![
            link(LinkRole::Ref, PARENT, Some(C1), 4),
            link(LinkRole::Ref, PARENT, Some(C1), 5),
            link(LinkRole::Ref, GRAND, Some(C1), 6),
            standalone,
        ],
        vec![],
    ));
    assert_eq!(
        of(&coverage, C1).parent_ids,
        vec![GRAND.to_string(), PARENT.to_string()]
    );
    assert_eq!(of(&coverage, GRAND).child_ids, vec![C1.to_string()]);
    assert_eq!(of(&coverage, PARENT).child_ids, vec![C1.to_string()]);
    assert!(of(&coverage, GRAND).parent_ids.is_empty());
}

#[test]
fn req_0025_exact_ratio_and_rounding() {
    let third = coverage_percent_exact(1, 3);
    assert!((third - 33.333_333_333_333_33).abs() < 1e-9);
    assert_eq!(round2(third), 33.33);
    assert_eq!(round2(coverage_percent_exact(2, 3)), 66.67);
    assert_eq!(coverage_percent_exact(1, 8), 12.5);
    assert_eq!(round2(coverage_percent_exact(1, 8)), 12.5);
    assert_eq!(coverage_percent_exact(0, 5), 0.0);
    assert_eq!(coverage_percent_exact(5, 5), 100.0);
}

#[test]
fn req_0025_empty_denominator_is_100_and_flags_empty() {
    let none = evaluate_coverage(&graph(vec![], vec![], vec![]));
    assert_eq!(none.summary.coverage_percent_exact, 100.0);
    assert!(none.summary.is_empty());
    assert_eq!(none.summary.coverage_percent(), 100.0);
    let deprecated_only = evaluate_coverage(&graph(
        vec![req(C1, "deprecated", "all", 1)],
        vec![],
        vec![],
    ));
    assert_eq!(deprecated_only.summary.coverage_percent_exact, 100.0);
    assert!(deprecated_only.summary.is_empty());
    assert_eq!(deprecated_only.summary.total, 1);
}

#[test]
fn req_0025_summary_percent_is_rounded_to_two_decimals() {
    let (links, results) = covered_leaf(C1, "t1");
    let coverage = evaluate_coverage(&graph(
        vec![
            req(C1, "active", "all", 1),
            req(C2, "active", "all", 2),
            req(PARENT, "active", "all", 3),
        ],
        links,
        results,
    ));
    assert_eq!(coverage.summary.covered, 1);
    assert_eq!(coverage.summary.uncovered, 2);
    assert_eq!(coverage.summary.coverage_percent(), 33.33);
    assert!(coverage.summary.coverage_percent_exact < 33.34);
}

#[test]
fn req_0030_ver_tests_use_aggregated_verdict_sorted_by_identity() {
    let coverage = evaluate_coverage(&graph(
        vec![req(C1, "active", "all", 1)],
        vec![imp(C1)],
        vec![
            run("b", "passed", &[C1]),
            run("a", "passed", &[C1]),
            run("a", "errored", &[C1]),
            run("c", "skipped", &[C1]),
        ],
    ));
    let tests: Vec<_> = of(&coverage, C1)
        .ver_tests
        .iter()
        .map(|t| (t.name.as_str(), t.outcome))
        .collect();
    assert_eq!(
        tests,
        vec![("a", "failed"), ("b", "passed"), ("c", "skipped")]
    );
}
