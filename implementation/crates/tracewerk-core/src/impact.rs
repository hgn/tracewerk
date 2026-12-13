//! Impact queries over the refinement graph (REQ-0006, REQ-0015, REQ-0027).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::check::missing_rationale;
use crate::coverage::{first_definitions, refinement_edges};
use crate::error::{Diagnostic, E_UNKNOWN_ID, Level};
use crate::extract::{FileIdentity, extract_workspace_with_workers};
use crate::graph::{Violation, validate_graph};
use crate::impact_report::{
    ImpactLink, ImpactReport, ImpactRequirement, ImpactVerification, VerificationKind,
};
use crate::intermediate::{IntermediateFile, SCHEMA_VERSION, load_intermediates_in};
use crate::manifest::Manifest;
use crate::model::{LinkRole, Requirement, TestResult};
use crate::policy::PolicyOrigin;
use crate::revision::RevisionWorkspace;
use crate::tokens::is_tracewerk_id;
use crate::verdict::aggregate_testcases;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ImpactDirection {
    Upstream,
    Downstream,
    Both,
}

/// Queries the same workspace snapshot the user is viewing.
pub fn impact(
    workspace: &RevisionWorkspace,
    ids: &[String],
    direction: ImpactDirection,
) -> Result<ImpactReport, Vec<Diagnostic>> {
    query_impact(&workspace.0, ids, direction)
}

impl ImpactDirection {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Upstream => "upstream",
            Self::Downstream => "downstream",
            Self::Both => "both",
        }
    }
}

#[derive(Debug)]
pub struct ImpactOutcome {
    /// Input records used by the report. Absent on exit 2.
    pub intermediate: Option<IntermediateFile>,
    pub report: Option<ImpactReport>,
    pub diagnostics: Vec<Diagnostic>,
    pub exit_code: u8,
    /// Identities of all workspace sources. Empty for intermediate input.
    pub source_identities: Vec<Option<FileIdentity>>,
}

fn invalid_id(id: &str, reason: &str) -> Diagnostic {
    Diagnostic::error(E_UNKNOWN_ID, None, None, format!("{id:?} {reason}")).with_target(id)
}

fn query_ids(ids: &[String]) -> BTreeSet<&str> {
    ids.iter().map(String::as_str).collect()
}

fn malformed_id(id: &str) -> Diagnostic {
    invalid_id(id, "is not a bare 16-character uppercase hex Tracewerk ID")
}

/// Walk one direction from all query IDs, with each starting node already visited.
fn reachable(seeds: &BTreeSet<usize>, edges: &[Vec<usize>]) -> BTreeSet<usize> {
    let mut seen = seeds.clone();
    let mut pending: Vec<_> = seeds.iter().copied().collect();
    while let Some(node) = pending.pop() {
        for &next in &edges[node] {
            if seen.insert(next) {
                pending.push(next);
            }
        }
    }
    seen.difference(seeds).copied().collect()
}

fn junit_links(results: &[TestResult], impacted: &BTreeSet<&str>) -> Vec<ImpactVerification> {
    let mut locations = BTreeMap::new();
    for result in results {
        for target in &result.target_ids {
            if impacted.contains(target.as_str()) {
                let location = (result.file.as_str(), result.line);
                locations
                    .entry((
                        result.classname.as_str(),
                        result.name.as_str(),
                        target.as_str(),
                    ))
                    .and_modify(|first| *first = location.min(*first))
                    .or_insert(location);
            }
        }
    }

    let mut rows = Vec::new();
    for testcase in aggregate_testcases(results) {
        for target in testcase.target_ids {
            let key = (
                testcase.classname.as_str(),
                testcase.name.as_str(),
                target.as_str(),
            );
            if let Some(&(file, line)) = locations.get(&key) {
                rows.push(ImpactVerification {
                    target_id: target,
                    kind: VerificationKind::Junit,
                    classname: Some(testcase.classname.clone()),
                    name: Some(testcase.name.clone()),
                    outcome: Some(testcase.verdict.as_str()),
                    file: file.to_string(),
                    line,
                });
            }
        }
    }
    rows
}

