//! Actionable repair queue query (`REQ-0135`, `REQ-0136`, `REQ-0138`, `REQ-0141`).

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;

use crate::check::check_workspace_with_workers;
use crate::error::Diagnostic;
use crate::manifest::load_manifest;
use crate::report::{CheckReport, ReportRequirement, build_check_report};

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

fn sort_locations(locs: &mut [RepairLocation]) {
    locs.sort_by(|a, b| {
        a.file
            .cmp(&b.file)
            .then_with(|| a.line.cmp(&b.line))
            .then_with(|| a.role.cmp(&b.role))
    });
}

pub fn query_repairs(report: &CheckReport, query: &RepairsQuery) -> RepairsResult {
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
        let mut locations = Vec::new();
        if !v.file.is_empty() {
            locations.push(RepairLocation {
                file: v.file.clone(),
                line: v.line,
                role: "SOURCE".to_string(),
                editability: "editable".to_string(),
            });
        }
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
            cause: format!("Structural finding ({}): {}", v.code, v.message),
            impact: "Workspace traceability integrity is violated.".to_string(),
            steps: vec![
                "Open the reported source location.".to_string(),
                "Fix the invalid or missing reference token or duplicate definition.".to_string(),
                "Run Reload (Ctrl+R) to re-verify.".to_string(),
            ],
            locations,
        });
    }

    for w in &report.warnings {
        let mut locations = Vec::new();
        if !w.file.is_empty() {
            locations.push(RepairLocation {
                file: w.file.clone(),
                line: 1,
                role: "SOURCE".to_string(),
                editability: "editable".to_string(),
            });
        }
        items.push(RepairItem {
            code: w.code.clone(),
            category: "structural_finding".to_string(),
            raw_message: w.message.clone(),
            target_id: None,
            title: None,
            group: None,
            testcase: None,
            cause: format!("Warning ({}): {}", w.code, w.message),
            impact: "Workspace diagnostics reported a warning.".to_string(),
            steps: vec![
                "Inspect the reported file or configuration.".to_string(),
                "Resolve the warning condition and Reload.".to_string(),
            ],
            locations,
        });
    }

    for req in &report.requirements {
        let group = req_group(req);
        for tc in &req.ver_tests {
            let tc_id = if tc.classname.is_empty() {
                tc.name.clone()
            } else {
                format!("{}::{}", tc.classname, tc.name)
            };
            if tc.outcome == "failed" {
                let mut locations: Vec<RepairLocation> = req
                    .ver_static_links
                    .iter()
                    .map(|l| RepairLocation {
                        file: l.file.clone(),
                        line: l.line,
                        role: "VER".to_string(),
                        editability: "editable".to_string(),
                    })
                    .collect();
                locations.push(RepairLocation {
                    file: req.file.clone(),
                    line: req.line,
                    role: "DEF".to_string(),
                    editability: "editable".to_string(),
                });
                sort_locations(&mut locations);
                items.push(RepairItem {
                    code: "E_TEST_FAILED".to_string(),
                    category: "failed".to_string(),
                    raw_message: format!("Testcase {tc_id} failed for {}", req.id),
                    target_id: Some(req.id.clone()),
                    title: Some(req.title.clone()),
                    group: group.clone(),
                    testcase: Some(tc_id.clone()),
                    cause: format!("Linked testcase {tc_id} reported a failure."),
                    impact: format!("Requirement {} is blocked from release.", req.id),
                    steps: vec![
                        format!("Inspect the failed assertion in testcase {tc_id}."),
                        "Update the implementation or test source.".to_string(),
                        "Rerun the test suite and Reload (Ctrl+R).".to_string(),
                    ],
                    locations,
                });
            } else if tc.outcome == "skipped" {
                let mut locations: Vec<RepairLocation> = req
                    .ver_static_links
                    .iter()
                    .map(|l| RepairLocation {
                        file: l.file.clone(),
                        line: l.line,
                        role: "VER".to_string(),
                        editability: "editable".to_string(),
                    })
                    .collect();
                locations.push(RepairLocation {
                    file: req.file.clone(),
                    line: req.line,
                    role: "DEF".to_string(),
                    editability: "editable".to_string(),
                });
                sort_locations(&mut locations);
                items.push(RepairItem {
                    code: "W_TEST_SKIPPED".to_string(),
                    category: "skipped".to_string(),
                    raw_message: format!("Testcase {tc_id} was skipped for {}", req.id),
                    target_id: Some(req.id.clone()),
                    title: Some(req.title.clone()),
                    group: group.clone(),
                    testcase: Some(tc_id.clone()),
                    cause: format!("Linked testcase {tc_id} is currently skipped."),
                    impact: format!("Requirement {} verification is deferred.", req.id),
                    steps: vec![
                        format!("Review the skip condition for {tc_id}."),
                        "Enable and run the testcase in the suite.".to_string(),
                        "Reload (Ctrl+R) to confirm a passing verdict.".to_string(),
                    ],
                    locations,
                });
            }
        }

        if req.status == "active"
            && !req.covered
            && req.ver_tests.is_empty()
            && req.ver_static_links.is_empty()
        {
            let locations = vec![RepairLocation {
                file: req.file.clone(),
                line: req.line,
                role: "DEF".to_string(),
                editability: "editable".to_string(),
            }];
            items.push(RepairItem {
                code: "W_MISSING_EVIDENCE".to_string(),
                category: "missing_evidence".to_string(),
                raw_message: format!("Requirement {} has no verification evidence", req.id),
                target_id: Some(req.id.clone()),
                title: Some(req.title.clone()),
                group,
                testcase: None,
                cause: "No static VER token or JUnit testcase is linked to this requirement."
                    .to_string(),
                impact: format!("Requirement {} remains uncovered.", req.id),
                steps: vec![
                    format!("Open requirement {} at {}:{}.", req.id, req.file, req.line),
                    "Add a matching VER token or linked testcase.".to_string(),
                    "Reload (Ctrl+R) to update coverage.".to_string(),
                ],
                locations,
            });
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
    Ok(query_repairs(&report, query))
}
