//! Coverage evaluation (`REQ-0021` to `REQ-0025`): leaf truth table, waived and deprecated
//! rules, transitive `all` and `any` parents, and the exact and rounded percentage.
//!
//! Pure functions over an `IntermediateFile`. No I/O.

use std::collections::BTreeSet;

use serde::Serialize;

use crate::graph::cycle_edges;
use crate::intermediate::IntermediateFile;
use crate::model::{DEFAULT_ORIGIN, LinkRole, Requirement};
use crate::verdict::{LinkedVerdicts, VerificationState, aggregate_testcases, verification_state};

/// A place in a source file. Field order equals JSON key order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Location {
    pub file: String,
    pub line: u32,
    pub origin: String,
}

/// One aggregated testcase that names a requirement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VerTest {
    pub classname: String,
    pub name: String,
    /// The aggregated verdict: `passed`, `failed` or `skipped`.
    pub outcome: &'static str,
    pub origin: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RequirementCoverage {
    pub id: String,
    pub covered: bool,
    pub verification_state: VerificationState,
    pub parent_ids: Vec<String>,
    pub child_ids: Vec<String>,
    pub arch_links: Vec<Location>,
    pub impl_links: Vec<Location>,
    pub ver_static_links: Vec<Location>,
    pub ver_tests: Vec<VerTest>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoverageSummary {
    pub total: usize,
    pub active: usize,
    pub waived: usize,
    pub deprecated: usize,
    pub covered: usize,
    pub uncovered: usize,
    /// Requirements that count for coverage: all but the deprecated ones.
    pub denominator: usize,
    pub coverage_percent_exact: f64,
}

impl CoverageSummary {
    /// The value that reports show: the exact percentage rounded to two decimals.
    pub fn coverage_percent(&self) -> f64 {
        round2(self.coverage_percent_exact)
    }

    pub fn is_empty(&self) -> bool {
        self.denominator == 0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Coverage {
    /// Sorted by ID. One entry per distinct requirement ID.
    pub requirements: Vec<RequirementCoverage>,
    pub summary: CoverageSummary,
}

/// `100.0` when `denominator` is zero, else the plain ratio as a percentage.
pub fn coverage_percent_exact(covered: usize, denominator: usize) -> f64 {
    if denominator == 0 {
        100.0
    } else {
        (covered as f64 / denominator as f64) * 100.0
    }
}

pub fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

#[derive(Default)]
struct Evidence {
    arch_links: Vec<Location>,
    impl_links: Vec<Location>,
    ver_static_links: Vec<Location>,
    ver_tests: Vec<VerTest>,
    verdicts: LinkedVerdicts,
}

fn evidence_by_requirement(graph: &IntermediateFile, ids: &[&str]) -> Vec<Evidence> {
    let mut evidence: Vec<_> = (0..ids.len()).map(|_| Evidence::default()).collect();
    for link in &graph.links {
        let Ok(index) = ids.binary_search(&link.target_id.as_str()) else {
            continue;
        };
        let entry = &mut evidence[index];
        let locations = match link.role {
            LinkRole::Arch => &mut entry.arch_links,
            LinkRole::Impl => &mut entry.impl_links,
            LinkRole::Ver => &mut entry.ver_static_links,
            _ => continue,
        };
        locations.push(Location {
            file: link.file.clone(),
            line: link.line,
            origin: link
                .origin
                .clone()
                .unwrap_or_else(|| DEFAULT_ORIGIN.to_string()),
        });
    }
    for testcase in aggregate_testcases(&graph.test_results) {
        for id in &testcase.target_ids {
            let Ok(index) = ids.binary_search(&id.as_str()) else {
                continue;
            };
            let entry = &mut evidence[index];
            entry.verdicts.record(testcase.verdict);
            entry.ver_tests.push(VerTest {
                classname: testcase.classname.clone(),
                name: testcase.name.clone(),
                outcome: testcase.verdict.as_str(),
                origin: testcase
                    .origin
                    .clone()
                    .unwrap_or_else(|| DEFAULT_ORIGIN.to_string()),
            });
        }
    }
    for entry in &mut evidence {
        entry.verdicts.static_links = entry.ver_static_links.len();
        for locations in [
            &mut entry.arch_links,
            &mut entry.impl_links,
            &mut entry.ver_static_links,
        ] {
            locations.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
        }
    }
    evidence
}

/// The first definition of each ID, in `(id, file, line)` order.
pub fn first_definitions(graph: &IntermediateFile) -> Vec<&Requirement> {
    let mut sorted: Vec<&Requirement> = graph.requirements.iter().collect();
    sorted.sort_by(|a, b| (&a.id, &a.file, a.line).cmp(&(&b.id, &b.file, b.line)));
    sorted.dedup_by(|later, first| later.id == first.id);
    sorted
}

/// Refinement edges `(child, parent)` as node indexes, sorted and without duplicates.
/// Links with an undefined end do not form an edge.
pub(crate) fn refinement_edges(graph: &IntermediateFile, ids: &[&str]) -> Vec<(usize, usize)> {
    let node = |id: &str| ids.binary_search(&id).ok();
    let edges: BTreeSet<(usize, usize)> = graph
        .links
        .iter()
        .filter(|l| l.role == LinkRole::Ref)
        .filter_map(|l| node(l.source_id.as_deref()?).zip(node(&l.target_id)))
        .collect();
    edges.into_iter().collect()
}

/// Evaluates every requirement. Edges on a refinement cycle are ignored, so the evaluation
/// always ends and gives the same result on every run. `E_REFINEMENT_CYCLE` reports the cycle.
pub fn evaluate_coverage(graph: &IntermediateFile) -> Coverage {
    let defined = first_definitions(graph);
    let ids: Vec<&str> = defined.iter().map(|r| r.id.as_str()).collect();
    let edges = refinement_edges(graph, &ids);
    let on_cycle = cycle_edges(&edges, ids.len());
    let n = ids.len();
    let mut parents = vec![Vec::new(); n];
    let mut children = vec![Vec::new(); n];
    let mut effective_children: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (index, &(child, parent)) in edges.iter().enumerate() {
        parents[child].push(parent);
        children[parent].push(child);
        if !on_cycle.contains(&index) {
            effective_children[parent].push(child);
        }
    }
    let evidence = evidence_by_requirement(graph, &ids);
    let is_deprecated = |i: usize| defined[i].status == "deprecated";
    let live_children: Vec<Vec<usize>> = effective_children
        .iter()
        .map(|list| {
            list.iter()
                .copied()
                .filter(|&c| !is_deprecated(c))
                .collect()
        })
        .collect();

    let mut covered = vec![false; n];
    for node in evaluation_order(&effective_children) {
        let requirement = defined[node];
        covered[node] = match requirement.status.as_str() {
            "deprecated" => false,
            "waived" => true,
            _ if live_children[node].is_empty() => {
                let evidence = &evidence[node];
                !evidence.impl_links.is_empty() && evidence.verdicts.covers()
            }
            _ if requirement.coverage_rule == "any" => {
                live_children[node].iter().any(|&c| covered[c])
            }
            _ => live_children[node].iter().all(|&c| covered[c]),
        };
    }

    let requirements = evidence
        .into_iter()
        .enumerate()
        .map(|(i, evidence)| RequirementCoverage {
            id: ids[i].to_string(),
            covered: covered[i],
            verification_state: verification_state(
                &defined[i].status,
                !live_children[i].is_empty(),
                &evidence.verdicts,
            ),
            parent_ids: parents[i].iter().map(|&p| ids[p].to_string()).collect(),
            child_ids: children[i].iter().map(|&c| ids[c].to_string()).collect(),
            arch_links: evidence.arch_links,
            impl_links: evidence.impl_links,
            ver_static_links: evidence.ver_static_links,
            ver_tests: evidence.ver_tests,
        })
        .collect();
    let summary = summarize(&defined, &covered);
    Coverage {
        requirements,
        summary,
    }
}

/// Node indexes with every child before its parent. `children` must have no cycle.
fn evaluation_order(children: &[Vec<usize>]) -> Vec<usize> {
    let n = children.len();
    let mut waiting: Vec<usize> = children.iter().map(Vec::len).collect();
    let mut parents_of = vec![Vec::new(); n];
    for (parent, list) in children.iter().enumerate() {
        for &child in list {
            parents_of[child].push(parent);
        }
    }
    let mut order: Vec<usize> = (0..n).filter(|&i| waiting[i] == 0).collect();
    let mut next = 0;
    while let Some(&node) = order.get(next) {
        next += 1;
        for &parent in &parents_of[node] {
            waiting[parent] -= 1;
            if waiting[parent] == 0 {
                order.push(parent);
            }
        }
    }
    order
}

fn summarize(defined: &[&Requirement], covered: &[bool]) -> CoverageSummary {
    let count = |status: &str| defined.iter().filter(|r| r.status == status).count();
    let (waived, deprecated) = (count("waived"), count("deprecated"));
    let total = defined.len();
    let denominator = total - deprecated;
    let covered_count = covered.iter().filter(|&&c| c).count();
    CoverageSummary {
        total,
        active: total - waived - deprecated,
        waived,
        deprecated,
        covered: covered_count,
        uncovered: denominator - covered_count,
        denominator,
        coverage_percent_exact: coverage_percent_exact(covered_count, denominator),
    }
}