/// Builds an impact report for well-formed query IDs that have definitions in the graph.
pub fn query_impact(
    graph: &IntermediateFile,
    ids: &[String],
    direction: ImpactDirection,
) -> Result<ImpactReport, Vec<Diagnostic>> {
    let defined = first_definitions(graph);
    let known: Vec<_> = defined.iter().map(|r| r.id.as_str()).collect();
    let query_ids = query_ids(ids);
    let mut seeds = BTreeSet::new();
    let mut errors = Vec::new();
    for &id in &query_ids {
        if !is_tracewerk_id(id) {
            errors.push(malformed_id(id));
        } else if let Ok(index) = known.binary_search(&id) {
            seeds.insert(index);
        } else {
            errors.push(invalid_id(id, "has no requirement definition"));
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }

    let mut parents = vec![Vec::new(); known.len()];
    let mut children = vec![Vec::new(); known.len()];
    for (child, parent) in refinement_edges(graph, &known) {
        parents[child].push(parent);
        children[parent].push(child);
    }
    let upstream = match direction {
        ImpactDirection::Upstream | ImpactDirection::Both => reachable(&seeds, &parents),
        ImpactDirection::Downstream => BTreeSet::new(),
    };
    let downstream = match direction {
        ImpactDirection::Downstream | ImpactDirection::Both => reachable(&seeds, &children),
        ImpactDirection::Upstream => BTreeSet::new(),
    };
    let impacted = seeds
        .iter()
        .chain(&upstream)
        .chain(&downstream)
        .map(|&i| known[i])
        .collect();
    let requirements = |nodes: BTreeSet<usize>| {
        nodes
            .into_iter()
            .map(|node| ImpactRequirement::from(defined[node]))
            .collect()
    };

    let mut arch_links = Vec::new();
    let mut impl_links = Vec::new();
    let mut ver_links = junit_links(&graph.test_results, &impacted);
    for link in &graph.links {
        if !impacted.contains(link.target_id.as_str()) {
            continue;
        }
        match link.role {
            LinkRole::Arch => arch_links.push(ImpactLink::from(link)),
            LinkRole::Impl => impl_links.push(ImpactLink::from(link)),
            LinkRole::Ver => ver_links.push(ImpactVerification {
                target_id: link.target_id.clone(),
                kind: VerificationKind::Static,
                classname: None,
                name: None,
                outcome: None,
                file: link.file.clone(),
                line: link.line,
            }),
            LinkRole::Def | LinkRole::Ref => {}
        }
    }
    arch_links.sort();
    impl_links.sort();
    ver_links.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));

    Ok(ImpactReport {
        schema_version: SCHEMA_VERSION,
        query_ids: query_ids.into_iter().map(str::to_string).collect(),
        direction,
        upstream: requirements(upstream),
        downstream: requirements(downstream),
        arch_links,
        impl_links,
        ver_links,
    })
}

pub fn impact_workspace(
    root: &Path,
    manifest: &Manifest,
    ids: &[String],
    direction: ImpactDirection,
) -> ImpactOutcome {
    impact_workspace_with_workers(root, manifest, ids, direction, None)
}

/// Queries a workspace with the requested scan workers. Zero or absent uses all cores.
pub fn impact_workspace_with_workers(
    root: &Path,
    manifest: &Manifest,
    ids: &[String],
    direction: ImpactDirection,
    workers: Option<usize>,
) -> ImpactOutcome {
    let extraction = extract_workspace_with_workers(root, manifest, workers);
    match extraction.intermediate {
        Some(graph) => evaluate(
            graph,
            &extraction.orphan_policies,
            extraction.source_identities,
            ids,
            direction,
        ),
        None => incomplete_input(
            &extraction.readable_requirements,
            ids,
            extraction.diagnostics,
        ),
    }
}

pub fn impact_intermediates_in(
    root: &Path,
    paths: &[PathBuf],
    ids: &[String],
    direction: ImpactDirection,
) -> ImpactOutcome {
    let (graph, errors) = load_intermediates_in(root, paths);
    if errors.is_empty() {
        evaluate(graph, &[], Vec::new(), ids, direction)
    } else {
        incomplete_input(&graph.requirements, ids, errors)
    }
}

fn incomplete_input(
    readable: &[Requirement],
    ids: &[String],
    mut diagnostics: Vec<Diagnostic>,
) -> ImpactOutcome {
    diagnostics.extend(missing_rationale(readable));
    diagnostics.extend(
        query_ids(ids)
            .into_iter()
            .filter(|id| !is_tracewerk_id(id))
            .map(malformed_id),
    );
    input_error(diagnostics)
}

fn input_error(mut diagnostics: Vec<Diagnostic>) -> ImpactOutcome {
    diagnostics.sort();
    ImpactOutcome {
        intermediate: None,
        report: None,
        diagnostics,
        exit_code: 2,
        source_identities: Vec::new(),
    }
}

fn evaluate(
    graph: IntermediateFile,
    orphans: &[PolicyOrigin],
    source_identities: Vec<Option<FileIdentity>>,
    ids: &[String],
    direction: ImpactDirection,
) -> ImpactOutcome {
    let mut diagnostics = graph.warning_diagnostics();
    diagnostics.extend(missing_rationale(&graph.requirements));
    let report = match query_impact(&graph, ids, direction) {
        Ok(report) => report,
        Err(errors) => {
            diagnostics.extend(errors);
            return input_error(diagnostics);
        }
    };
    if diagnostics.iter().any(|d| d.level == Level::Error) {
        return input_error(diagnostics);
    }
    let violations = validate_graph(&graph, orphans);
    let exit_code = u8::from(!violations.is_empty());
    diagnostics.extend(violations.iter().map(Violation::to_diagnostic));
    diagnostics.sort();
    ImpactOutcome {
        intermediate: Some(graph),
        report: Some(report),
        diagnostics,
        exit_code,
        source_identities,
    }
}
