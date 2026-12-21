//! Actionable repair queue query (`REQ-0135`, `REQ-0136`, `REQ-0138`, `REQ-0141`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;

use crate::check::check_workspace_with_workers;
use crate::error::Diagnostic;
use crate::manifest::load_manifest;
use crate::provenance::{ProvenanceIndex, requirement_owner_and_change};
use crate::report::{CheckReport, ReportRequirement, build_check_report};
use crate::revision::RevisionWorkspace;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RepairGroupBy {
    #[default]
    CauseCategory,
    Source,
}

impl RepairGroupBy {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "cause-category" => Some(Self::CauseCategory),
            "source" => Some(Self::Source),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::CauseCategory => "cause-category",
            Self::Source => "source",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RepairsQuery {
    pub search: Option<String>,
    pub category: Option<String>,
    pub group_by: RepairGroupBy,
    pub page: Option<usize>,
    pub page_size: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RepairLocation {
    pub file: String,
    pub line: u32,
    pub role: String,
    pub editability: String,
    pub owner: Option<String>,
    pub last_change: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RepairItem {
    pub code: String,
    pub category: String,
    pub raw_message: String,
    pub target_id: Option<String>,
    pub title: Option<String>,
    pub group: Option<String>,
    pub testcase: Option<String>,
    pub owner: Option<String>,
    pub last_change: Option<String>,
    pub report_reason: Option<String>,
    pub missing_role: Option<String>,
    pub cause: String,
    pub impact: String,
    pub steps: Vec<String>,
    pub locations: Vec<RepairLocation>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RepairsResult {
    pub total_items: usize,
    pub page: usize,
    pub page_size: usize,
    pub group_by: String,
    pub counts_by_category: BTreeMap<String, usize>,
    pub items: Vec<RepairItem>,
}

fn req_group(req: &ReportRequirement) -> Option<String> {
    req.attributes
        .get("group")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn make_location(
    index: &ProvenanceIndex<'_>,
    file: String,
    line: u32,
    role: &str,
    editability: Option<&str>,
) -> RepairLocation {
    let (owner, last_change) = index.artifact_owner_and_change(&file);
    let editability = editability.unwrap_or_else(|| index.editability(&file));
    RepairLocation {
        file,
        line,
        role: role.to_string(),
        editability: editability.to_string(),
        owner,
        last_change,
    }
}

fn make_def_location(
    index: &ProvenanceIndex<'_>,
    req: &ReportRequirement,
    req_owner: &Option<String>,
    req_last_change: &Option<String>,
) -> RepairLocation {
    let (file_owner, file_change) = index.artifact_owner_and_change(&req.file);
    RepairLocation {
        file: req.file.clone(),
        line: req.line,
        role: "DEF".to_string(),
        editability: "editable".to_string(),
        owner: file_owner.or_else(|| req_owner.clone()),
        last_change: file_change.or_else(|| req_last_change.clone()),
    }
}

fn uncovered_child_chain<'a>(
    root: &ReportRequirement,
    by_id: &BTreeMap<&str, &'a ReportRequirement>,
) -> Vec<&'a ReportRequirement> {
    let mut visited = BTreeSet::new();
    visited.insert(root.id.as_str());
    let mut chain = Vec::new();
    let mut stack: Vec<&str> = root.child_ids.iter().rev().map(String::as_str).collect();
    while let Some(child_id) = stack.pop() {
        let Some(&child) = by_id.get(child_id) else {
            continue;
        };
        if child.status == "deprecated" || child.covered || !visited.insert(child.id.as_str()) {
            continue;
        }
        chain.push(child);
        for next in child.child_ids.iter().rev() {
            stack.push(next.as_str());
        }
    }
    chain
}

fn sort_locations(locs: &mut Vec<RepairLocation>) {
    locs.sort_by(|a, b| {
        a.file
            .cmp(&b.file)
            .then_with(|| a.line.cmp(&b.line))
            .then_with(|| a.role.cmp(&b.role))
    });
    locs.dedup_by(|a, b| a.file == b.file && a.line == b.line && a.role == b.role);
}

pub fn query_repairs(report: &CheckReport, query: &RepairsQuery) -> RepairsResult {
    query_repairs_with_workspace(report, None, query)
}

pub fn query_repairs_with_workspace(
    report: &CheckReport,
    workspace: Option<&RevisionWorkspace>,
    query: &RepairsQuery,
) -> RepairsResult {
    let mut index = ProvenanceIndex::build(workspace);
    let by_id: BTreeMap<&str, &ReportRequirement> = report
        .requirements
        .iter()
        .map(|r| (r.id.as_str(), r))
        .collect();
    let mut items: Vec<RepairItem> = Vec::new();

    for v in &report.violations {
        if v.code == crate::error::E_TEST_FAILED {
            continue;
        }
        let target_req = v.target_id.as_deref().and_then(|id| by_id.get(id).copied());
        let (owner, last_change) = target_req
            .map(requirement_owner_and_change)
            .unwrap_or((None, None));
        let is_generated = !v.file.is_empty() && index.editability(&v.file) == "generated";
        let mut locations = Vec::new();
        if !v.file.is_empty() {
            let role = if is_generated { "JUNIT" } else { "SOURCE" };
            locations.push(make_location(&index, v.file.clone(), v.line, role, None));
        }

        let target_label = v.target_id.as_deref().unwrap_or("unknown");
        let (cause, impact, steps) = if v.code == crate::error::E_UNRESOLVED_REF {
            if is_generated || v.message.starts_with("testcase ") {
                (
                    format!(
                        "Generated JUnit testcase at {}:{} references missing requirement {target_label}. Check source selection in tracewerk.toml or restore the missing requirement definition.",
                        v.file, v.line
                    ),
                    format!(
                        "Testcase targets undefined requirement {target_label}, leaving verification unlinked."
                    ),
                    vec![
                        format!(
                            "Inspect {}:{} to identify the testcase targeting {target_label}.",
                            v.file, v.line
                        ),
                        format!(
                            "Update the testcase's TW_VER_{target_label} token in its editable test source, check source selection in tracewerk.toml, or define TW:DEF:{target_label}."
                        ),
                        "Regenerate the JUnit report and run Reload (Ctrl+R) to recheck the workspace."
                            .to_string(),
                    ],
                )
            } else {
                (
                    format!(
                        "Unresolved REF to missing ID {target_label} at {}:{}. Run a source selection check in tracewerk.toml or add the missing definition.",
                        v.file, v.line
                    ),
                    format!(
                        "Traceability graph has a dangling reference to missing requirement {target_label}."
                    ),
                    vec![
                        format!(
                            "Open {}:{} and verify the TW:REF:{target_label} token.",
                            v.file, v.line
                        ),
                        format!(
                            "Check source selection in tracewerk.toml or define TW:DEF:{target_label}."
                        ),
                        "Run Reload (Ctrl+R) to recheck the workspace.".to_string(),
                    ],
                )
            }
        } else if v.code == crate::error::E_DUPLICATE_DEF {
            if let Some(req) = target_req {
                locations.push(make_def_location(&index, req, &owner, &last_change));
            }
            sort_locations(&mut locations);
            (
                format!(
                    "Duplicate definition for {target_label} at {}:{}; both definition locations are listed.",
                    v.file, v.line
                ),
                format!(
                    "Requirement {target_label} is ambiguous until duplicate definitions are resolved."
                ),
                vec![
                    format!("Compare both definition locations for {target_label}."),
                    format!("Remove or re-ID the duplicate TW:DEF:{target_label} token."),
                    "Run Reload (Ctrl+R) to recheck the workspace.".to_string(),
                ],
            )
        } else {
            (
                format!("Structural finding ({}): {}", v.code, v.message),
                "Workspace traceability integrity is violated.".to_string(),
                vec![
                    "Open the reported source location.".to_string(),
                    "Fix the invalid or missing reference token or duplicate definition."
                        .to_string(),
                    "Run Reload (Ctrl+R) to recheck.".to_string(),
                ],
            )
        };

        items.push(RepairItem {
            code: v.code.clone(),
            category: "structural_finding".to_string(),
            raw_message: v.message.clone(),
            target_id: v.target_id.clone(),
            title: v
                .target_title
                .clone()
                .or_else(|| target_req.map(|r| r.title.clone())),
            group: target_req.and_then(req_group),
            testcase: None,
            owner,
            last_change,
            report_reason: None,
            missing_role: None,
            cause,
            impact,
            steps,
            locations,
        });
    }

    for w in &report.warnings {
        let mut locations = Vec::new();
        if !w.file.is_empty() {
            let role = if index.editability(&w.file) == "generated" {
                "JUNIT"
            } else {
                "SOURCE"
            };
            locations.push(make_location(&index, w.file.clone(), 1, role, None));
        }
        items.push(RepairItem {
            code: w.code.clone(),
            category: "structural_finding".to_string(),
            raw_message: w.message.clone(),
            target_id: None,
            title: None,
            group: None,
            testcase: None,
            owner: None,
            last_change: None,
            report_reason: None,
            missing_role: None,
            cause: format!("Warning ({}): {}", w.code, w.message),
            impact: "Workspace diagnostics reported a warning.".to_string(),
            steps: vec![
                "Inspect the reported file or configuration.".to_string(),
                "Resolve the warning condition and Reload to recheck.".to_string(),
            ],
            locations,
        });
    }

    for req in &report.requirements {
        let group = req_group(req);
        let (req_owner, req_last_change) = requirement_owner_and_change(req);

        for tc in &req.ver_tests {
            if tc.outcome != "failed" && tc.outcome != "skipped" {
                continue;
            }
            let tc_id = if tc.classname.is_empty() {
                tc.name.clone()
            } else {
                format!("{}::{}", tc.classname, tc.name)
            };
            let junit_info = index.junit_case(&tc.classname, &tc.name).cloned();
            let report_reason = junit_info.as_ref().and_then(|i| i.reason.clone());
            let mut locations = Vec::new();
            if let Some(info) = junit_info {
                locations.push(make_location(
                    &index,
                    info.file,
                    info.line,
                    "JUNIT",
                    Some("generated"),
                ));
            }
            if let Some(src_loc) = index.find_testcase_source(req, &tc.name) {
                locations.push(RepairLocation {
                    file: src_loc.file,
                    line: src_loc.line,
                    role: src_loc.role,
                    editability: src_loc.editability,
                    owner: src_loc.owner,
                    last_change: src_loc.last_change,
                });
            }
            locations.push(make_def_location(&index, req, &req_owner, &req_last_change));
            sort_locations(&mut locations);

            if tc.outcome == "failed" {
                let cause = match report_reason.as_deref() {
                    Some(reason) => {
                        format!("Linked testcase {tc_id} failed: {reason}")
                    }
                    None => format!("Linked testcase {tc_id} reported a failure."),
                };
                items.push(RepairItem {
                    code: "E_TEST_FAILED".to_string(),
                    category: "failed".to_string(),
                    raw_message: format!("Testcase {tc_id} failed for {}", req.id),
                    target_id: Some(req.id.clone()),
                    title: Some(req.title.clone()),
                    group: group.clone(),
                    testcase: Some(tc_id.clone()),
                    owner: req_owner.clone(),
                    last_change: req_last_change.clone(),
                    report_reason,
                    missing_role: None,
                    cause,
                    impact: format!(
                        "Requirement {} fails verification and blocks release.",
                        req.id
                    ),
                    steps: vec![
                        format!("Inspect the failed assertion in testcase {tc_id}."),
                        "Update the implementation or test source.".to_string(),
                        "Rerun the test suite and Reload (Ctrl+R) to recheck.".to_string(),
                    ],
                    locations,
                });
            } else {
                let cause = match report_reason.as_deref() {
                    Some(reason) => {
                        format!("Linked testcase {tc_id} was skipped: {reason}")
                    }
                    None => format!("Linked testcase {tc_id} is currently skipped."),
                };
                items.push(RepairItem {
                    code: "W_TEST_SKIPPED".to_string(),
                    category: "skipped".to_string(),
                    raw_message: format!("Testcase {tc_id} was skipped for {}", req.id),
                    target_id: Some(req.id.clone()),
                    title: Some(req.title.clone()),
                    group: group.clone(),
                    testcase: Some(tc_id.clone()),
                    owner: req_owner.clone(),
                    last_change: req_last_change.clone(),
                    report_reason,
                    missing_role: None,
                    cause,
                    impact: format!(
                        "Requirement {} verification is deferred and remains uncovered by this testcase.",
                        req.id
                    ),
                    steps: vec![
                        format!("Review the skip condition for {tc_id}."),
                        "Enable and run the testcase in the suite.".to_string(),
                        "Reload (Ctrl+R) to recheck for a passing verdict.".to_string(),
                    ],
                    locations,
                });
            }
        }

        if req.status == "active" && !req.covered {
            let live_children: Vec<&ReportRequirement> = req
                .child_ids
                .iter()
                .filter_map(|cid| by_id.get(cid.as_str()).copied())
                .filter(|child| child.status != "deprecated")
                .collect();
            if !live_children.is_empty() {
                let chain = uncovered_child_chain(req, &by_id);
                let chain_ids: Vec<&str> = chain.iter().map(|c| c.id.as_str()).collect();
                let chain_summary = if chain_ids.is_empty() {
                    live_children
                        .iter()
                        .map(|c| c.id.as_str())
                        .collect::<Vec<_>>()
                        .join(" -> ")
                } else {
                    chain_ids.join(" -> ")
                };
                let locations = vec![make_def_location(&index, req, &req_owner, &req_last_change)];
                let rule_step = if req.coverage_rule == "any" {
                    "Satisfy at least one non-deprecated refining child (coverage rule 'any')."
                } else {
                    "Satisfy all non-deprecated refining children (coverage rule 'all')."
                };
                let mut steps = vec![format!(
                    "Inspect the uncovered refining child chain for {}: {chain_summary}.",
                    req.id
                )];
                for child in chain.iter().take(3) {
                    steps.push(format!(
                        "Open uncovered child {} at {}:{}.",
                        child.id, child.file, child.line
                    ));
                }
                steps.push(rule_step.to_string());
                steps.push("Reload (Ctrl+R) to recheck coverage.".to_string());
                items.push(RepairItem {
                    code: "W_MISSING_EVIDENCE".to_string(),
                    category: "missing_evidence".to_string(),
                    raw_message: format!(
                        "Transitive parent {} is uncovered because refining child chain is uncovered: {chain_summary}",
                        req.id
                    ),
                    target_id: Some(req.id.clone()),
                    title: Some(req.title.clone()),
                    group,
                    testcase: None,
                    owner: req_owner,
                    last_change: req_last_change,
                    report_reason: None,
                    missing_role: None,
                    cause: format!(
                        "Transitive parent {} (coverage rule '{}') derives coverage from its refining children rather than direct VER evidence. Uncovered child chain: {chain_summary}.",
                        req.id, req.coverage_rule
                    ),
                    impact: format!(
                        "Requirement {} remains uncovered until its refining child chain is covered.",
                        req.id
                    ),
                    steps,
                    locations,
                });
            } else if req.ver_tests.is_empty() && req.ver_static_links.is_empty() {
                let locations = vec![make_def_location(&index, req, &req_owner, &req_last_change)];
                items.push(RepairItem {
                    code: "W_MISSING_EVIDENCE".to_string(),
                    category: "missing_evidence".to_string(),
                    raw_message: format!("Requirement {} has no verification evidence", req.id),
                    target_id: Some(req.id.clone()),
                    title: Some(req.title.clone()),
                    group,
                    testcase: None,
                    owner: req_owner,
                    last_change: req_last_change,
                    report_reason: None,
                    missing_role: Some("VER".to_string()),
                    cause: format!(
                        "Missing VER evidence: no static VER token or JUnit testcase is linked to {}.",
                        req.id
                    ),
                    impact: format!("Requirement {} remains uncovered.", req.id),
                    steps: vec![
                        format!("Open requirement {} at {}:{}.", req.id, req.file, req.line),
                        "Add a matching VER token or linked testcase.".to_string(),
                        "Reload (Ctrl+R) to recheck coverage.".to_string(),
                    ],
                    locations,
                });
            }
        }
    }

    if let Some(search) = query
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let needle = search.to_ascii_lowercase();
        items.retain(|item| {
            item.target_id
                .as_deref()
                .is_some_and(|id| id.to_ascii_lowercase().contains(&needle))
                || item
                    .title
                    .as_deref()
                    .is_some_and(|t| t.to_ascii_lowercase().contains(&needle))
                || item
                    .group
                    .as_deref()
                    .is_some_and(|g| g.to_ascii_lowercase().contains(&needle))
                || item
                    .testcase
                    .as_deref()
                    .is_some_and(|tc| tc.to_ascii_lowercase().contains(&needle))
                || item.category.to_ascii_lowercase().contains(&needle)
                || item.code.to_ascii_lowercase().contains(&needle)
                || item.cause.to_ascii_lowercase().contains(&needle)
                || item.raw_message.to_ascii_lowercase().contains(&needle)
                || item
                    .locations
                    .iter()
                    .any(|l| l.file.to_ascii_lowercase().contains(&needle))
        });
    }

    if let Some(category) = query
        .category
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let needle = category.to_ascii_lowercase();
        items.retain(|item| item.category.to_ascii_lowercase() == needle);
    }

    if query.group_by == RepairGroupBy::Source {
        items.sort_by(|a, b| {
            let fa = a.locations.first().map_or("", |l| l.file.as_str());
            let fb = b.locations.first().map_or("", |l| l.file.as_str());
            fa.cmp(fb)
                .then_with(|| a.target_id.cmp(&b.target_id))
                .then_with(|| a.code.cmp(&b.code))
        });
    }

    let mut counts_by_category: BTreeMap<String, usize> = BTreeMap::new();
    for item in &items {
        *counts_by_category.entry(item.category.clone()).or_insert(0) += 1;
    }

    let total_items = items.len();
    let (page, page_size, paged_items) = if query.page.is_some() || query.page_size.is_some() {
        let page = query.page.unwrap_or(1).max(1);
        let page_size = query.page_size.unwrap_or(50).max(1);
        let start = (page - 1).saturating_mul(page_size);
        let slice = if start < total_items {
            let end = (start + page_size).min(total_items);
            items.drain(start..end).collect()
        } else {
            Vec::new()
        };
        (page, page_size, slice)
    } else {
        (1, total_items, items)
    };

    RepairsResult {
        total_items,
        page,
        page_size,
        group_by: query.group_by.as_str().to_string(),
        counts_by_category,
        items: paged_items,
    }
}

pub fn query_repairs_workspace(
    manifest_path: &Path,
    query: &RepairsQuery,
) -> Result<RepairsResult, Vec<Diagnostic>> {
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
    Ok(query_repairs_with_workspace(
        &report,
        workspace.as_ref(),
        query,
    ))
}
