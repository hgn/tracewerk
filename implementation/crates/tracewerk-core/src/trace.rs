//! Layered requirement traceability query (`REQ-0133`, `REQ-0141`).

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;

use serde::Serialize;

use crate::check::check_workspace_with_workers;
use crate::error::{Diagnostic, E_CLI};
use crate::manifest::load_manifest;
use crate::model::LinkRole;
use crate::report::{CheckReport, ReportRequirement, build_check_report};
use crate::revision::RevisionWorkspace;
use crate::verdict::VerificationState;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TraceDepth {
    #[default]
    One,
    Two,
    All,
}

impl TraceDepth {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "1" => Some(Self::One),
            "2" => Some(Self::Two),
            "all" => Some(Self::All),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::One => "1",
            Self::Two => "2",
            Self::All => "all",
        }
    }

    fn max_hops(self) -> Option<usize> {
        match self {
            Self::One => Some(1),
            Self::Two => Some(2),
            Self::All => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TraceDirection {
    Upstream,
    Downstream,
    #[default]
    Both,
}

impl TraceDirection {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "upstream" => Some(Self::Upstream),
            "downstream" => Some(Self::Downstream),
            "both" => Some(Self::Both),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Upstream => "upstream",
            Self::Downstream => "downstream",
            Self::Both => "both",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TraceQuery {
    pub focus_id: String,
    pub depth: TraceDepth,
    pub direction: TraceDirection,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TraceLocation {
    pub file: String,
    pub line: u32,
    pub role: String,
    pub editability: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TraceNode {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub description: Option<String>,
    pub owner: Option<String>,
    pub last_change: Option<String>,
    pub group: Option<String>,
    pub verification_state: Option<VerificationState>,
    pub covered: Option<bool>,
    pub hop: usize,
    pub lane: String,
    pub locations: Vec<TraceLocation>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TraceEdge {
    pub source: String,
    pub target: String,
    pub role: String,
    pub location: Option<TraceLocation>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TraceResult {
    pub focus_id: String,
    pub depth: String,
    pub direction: String,
    pub nodes: Vec<TraceNode>,
    pub edges: Vec<TraceEdge>,
    pub hidden_upstream: usize,
    pub hidden_downstream: usize,
}

fn req_node(
    req: &ReportRequirement,
    hop: usize,
    lane: &str,
    desc_by_id: &BTreeMap<&str, &str>,
) -> TraceNode {
    let kind = req
        .attributes
        .get("kind")
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "req".to_string());
    let description = desc_by_id
        .get(req.id.as_str())
        .map(|s| (*s).to_string())
        .or_else(|| {
            req.attributes
                .get("description")
                .or_else(|| req.attributes.get("text"))
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        });
    let owner = req
        .attributes
        .get("owner")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let last_change = req
        .attributes
        .get("last_change")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let group = req
        .attributes
        .get("group")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    TraceNode {
        id: req.id.clone(),
        kind,
        title: req.title.clone(),
        description,
        owner,
        last_change,
        group,
        verification_state: Some(req.verification_state),
        covered: Some(req.covered),
        hop,
        lane: lane.to_string(),
        locations: vec![TraceLocation {
            file: req.file.clone(),
            line: req.line,
            role: "DEF".to_string(),
            editability: "editable".to_string(),
        }],
    }
}

fn insert_hidden_upstream_neighbors(
    req: &ReportRequirement,
    by_id: &BTreeMap<&str, &ReportRequirement>,
    nodes_map: &BTreeMap<String, TraceNode>,
    hidden_upstream: &mut BTreeSet<String>,
) {
    for parent_id in &req.parent_ids {
        if by_id.contains_key(parent_id.as_str()) && !nodes_map.contains_key(parent_id) {
            hidden_upstream.insert(parent_id.clone());
        }
    }
}

fn insert_hidden_downstream_neighbors(
    req: &ReportRequirement,
    by_id: &BTreeMap<&str, &ReportRequirement>,
    nodes_map: &BTreeMap<String, TraceNode>,
    hidden_downstream: &mut BTreeSet<String>,
) {
    for child_id in &req.child_ids {
        if by_id.contains_key(child_id.as_str()) && !nodes_map.contains_key(child_id) {
            hidden_downstream.insert(child_id.clone());
        }
    }
    for loc in &req.arch_links {
        hidden_downstream.insert(format!("ARCH:{}:{}", loc.file, loc.line));
    }
    for loc in &req.impl_links {
        hidden_downstream.insert(format!("IMPL:{}:{}", loc.file, loc.line));
    }
    for loc in &req.ver_static_links {
        hidden_downstream.insert(format!("VER:{}:{}", loc.file, loc.line));
    }
    for tc in &req.ver_tests {
        hidden_downstream.insert(format!("JUNIT:{}::{}", tc.classname, tc.name));
    }
}

pub fn query_trace(report: &CheckReport, query: &TraceQuery) -> Result<TraceResult, Diagnostic> {
    query_trace_with_workspace(report, None, query)
}

pub fn query_trace_with_workspace(
    report: &CheckReport,
    workspace: Option<&RevisionWorkspace>,
    query: &TraceQuery,
) -> Result<TraceResult, Diagnostic> {
    query_trace_expanded_with_workspace(report, workspace, query, &BTreeSet::new())
}

pub fn query_trace_expanded_with_workspace(
    report: &CheckReport,
    workspace: Option<&RevisionWorkspace>,
    query: &TraceQuery,
    expanded_branches: &BTreeSet<String>,
) -> Result<TraceResult, Diagnostic> {
    let by_id: BTreeMap<&str, &ReportRequirement> = report
        .requirements
        .iter()
        .map(|r| (r.id.as_str(), r))
        .collect();
    let Some(&focus) = by_id.get(query.focus_id.as_str()) else {
        return Err(Diagnostic::error(
            E_CLI,
            None,
            None,
            format!("unknown requirement ID '{}'", query.focus_id),
        ));
    };

    let mut desc_by_id: BTreeMap<&str, &str> = BTreeMap::new();
    let mut ref_locs: BTreeMap<(&str, &str), (&str, u32)> = BTreeMap::new();
    let mut junit_locs: BTreeMap<(&str, &str), (&str, u32)> = BTreeMap::new();
    if let Some(ws) = workspace {
        let intermediate = &ws.0;
        for req in &intermediate.requirements {
            let desc = req.description.trim();
            if !desc.is_empty() {
                desc_by_id.entry(req.id.as_str()).or_insert(desc);
            }
        }
        for link in &intermediate.links {
            if link.role == LinkRole::Ref
                && let Some(src) = link.source_id.as_deref()
            {
                ref_locs
                    .entry((src, link.target_id.as_str()))
                    .or_insert((link.file.as_str(), link.line));
            }
        }
        for tr in &intermediate.test_results {
            junit_locs
                .entry((tr.classname.as_str(), tr.name.as_str()))
                .or_insert((tr.file.as_str(), tr.line));
        }
    }

    let max_hops = query.depth.max_hops();
    let mut nodes_map: BTreeMap<String, TraceNode> = BTreeMap::new();
    let mut edges_set: BTreeSet<(String, String, String, Option<String>, u32)> = BTreeSet::new();
    let mut edges: Vec<TraceEdge> = Vec::new();
    let mut hidden_upstream: BTreeSet<String> = BTreeSet::new();
    let mut hidden_downstream: BTreeSet<String> = BTreeSet::new();

    nodes_map.insert(focus.id.clone(), req_node(focus, 0, "focus", &desc_by_id));

    let mut push_edge = |source: String, target: String, role: &str, loc: Option<TraceLocation>| {
        let key = (
            source.clone(),
            target.clone(),
            role.to_string(),
            loc.as_ref().map(|l| l.file.clone()),
            loc.as_ref().map_or(0, |l| l.line),
        );
        if edges_set.insert(key) {
            edges.push(TraceEdge {
                source,
                target,
                role: role.to_string(),
                location: loc,
            });
        }
    };

    if matches!(
        query.direction,
        TraceDirection::Upstream | TraceDirection::Both
    ) {
        let mut visited: BTreeSet<String> = BTreeSet::from([focus.id.clone()]);
        let mut queue: VecDeque<(String, usize)> = VecDeque::from([(focus.id.clone(), 0)]);
        while let Some((curr_id, hop)) = queue.pop_front() {
            let Some(&curr) = by_id.get(curr_id.as_str()) else {
                continue;
            };
            for parent_id in &curr.parent_ids {
                if max_hops.is_some_and(|m| hop >= m) {
                    if by_id.contains_key(parent_id.as_str()) && !visited.contains(parent_id) {
                        hidden_upstream.insert(parent_id.clone());
                    }
                    continue;
                }
                let next_hop = hop + 1;
                if let Some(&parent) = by_id.get(parent_id.as_str()) {
                    nodes_map
                        .entry(parent.id.clone())
                        .or_insert_with(|| req_node(parent, next_hop, "upstream", &desc_by_id));
                    let (ref_file, ref_line) = ref_locs
                        .get(&(curr.id.as_str(), parent.id.as_str()))
                        .map_or_else(
                            || (curr.file.clone(), curr.line),
                            |(f, l)| ((*f).to_string(), *l),
                        );
                    push_edge(
                        curr.id.clone(),
                        parent.id.clone(),
                        "REF",
                        Some(TraceLocation {
                            file: ref_file,
                            line: ref_line,
                            role: "REF".to_string(),
                            editability: "editable".to_string(),
                        }),
                    );
                    if visited.insert(parent.id.clone()) {
                        queue.push_back((parent.id.clone(), next_hop));
                    }
                }
            }
        }
    }

    if matches!(
        query.direction,
        TraceDirection::Downstream | TraceDirection::Both
    ) {
        let mut visited: BTreeSet<String> = BTreeSet::from([focus.id.clone()]);
        let mut queue: VecDeque<(String, usize)> = VecDeque::from([(focus.id.clone(), 0)]);
        while let Some((curr_id, hop)) = queue.pop_front() {
            let Some(&curr) = by_id.get(curr_id.as_str()) else {
                continue;
            };
            let ev_hop = hop + 1;
            let include_evidence = max_hops.is_none_or(|m| ev_hop <= m);

            for child_id in &curr.child_ids {
                if max_hops.is_some_and(|m| hop >= m) {
                    if by_id.contains_key(child_id.as_str()) && !visited.contains(child_id) {
                        hidden_downstream.insert(child_id.clone());
                    }
                    continue;
                }
                let next_hop = hop + 1;
                if let Some(&child) = by_id.get(child_id.as_str()) {
                    nodes_map
                        .entry(child.id.clone())
                        .or_insert_with(|| req_node(child, next_hop, "downstream", &desc_by_id));
                    let (ref_file, ref_line) = ref_locs
                        .get(&(child.id.as_str(), curr.id.as_str()))
                        .map_or_else(
                            || (child.file.clone(), child.line),
                            |(f, l)| ((*f).to_string(), *l),
                        );
                    push_edge(
                        curr.id.clone(),
                        child.id.clone(),
                        "REF",
                        Some(TraceLocation {
                            file: ref_file,
                            line: ref_line,
                            role: "REF".to_string(),
                            editability: "editable".to_string(),
                        }),
                    );
                    if visited.insert(child.id.clone()) {
                        queue.push_back((child.id.clone(), next_hop));
                    }
                }
            }

            let mut add_ev = |id: String,
                              kind: &str,
                              title: String,
                              role: &str,
                              file: String,
                              line: u32,
                              editability: &str| {
                if !include_evidence {
                    hidden_downstream.insert(id);
                    return;
                }
                let (owner, last_change) = workspace
                    .and_then(|ws| ws.manifest())
                    .map(|m| crate::provenance::artifact_owner_and_change_from_manifest(m, &file))
                    .unwrap_or((None, None));
                let loc = TraceLocation {
                    file,
                    line,
                    role: role.to_string(),
                    editability: editability.to_string(),
                };
                nodes_map.entry(id.clone()).or_insert_with(|| TraceNode {
                    id: id.clone(),
                    kind: kind.to_string(),
                    title,
                    description: None,
                    owner,
                    last_change,
                    group: None,
                    verification_state: None,
                    covered: None,
                    hop: ev_hop,
                    lane: kind.to_string(),
                    locations: vec![loc.clone()],
                });
                push_edge(curr.id.clone(), id, role, Some(loc));
            };

            for loc in &curr.arch_links {
                let id = format!("ARCH:{}:{}", loc.file, loc.line);
                add_ev(
                    id,
                    "arch",
                    loc.file.clone(),
                    "ARCH",
                    loc.file.clone(),
                    loc.line,
                    "editable",
                );
            }
            for loc in &curr.impl_links {
                let id = format!("IMPL:{}:{}", loc.file, loc.line);
                add_ev(
                    id,
                    "impl",
                    loc.file.clone(),
                    "IMPL",
                    loc.file.clone(),
                    loc.line,
                    "editable",
                );
            }
            for loc in &curr.ver_static_links {
                let id = format!("VER:{}:{}", loc.file, loc.line);
                add_ev(
                    id,
                    "ver",
                    loc.file.clone(),
                    "VER",
                    loc.file.clone(),
                    loc.line,
                    "editable",
                );
            }
            for tc in &curr.ver_tests {
                let id = format!("JUNIT:{}::{}", tc.classname, tc.name);
                let (junit_file, junit_line) = junit_locs
                    .get(&(tc.classname.as_str(), tc.name.as_str()))
                    .map_or_else(|| (String::new(), 0), |(f, l)| ((*f).to_string(), *l));
                add_ev(
                    id,
                    "junit",
                    format!("{}::{} ({})", tc.classname, tc.name, tc.outcome),
                    "JUNIT",
                    junit_file,
                    junit_line,
                    "generated",
                );
            }
        }
    }

    if !expanded_branches.is_empty() {
        let mut expanded_done: BTreeSet<String> = BTreeSet::new();
        loop {
            let next_branches: Vec<String> = expanded_branches
                .iter()
                .filter(|id| nodes_map.contains_key(*id) && !expanded_done.contains(*id))
                .cloned()
                .collect();
            if next_branches.is_empty() {
                break;
            }
            for branch_id in next_branches {
                expanded_done.insert(branch_id.clone());
                let Some(&branch_req) = by_id.get(branch_id.as_str()) else {
                    continue;
                };
                let branch_hop = nodes_map.get(&branch_id).map_or(0, |n| n.hop);
                let next_hop = branch_hop + 1;

                if matches!(
                    query.direction,
                    TraceDirection::Upstream | TraceDirection::Both
                ) {
                    for parent_id in &branch_req.parent_ids {
                        if let Some(&parent) = by_id.get(parent_id.as_str()) {
                            nodes_map.entry(parent.id.clone()).or_insert_with(|| {
                                req_node(parent, next_hop, "upstream", &desc_by_id)
                            });
                            let (ref_file, ref_line) = ref_locs
                                .get(&(branch_req.id.as_str(), parent.id.as_str()))
                                .map_or_else(
                                    || (branch_req.file.clone(), branch_req.line),
                                    |(f, l)| ((*f).to_string(), *l),
                                );
                            push_edge(
                                branch_req.id.clone(),
                                parent.id.clone(),
                                "REF",
                                Some(TraceLocation {
                                    file: ref_file,
                                    line: ref_line,
                                    role: "REF".to_string(),
                                    editability: "editable".to_string(),
                                }),
                            );
                            insert_hidden_upstream_neighbors(
                                parent,
                                &by_id,
                                &nodes_map,
                                &mut hidden_upstream,
                            );
                            if matches!(
                                query.direction,
                                TraceDirection::Downstream | TraceDirection::Both
                            ) {
                                insert_hidden_downstream_neighbors(
                                    parent,
                                    &by_id,
                                    &nodes_map,
                                    &mut hidden_downstream,
                                );
                            }
                        }
                    }
                }

                if matches!(
                    query.direction,
                    TraceDirection::Downstream | TraceDirection::Both
                ) {
                    for child_id in &branch_req.child_ids {
                        if let Some(&child) = by_id.get(child_id.as_str()) {
                            nodes_map.entry(child.id.clone()).or_insert_with(|| {
                                req_node(child, next_hop, "downstream", &desc_by_id)
                            });
                            let (ref_file, ref_line) = ref_locs
                                .get(&(child.id.as_str(), branch_req.id.as_str()))
                                .map_or_else(
                                    || (child.file.clone(), child.line),
                                    |(f, l)| ((*f).to_string(), *l),
                                );
                            push_edge(
                                branch_req.id.clone(),
                                child.id.clone(),
                                "REF",
                                Some(TraceLocation {
                                    file: ref_file,
                                    line: ref_line,
                                    role: "REF".to_string(),
                                    editability: "editable".to_string(),
                                }),
                            );
                            insert_hidden_downstream_neighbors(
                                child,
                                &by_id,
                                &nodes_map,
                                &mut hidden_downstream,
                            );
                            if matches!(
                                query.direction,
                                TraceDirection::Upstream | TraceDirection::Both
                            ) {
                                insert_hidden_upstream_neighbors(
                                    child,
                                    &by_id,
                                    &nodes_map,
                                    &mut hidden_upstream,
                                );
                            }
                        }
                    }

                    let mut add_branch_ev =
                        |id: String,
                         kind: &str,
                         title: String,
                         role: &str,
                         file: String,
                         line: u32,
                         editability: &str| {
                            let (owner, last_change) = workspace
                                .and_then(|ws| ws.manifest())
                                .map(|m| {
                                    crate::provenance::artifact_owner_and_change_from_manifest(
                                        m, &file,
                                    )
                                })
                                .unwrap_or((None, None));
                            let loc = TraceLocation {
                                file,
                                line,
                                role: role.to_string(),
                                editability: editability.to_string(),
                            };
                            nodes_map.entry(id.clone()).or_insert_with(|| TraceNode {
                                id: id.clone(),
                                kind: kind.to_string(),
                                title,
                                description: None,
                                owner,
                                last_change,
                                group: None,
                                verification_state: None,
                                covered: None,
                                hop: next_hop,
                                lane: kind.to_string(),
                                locations: vec![loc.clone()],
                            });
                            push_edge(branch_req.id.clone(), id, role, Some(loc));
                        };

                    for loc in &branch_req.arch_links {
                        add_branch_ev(
                            format!("ARCH:{}:{}", loc.file, loc.line),
                            "arch",
                            loc.file.clone(),
                            "ARCH",
                            loc.file.clone(),
                            loc.line,
                            "editable",
                        );
                    }
                    for loc in &branch_req.impl_links {
                        add_branch_ev(
                            format!("IMPL:{}:{}", loc.file, loc.line),
                            "impl",
                            loc.file.clone(),
                            "IMPL",
                            loc.file.clone(),
                            loc.line,
                            "editable",
                        );
                    }
                    for loc in &branch_req.ver_static_links {
                        add_branch_ev(
                            format!("VER:{}:{}", loc.file, loc.line),
                            "ver",
                            loc.file.clone(),
                            "VER",
                            loc.file.clone(),
                            loc.line,
                            "editable",
                        );
                    }
                    for tc in &branch_req.ver_tests {
                        let (junit_file, junit_line) = junit_locs
                            .get(&(tc.classname.as_str(), tc.name.as_str()))
                            .map_or_else(|| (String::new(), 0), |(f, l)| ((*f).to_string(), *l));
                        add_branch_ev(
                            format!("JUNIT:{}::{}", tc.classname, tc.name),
                            "junit",
                            format!("{}::{} ({})", tc.classname, tc.name, tc.outcome),
                            "JUNIT",
                            junit_file,
                            junit_line,
                            "generated",
                        );
                    }
                }
            }
        }
    }

    hidden_upstream.retain(|id| !nodes_map.contains_key(id));
    hidden_downstream.retain(|id| !nodes_map.contains_key(id));

    edges.sort_by(|a, b| {
        a.source
            .cmp(&b.source)
            .then_with(|| a.target.cmp(&b.target))
            .then_with(|| a.role.cmp(&b.role))
    });

    Ok(TraceResult {
        focus_id: focus.id.clone(),
        depth: query.depth.as_str().to_string(),
        direction: query.direction.as_str().to_string(),
        nodes: nodes_map.into_values().collect(),
        edges,
        hidden_upstream: hidden_upstream.len(),
        hidden_downstream: hidden_downstream.len(),
    })
}

pub fn query_trace_workspace(
    manifest_path: &Path,
    query: &TraceQuery,
) -> Result<TraceResult, Vec<Diagnostic>> {
    query_trace_expanded_workspace(manifest_path, query, &BTreeSet::new())
}

pub fn query_trace_expanded_workspace(
    manifest_path: &Path,
    query: &TraceQuery,
    expanded_branches: &BTreeSet<String>,
) -> Result<TraceResult, Vec<Diagnostic>> {
    let manifest = load_manifest(manifest_path).map_err(|d| vec![d])?;
    let root = manifest_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let outcome = check_workspace_with_workers(root, &manifest, Some(0));
    let Some(report) = build_check_report(&outcome) else {
        return Err(outcome.diagnostics);
    };
    let workspace = RevisionWorkspace::from_check_with_manifest(outcome, root, &manifest);
    query_trace_expanded_with_workspace(&report, workspace.as_ref(), query, expanded_branches)
        .map_err(|d| vec![d])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coverage::Location;
    use crate::report::ReportSummary;
    use crate::verdict::VerificationState;

    fn req(id: &str, parents: &[&str], children: &[&str]) -> ReportRequirement {
        ReportRequirement {
            id: id.to_string(),
            title: id.to_string(),
            status: "active".to_string(),
            coverage_rule: "all".to_string(),
            covered: true,
            verification_state: VerificationState::Verified,
            note: String::new(),
            attributes: BTreeMap::new(),
            file: "reqs.md".to_string(),
            line: 1,
            origin: "workspace".to_string(),
            parent_ids: parents.iter().map(|s| (*s).to_string()).collect(),
            child_ids: children.iter().map(|s| (*s).to_string()).collect(),
            arch_links: Vec::new(),
            impl_links: Vec::new(),
            ver_static_links: Vec::new(),
            ver_tests: Vec::new(),
        }
    }

    #[test]
    fn expanded_parent_counts_omitted_downstream_neighbors_in_both_direction() {
        let mut grandparent = req("GP", &[], &["PARENT", "SIBLING"]);
        grandparent.arch_links.push(Location {
            file: "arch.md".to_string(),
            line: 10,
            origin: "workspace".to_string(),
        });
        let parent = req("PARENT", &["GP"], &["FOCUS"]);
        let sibling = req("SIBLING", &["GP"], &[]);
        let focus = req("FOCUS", &["PARENT"], &[]);

        let report = CheckReport {
            schema_version: 1,
            status: "pass",
            gate_mode: "strict",
            coverage_threshold: 100.0,
            summary: ReportSummary {
                total: 4,
                active: 4,
                waived: 0,
                deprecated: 0,
                covered: 4,
                uncovered: 0,
                coverage_percent: 100.0,
            },
            requirements: vec![grandparent, parent, sibling, focus],
            violations: Vec::new(),
            warnings: Vec::new(),
        };

        let result = query_trace_expanded_with_workspace(
            &report,
            None,
            &TraceQuery {
                focus_id: "FOCUS".to_string(),
                depth: TraceDepth::One,
                direction: TraceDirection::Both,
            },
            &BTreeSet::from(["PARENT".to_string()]),
        )
        .expect("expanded trace");

        assert!(result.nodes.iter().any(|n| n.id == "GP"));
        assert!(!result.nodes.iter().any(|n| n.id == "SIBLING"));
        assert_eq!(result.hidden_upstream, 0);
        // GP has SIBLING (child) and ARCH:arch.md:10 (evidence) omitted from visible nodes.
        assert_eq!(result.hidden_downstream, 2);
    }

    #[test]
    fn expanded_branch_counts_omitted_downstream_neighbors_for_visible_two_hop_parent() {
        let mut grandparent = req("GP", &[], &["PARENT", "SIBLING"]);
        grandparent.arch_links.push(Location {
            file: "arch.md".to_string(),
            line: 10,
            origin: "workspace".to_string(),
        });
        let parent = req("PARENT", &["GP"], &["FOCUS"]);
        let sibling = req("SIBLING", &["GP"], &[]);
        let focus = req("FOCUS", &["PARENT"], &[]);

        let report = CheckReport {
            schema_version: 1,
            status: "pass",
            gate_mode: "strict",
            coverage_threshold: 100.0,
            summary: ReportSummary {
                total: 4,
                active: 4,
                waived: 0,
                deprecated: 0,
                covered: 4,
                uncovered: 0,
                coverage_percent: 100.0,
            },
            requirements: vec![grandparent, parent, sibling, focus],
            violations: Vec::new(),
            warnings: Vec::new(),
        };

        let result = query_trace_expanded_with_workspace(
            &report,
            None,
            &TraceQuery {
                focus_id: "FOCUS".to_string(),
                depth: TraceDepth::Two,
                direction: TraceDirection::Both,
            },
            &BTreeSet::from(["PARENT".to_string()]),
        )
        .expect("expanded trace");

        assert!(result.nodes.iter().any(|n| n.id == "GP"));
        assert!(!result.nodes.iter().any(|n| n.id == "SIBLING"));
        assert_eq!(result.hidden_upstream, 0);
        // GP is already visible at two hops; expanding PARENT must still count SIBLING and ARCH.
        assert_eq!(result.hidden_downstream, 2);
    }
}
