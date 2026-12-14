//! Layered requirement traceability query (`REQ-0133`, `REQ-0141`).

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;

use serde::Serialize;

use crate::check::check_workspace_with_workers;
use crate::error::{Diagnostic, E_CLI};
use crate::manifest::load_manifest;
use crate::report::{CheckReport, ReportRequirement, build_check_report};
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

fn req_node(req: &ReportRequirement, hop: usize, lane: &str) -> TraceNode {
    let kind = req
        .attributes
        .get("kind")
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "req".to_string());
    let description = req
        .attributes
        .get("description")
        .or_else(|| req.attributes.get("text"))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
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

pub fn query_trace(report: &CheckReport, query: &TraceQuery) -> Result<TraceResult, Diagnostic> {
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

    let max_hops = query.depth.max_hops();
    let mut nodes_map: BTreeMap<String, TraceNode> = BTreeMap::new();
    let mut edges_set: BTreeSet<(String, String, String, Option<String>, u32)> = BTreeSet::new();
    let mut edges: Vec<TraceEdge> = Vec::new();
    let mut hidden_upstream: BTreeSet<String> = BTreeSet::new();
    let mut hidden_downstream: BTreeSet<String> = BTreeSet::new();

    nodes_map.insert(focus.id.clone(), req_node(focus, 0, "focus"));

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
                    if !visited.contains(parent_id) {
                        hidden_upstream.insert(parent_id.clone());
                    }
                    continue;
                }
                let next_hop = hop + 1;
                if let Some(&parent) = by_id.get(parent_id.as_str()) {
                    nodes_map
                        .entry(parent.id.clone())
                        .or_insert_with(|| req_node(parent, next_hop, "upstream"));
                    push_edge(
                        curr.id.clone(),
                        parent.id.clone(),
                        "REF",
                        Some(TraceLocation {
                            file: curr.file.clone(),
                            line: curr.line,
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
                    if !visited.contains(child_id) {
                        hidden_downstream.insert(child_id.clone());
                    }
                    continue;
                }
                let next_hop = hop + 1;
                if let Some(&child) = by_id.get(child_id.as_str()) {
                    nodes_map
                        .entry(child.id.clone())
                        .or_insert_with(|| req_node(child, next_hop, "downstream"));
                    push_edge(
                        curr.id.clone(),
                        child.id.clone(),
                        "REF",
                        Some(TraceLocation {
                            file: child.file.clone(),
                            line: child.line,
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
                    owner: None,
                    last_change: None,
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
                add_ev(
                    id,
                    "junit",
                    format!("{}::{} ({})", tc.classname, tc.name, tc.outcome),
                    "JUNIT",
                    String::new(),
                    0,
                    "generated",
                );
            }
        }
    }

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
    let manifest = load_manifest(manifest_path).map_err(|d| vec![d])?;
    let root = manifest_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let outcome = check_workspace_with_workers(root, &manifest, Some(0));
    let Some(report) = build_check_report(&outcome) else {
        return Err(outcome.diagnostics);
    };
    query_trace(&report, query).map_err(|d| vec![d])
}
