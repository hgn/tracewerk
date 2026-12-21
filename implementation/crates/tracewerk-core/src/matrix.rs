//! Coverage matrix query and audit CSV export (`REQ-0139`, `REQ-0140`, `REQ-0141`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;

use crate::categories::UNCATEGORIZED_PATH;
use crate::check::check_workspace_with_workers;
use crate::coverage::Location;
use crate::error::Diagnostic;
use crate::manifest::load_manifest;
use crate::provenance::ProvenanceIndex;
use crate::report::{CheckReport, ReportRequirement, build_check_report};
use crate::revision::RevisionWorkspace;

pub const DEFAULT_MATRIX_COLUMNS: [&str; 4] = ["arch", "impl", "ver_link", "junit_run"];

pub fn is_valid_matrix_column(col: &str) -> bool {
    DEFAULT_MATRIX_COLUMNS.contains(&col)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MatrixOrder {
    #[default]
    Id,
    GapsFirst,
}

impl MatrixOrder {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "id" => Some(Self::Id),
            "gaps-first" => Some(Self::GapsFirst),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MatrixQuery {
    pub group: Option<String>,
    pub descendants: bool,
    pub site: Option<String>,
    pub gaps_only: bool,
    pub failed_only: bool,
    pub order: MatrixOrder,
    pub columns: Option<Vec<String>>,
    pub page: Option<usize>,
    pub page_size: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MatrixLocation {
    pub file: String,
    pub line: u32,
    pub role: String,
    pub editability: String,
    pub owner: Option<String>,
    pub last_change: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MatrixCell {
    pub state: String,
    pub locations: Vec<MatrixLocation>,
    pub testcase: Option<String>,
    pub outcome: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MatrixRow {
    pub id: String,
    pub title: String,
    pub group: Option<String>,
    pub covered: bool,
    pub verification_state: crate::verdict::VerificationState,
    pub readiness: String,
    pub has_gap: bool,
    pub arch: MatrixCell,
    #[serde(rename = "impl")]
    pub impl_cell: MatrixCell,
    pub ver_link: MatrixCell,
    pub junit_run: MatrixCell,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MatrixCategoryRollup {
    pub path: String,
    pub label: String,
    pub total: usize,
    pub column_totals: BTreeMap<String, usize>,
    pub gap_count: usize,
    pub failed_count: usize,
    pub ready_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MatrixResult {
    pub scoped_count: usize,
    pub page: usize,
    pub page_size: usize,
    pub columns: Vec<String>,
    pub column_totals: BTreeMap<String, usize>,
    pub category_totals: BTreeMap<String, usize>,
    pub category_rollups: Vec<MatrixCategoryRollup>,
    pub rows: Vec<MatrixRow>,
}

pub fn format_matrix_citation(id: &str, column: &str, loc: &MatrixLocation) -> String {
    format!(
        "{id} [{column}] {}:{} ({}, {})",
        loc.file, loc.line, loc.role, loc.editability
    )
}

fn req_group(req: &ReportRequirement) -> Option<String> {
    req.attributes
        .get("group")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Returns the site path segment (third `:`-separated segment) of a group path.
pub fn site_segment(group: &str) -> Option<&str> {
    group
        .split(':')
        .nth(2)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// Returns sorted unique site path segments across all requirements in a report.
pub fn available_matrix_sites(report: &CheckReport) -> Vec<String> {
    let mut sites = BTreeSet::new();
    for req in &report.requirements {
        if let Some(site) = req_group(req).as_deref().and_then(site_segment) {
            sites.insert(site.to_string());
        }
    }
    sites.into_iter().collect()
}

fn matches_group(group: Option<&str>, target: &str, descendants: bool) -> bool {
    if target == UNCATEGORIZED_PATH {
        return group.is_none();
    }
    let Some(g) = group else {
        return false;
    };
    if g == target {
        return true;
    }
    descendants
        && g.strip_prefix(target)
            .is_some_and(|rest| rest.starts_with(':'))
}

fn link_cell(links: &[Location], role: &str, prov: &ProvenanceIndex<'_>) -> MatrixCell {
    let mut locations: Vec<MatrixLocation> = links
        .iter()
        .map(|l| {
            let (owner, last_change) = prov.artifact_owner_and_change(&l.file);
            MatrixLocation {
                file: l.file.clone(),
                line: l.line,
                role: role.to_string(),
                editability: prov.editability(&l.file).to_string(),
                owner,
                last_change,
            }
        })
        .collect();
    locations.sort_by(|a, b| a.file.cmp(&b.file).then_with(|| a.line.cmp(&b.line)));
    MatrixCell {
        state: if locations.is_empty() {
            "missing".to_string()
        } else {
            "present".to_string()
        },
        locations,
        testcase: None,
        outcome: None,
        message: None,
    }
}

fn junit_cell(req: &ReportRequirement, prov: &mut ProvenanceIndex<'_>) -> MatrixCell {
    // Derive JUnit state strictly from direct ver_tests so transitively covered
    // parents without a direct testcase remain "absent".
    if req.ver_tests.is_empty() {
        return MatrixCell {
            state: "absent".to_string(),
            locations: Vec::new(),
            testcase: None,
            outcome: None,
            message: None,
        };
    }
    let priority = |outcome: &str| match outcome {
        "failed" => 3,
        "passed" => 2,
        "skipped" => 1,
        _ => 0,
    };
    let mut chosen = &req.ver_tests[0];
    for tc in &req.ver_tests {
        if priority(tc.outcome) > priority(chosen.outcome) {
            chosen = tc;
        }
    }
    let state = chosen.outcome;
    let tc_id = if chosen.classname.is_empty() {
        chosen.name.clone()
    } else {
        format!("{}::{}", chosen.classname, chosen.name)
    };

    let mut locations = Vec::new();
    let report_reason = if let Some(info) = prov.junit_case(&chosen.classname, &chosen.name) {
        let (owner, last_change) = prov.artifact_owner_and_change(&info.file);
        locations.push(MatrixLocation {
            file: info.file.clone(),
            line: info.line,
            role: "VER".to_string(),
            editability: prov.editability(&info.file).to_string(),
            owner,
            last_change,
        });
        info.reason.clone()
    } else {
        None
    };

    if let Some(src) = prov.find_testcase_source(req, &chosen.name) {
        let loc = MatrixLocation {
            file: src.file,
            line: src.line,
            role: src.role,
            editability: src.editability,
            owner: src.owner,
            last_change: src.last_change,
        };
        if !locations
            .iter()
            .any(|existing| existing.file == loc.file && existing.line == loc.line)
        {
            locations.push(loc);
        }
    }
    locations.sort_by(|a, b| a.file.cmp(&b.file).then_with(|| a.line.cmp(&b.line)));

    let message = report_reason.or_else(|| match state {
        "failed" => Some(format!("Testcase {tc_id} failed")),
        "skipped" => Some(format!("Testcase {tc_id} skipped")),
        _ => None,
    });
    MatrixCell {
        state: state.to_string(),
        locations,
        testcase: Some(tc_id),
        outcome: Some(chosen.outcome.to_string()),
        message,
    }
}

fn column_qualifies(row: &MatrixRow, col: &str) -> bool {
    match col {
        "arch" => row.arch.state == "present",
        "impl" => row.impl_cell.state == "present",
        "ver_link" => row.ver_link.state == "present",
        "junit_run" => row.junit_run.state == "passed",
        _ => false,
    }
}

fn branch_paths_for_row(row: &MatrixRow) -> Vec<String> {
    let Some(group) = row.group.as_deref() else {
        return vec![UNCATEGORIZED_PATH.to_string()];
    };
    let mut paths = Vec::new();
    let mut current = String::new();
    for segment in group.split(':') {
        if !current.is_empty() {
            current.push(':');
        }
        current.push_str(segment);
        paths.push(current.clone());
    }
    paths
}

fn rollup_label(path: &str) -> String {
    if path == UNCATEGORIZED_PATH {
        UNCATEGORIZED_PATH.to_string()
    } else {
        path.rsplit(':').next().unwrap_or(path).to_string()
    }
}

pub fn query_matrix(report: &CheckReport, query: &MatrixQuery) -> MatrixResult {
    query_matrix_with_workspace(report, None, query)
}

pub fn query_matrix_with_workspace(
    report: &CheckReport,
    workspace: Option<&RevisionWorkspace>,
    query: &MatrixQuery,
) -> MatrixResult {
    let columns = query
        .columns
        .clone()
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| {
            DEFAULT_MATRIX_COLUMNS
                .iter()
                .map(|s| (*s).to_string())
                .collect()
        });

    let mut prov = ProvenanceIndex::build(workspace);
    let mut rows: Vec<MatrixRow> = Vec::new();

    for req in &report.requirements {
        let group = req_group(req);
        if let Some(target_group) = query.group.as_deref()
            && !matches_group(group.as_deref(), target_group, query.descendants)
        {
            continue;
        }
        if let Some(site) = query
            .site
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let has_site = group.as_deref().and_then(site_segment) == Some(site);
            if !has_site {
                continue;
            }
        }

        let arch = link_cell(&req.arch_links, "ARCH", &prov);
        let impl_cell = link_cell(&req.impl_links, "IMPL", &prov);
        let ver_link = link_cell(&req.ver_static_links, "VER", &prov);
        let junit_run = junit_cell(req, &mut prov);

        let mut missing_roles = Vec::new();
        if arch.state == "missing" {
            missing_roles.push("arch");
        }
        if impl_cell.state == "missing" {
            missing_roles.push("impl");
        }
        if ver_link.state == "missing" {
            missing_roles.push("ver_link");
        }
        if junit_run.state == "absent" {
            missing_roles.push("junit_run");
        }

        let has_gap = !missing_roles.is_empty() || junit_run.state == "skipped";

        let readiness = if junit_run.state == "failed" {
            "blocked".to_string()
        } else if junit_run.state == "skipped" {
            "deferred".to_string()
        } else if !missing_roles.is_empty() {
            format!("missing: {}", missing_roles.join(", "))
        } else {
            "ready".to_string()
        };

        if query.gaps_only && !has_gap {
            continue;
        }
        if query.failed_only && junit_run.state != "failed" {
            continue;
        }

        rows.push(MatrixRow {
            id: req.id.clone(),
            title: req.title.clone(),
            group,
            covered: req.covered,
            verification_state: req.verification_state,
            readiness,
            has_gap,
            arch,
            impl_cell,
            ver_link,
            junit_run,
        });
    }

    match query.order {
        MatrixOrder::Id => rows.sort_by(|a, b| a.id.cmp(&b.id)),
        MatrixOrder::GapsFirst => {
            rows.sort_by(|a, b| b.has_gap.cmp(&a.has_gap).then_with(|| a.id.cmp(&b.id)))
        }
    }

    let scoped_count = rows.len();
    let mut column_totals: BTreeMap<String, usize> = BTreeMap::new();
    for col in &columns {
        column_totals.insert(col.clone(), 0);
    }
    let has_any_group = report.requirements.iter().any(|r| req_group(r).is_some());
    let mut category_totals: BTreeMap<String, usize> = BTreeMap::new();
    let mut rollups_map: BTreeMap<String, MatrixCategoryRollup> = BTreeMap::new();

    for row in &rows {
        for col in &columns {
            if column_qualifies(row, col)
                && let Some(c) = column_totals.get_mut(col)
            {
                *c += 1;
            }
        }

        if !has_any_group {
            continue;
        }

        let cat = row
            .group
            .clone()
            .unwrap_or_else(|| UNCATEGORIZED_PATH.to_string());
        *category_totals.entry(cat).or_insert(0) += 1;

        for branch_path in branch_paths_for_row(row) {
            let entry = rollups_map.entry(branch_path.clone()).or_insert_with(|| {
                let mut col_map = BTreeMap::new();
                for col in &columns {
                    col_map.insert(col.clone(), 0);
                }
                MatrixCategoryRollup {
                    label: rollup_label(&branch_path),
                    path: branch_path,
                    total: 0,
                    column_totals: col_map,
                    gap_count: 0,
                    failed_count: 0,
                    ready_count: 0,
                }
            });
            entry.total += 1;
            for col in &columns {
                if column_qualifies(row, col)
                    && let Some(c) = entry.column_totals.get_mut(col)
                {
                    *c += 1;
                }
            }
            if row.has_gap {
                entry.gap_count += 1;
            }
            if row.junit_run.state == "failed" {
                entry.failed_count += 1;
            }
            if row.readiness == "ready" {
                entry.ready_count += 1;
            }
        }
    }

    let category_rollups: Vec<MatrixCategoryRollup> = rollups_map.into_values().collect();

    let (page, page_size, paged_rows) = if query.page.is_some() || query.page_size.is_some() {
        let page = query.page.unwrap_or(1).max(1);
        let page_size = query.page_size.unwrap_or(50).max(1);
        let start = (page - 1).saturating_mul(page_size);
        let slice = if start < scoped_count {
            let end = (start + page_size).min(scoped_count);
            rows.drain(start..end).collect()
        } else {
            Vec::new()
        };
        (page, page_size, slice)
    } else {
        (1, scoped_count, rows)
    };

    MatrixResult {
        scoped_count,
        page,
        page_size,
        columns,
        column_totals,
        category_totals,
        category_rollups,
        rows: paged_rows,
    }
}

fn csv_escape(field: &str) -> String {
    if field.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

pub fn render_matrix_csv(result: &MatrixResult) -> String {
    let mut headers = vec![
        "id".to_string(),
        "title".to_string(),
        "group".to_string(),
        "covered".to_string(),
        "readiness".to_string(),
    ];
    for col in &result.columns {
        headers.push(col.clone());
    }
    let mut out = String::new();
    out.push_str(&headers.join(","));
    out.push('\n');

    for row in &result.rows {
        let mut fields = vec![
            csv_escape(&row.id),
            csv_escape(&row.title),
            csv_escape(row.group.as_deref().unwrap_or("")),
            row.covered.to_string(),
            csv_escape(&row.readiness),
        ];
        for col in &result.columns {
            let val = match col.as_str() {
                "arch" => row.arch.state.as_str(),
                "impl" => row.impl_cell.state.as_str(),
                "ver_link" => row.ver_link.state.as_str(),
                "junit_run" => row.junit_run.state.as_str(),
                _ => "",
            };
            fields.push(csv_escape(val));
        }
        out.push_str(&fields.join(","));
        out.push('\n');
    }
    out
}

pub fn query_matrix_workspace(
    manifest_path: &Path,
    query: &MatrixQuery,
) -> Result<MatrixResult, Vec<Diagnostic>> {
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
    Ok(query_matrix_with_workspace(
        &report,
        workspace.as_ref(),
        query,
    ))
}
