//! Requirement category tree, scoped filtering, and verification-health roll-ups (`REQ-0130`, `REQ-0131`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;

use crate::check::check_workspace_with_workers;
use crate::error::Diagnostic;
use crate::manifest::load_manifest;
use crate::report::{CheckReport, ReportRequirement, build_check_report};
use crate::verdict::VerificationState;

pub const UNCATEGORIZED_PATH: &str = "Uncategorized";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CategoryQuery {
    pub group: Option<String>,
    pub descendants: bool,
    pub search: Option<String>,
    pub health: Option<String>,
    pub kind: Option<String>,
    pub page: Option<usize>,
    pub page_size: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CategoryBranch {
    pub path: String,
    pub label: String,
    pub description: Option<String>,
    pub member_count: usize,
    pub verification_states: BTreeMap<String, usize>,
    pub children: Vec<CategoryBranch>,
    pub member_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CategoryRow {
    pub id: String,
    pub title: String,
    pub group: Option<String>,
    pub kind: String,
    pub status: String,
    pub covered: bool,
    pub verification_state: VerificationState,
    pub file: String,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CategoriesResult {
    pub grouped: bool,
    pub branches: Vec<CategoryBranch>,
    pub total_rows: usize,
    pub page: usize,
    pub page_size: usize,
    pub rows: Vec<CategoryRow>,
}

struct BranchAccum<'a> {
    member_ids: BTreeSet<&'a str>,
    states: BTreeMap<&'a str, VerificationState>,
    children: BTreeSet<String>,
}

impl<'a> BranchAccum<'a> {
    fn new() -> Self {
        Self {
            member_ids: BTreeSet::new(),
            states: BTreeMap::new(),
            children: BTreeSet::new(),
        }
    }
}

fn requirement_group(req: &ReportRequirement) -> Option<&str> {
    req.attributes
        .get("group")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
}

fn requirement_kind(req: &ReportRequirement) -> &str {
    req.attributes
        .get("kind")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("REQ")
}

fn build_branch(
    path: &str,
    accum_map: &BTreeMap<String, BranchAccum<'_>>,
    groups: &BTreeMap<String, String>,
) -> CategoryBranch {
    let accum = &accum_map[path];
    let mut verification_states = BTreeMap::new();
    for state in accum.states.values() {
        *verification_states
            .entry(state.label().to_string())
            .or_insert(0) += 1;
    }
    let label = path.rsplit(':').next().unwrap_or(path).to_string();
    let children = accum
        .children
        .iter()
        .map(|child_path| build_branch(child_path, accum_map, groups))
        .collect();
    CategoryBranch {
        path: path.to_string(),
        label,
        description: groups.get(path).cloned(),
        member_count: accum.member_ids.len(),
        verification_states,
        children,
        member_ids: accum
            .member_ids
            .iter()
            .map(|id| (*id).to_string())
            .collect(),
    }
}

fn build_branches(
    requirements: &[&ReportRequirement],
    grouped: bool,
    groups: &BTreeMap<String, String>,
) -> Vec<CategoryBranch> {
    if !grouped {
        return Vec::new();
    }

    let mut accum_map: BTreeMap<String, BranchAccum<'_>> = BTreeMap::new();
    let mut top_level: BTreeSet<String> = BTreeSet::new();
    let mut has_uncategorized = false;

    for &req in requirements {
        if let Some(group_path) = requirement_group(req) {
            let mut prefix = String::new();
            let mut prev_prefix: Option<String> = None;
            for segment in group_path.split(':') {
                if segment.is_empty() {
                    continue;
                }
                if !prefix.is_empty() {
                    prefix.push(':');
                }
                prefix.push_str(segment);

                let entry = accum_map
                    .entry(prefix.clone())
                    .or_insert_with(BranchAccum::new);
                entry.member_ids.insert(req.id.as_str());
                entry.states.insert(req.id.as_str(), req.verification_state);

                if let Some(parent) = prev_prefix.as_ref() {
                    if let Some(parent_entry) = accum_map.get_mut(parent) {
                        parent_entry.children.insert(prefix.clone());
                    }
                } else {
                    top_level.insert(prefix.clone());
                }
                prev_prefix = Some(prefix.clone());
            }
        } else {
            has_uncategorized = true;
            let entry = accum_map
                .entry(UNCATEGORIZED_PATH.to_string())
                .or_insert_with(BranchAccum::new);
            entry.member_ids.insert(req.id.as_str());
            entry.states.insert(req.id.as_str(), req.verification_state);
        }
    }

    let mut branches: Vec<CategoryBranch> = top_level
        .into_iter()
        .map(|path| build_branch(&path, &accum_map, groups))
        .collect();
    if has_uncategorized {
        branches.push(build_branch(UNCATEGORIZED_PATH, &accum_map, groups));
    }

    branches
}

fn matches_group(req: &ReportRequirement, target: &str, descendants: bool) -> bool {
    let group = requirement_group(req);
    if target == UNCATEGORIZED_PATH {
        return group.is_none();
    }
    let Some(group_path) = group else {
        return false;
    };
    if group_path == target {
        return true;
    }
    descendants
        && group_path.len() > target.len()
        && group_path.starts_with(target)
        && group_path.as_bytes()[target.len()] == b':'
}

fn matches_search(req: &ReportRequirement, query_lower: &str) -> bool {
    if query_lower.is_empty() {
        return true;
    }
    req.id.to_lowercase().contains(query_lower)
        || req.title.to_lowercase().contains(query_lower)
        || requirement_group(req).is_some_and(|g| g.to_lowercase().contains(query_lower))
}

fn matches_health_filter(req: &ReportRequirement, filter: &str) -> bool {
    if filter.eq_ignore_ascii_case("uncovered") {
        !req.covered && req.status != "deprecated"
    } else if filter.eq_ignore_ascii_case("covered") {
        req.covered
    } else if filter.eq_ignore_ascii_case("passed") {
        req.ver_tests.iter().any(|tc| tc.outcome == "passed")
    } else {
        req.verification_state.label().eq_ignore_ascii_case(filter)
    }
}

pub fn query_categories(
    report: &CheckReport,
    groups: &BTreeMap<String, String>,
    query: &CategoryQuery,
) -> CategoriesResult {
    let grouped = report
        .requirements
        .iter()
        .any(|r| requirement_group(r).is_some());

    let group_filter = query
        .group
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let search_lower = query
        .search
        .as_deref()
        .map(|s| s.trim().to_lowercase())
        .unwrap_or_default();
    let health_filter = query
        .health
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let kind_filter = query
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let matching: Vec<&ReportRequirement> = report
        .requirements
        .iter()
        .filter(|req| {
            group_filter.is_none_or(|g| matches_group(req, g, query.descendants))
                && matches_search(req, &search_lower)
                && health_filter.is_none_or(|h| matches_health_filter(req, h))
                && kind_filter.is_none_or(|k| requirement_kind(req).eq_ignore_ascii_case(k))
        })
        .collect();

    let branches = build_branches(&matching, grouped, groups);

    let mut filtered: Vec<CategoryRow> = matching
        .into_iter()
        .map(|req| CategoryRow {
            id: req.id.clone(),
            title: req.title.clone(),
            group: requirement_group(req).map(str::to_string),
            kind: requirement_kind(req).to_string(),
            status: req.status.clone(),
            covered: req.covered,
            verification_state: req.verification_state,
            file: req.file.clone(),
            line: req.line,
        })
        .collect();

    let total_rows = filtered.len();
    let (page, page_size, rows) = if query.page.is_some() || query.page_size.is_some() {
        let page = query.page.unwrap_or(1).max(1);
        let page_size = query.page_size.unwrap_or(25).max(1);
        let start = (page - 1).saturating_mul(page_size);
        let rows = if start < filtered.len() {
            let end = (start + page_size).min(filtered.len());
            filtered.drain(start..end).collect()
        } else {
            Vec::new()
        };
        (page, page_size, rows)
    } else {
        (1, total_rows, filtered)
    };

    CategoriesResult {
        grouped,
        branches,
        total_rows,
        page,
        page_size,
        rows,
    }
}

pub fn query_categories_workspace(
    manifest_path: &Path,
    query: &CategoryQuery,
) -> Result<CategoriesResult, Vec<Diagnostic>> {
    let manifest = load_manifest(manifest_path).map_err(|d| vec![d])?;
    let root = manifest_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let outcome = check_workspace_with_workers(root, &manifest, Some(0));
    let Some(report) = build_check_report(&outcome) else {
        return Err(outcome.diagnostics);
    };
    Ok(query_categories(&report, &manifest.groups, query))
}
