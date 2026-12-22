//! Workspace overview query for the Baseline 4 shell and headless CLI (`REQ-0129`, `REQ-0141`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;

use crate::check::check_workspace_with_workers;
use crate::error::Diagnostic;
use crate::manifest::load_manifest;
use crate::report::{CheckReport, ReportRequirement, build_check_report};
use crate::verdict::VerificationState;

const DEFAULT_PRIORITY_LIMIT: usize = 10;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OverviewQuery {
    pub active_id: Option<String>,
    pub priority_limit: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OverviewCoverage {
    pub total: usize,
    pub active: usize,
    pub waived: usize,
    pub deprecated: usize,
    pub covered: usize,
    pub uncovered: usize,
    pub coverage_percent: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OverviewTestcaseTotals {
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
    pub skipped: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OverviewFindings {
    pub violations: usize,
    pub warnings: usize,
    pub total: usize,
    pub by_code: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OverviewFlowBand {
    pub key: String,
    pub label: String,
    pub count: usize,
    pub target_mode: String,
    pub health_filter: Option<String>,
    pub sample_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OverviewFlow {
    pub total_requirements: usize,
    pub bands: Vec<OverviewFlowBand>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OverviewPriorityItem {
    pub id: String,
    pub ops_code: Option<String>,
    pub title: String,
    pub group: Option<String>,
    pub verification_state: VerificationState,
    pub reason: String,
    pub severity_rank: u8,
    pub file: String,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OverviewActiveContext {
    pub id: String,
    pub ops_code: Option<String>,
    pub title: String,
    pub group: Option<String>,
    pub verification_state: VerificationState,
    pub covered: bool,
    pub file: String,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OverviewResult {
    pub coverage: OverviewCoverage,
    pub testcases: OverviewTestcaseTotals,
    pub findings: OverviewFindings,
    pub flow: OverviewFlow,
    pub priority_queue: Vec<OverviewPriorityItem>,
    pub active_context: Option<OverviewActiveContext>,
}

fn requirement_group(req: &ReportRequirement) -> Option<String> {
    req.attributes
        .get("group")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Extracts an OPS code from requirement attributes or a `(OPS-...)` suffix in the title.
pub fn ops_code(req: &ReportRequirement) -> Option<String> {
    if let Some(code) = req
        .attributes
        .get("ops")
        .or_else(|| req.attributes.get("code"))
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        return Some(code.to_string());
    }
    let start = req.title.rfind("(OPS-")?;
    let rest = &req.title[start + 1..];
    let end = rest.find(')')?;
    let candidate = &rest[..end];
    if candidate.starts_with("OPS-") && candidate.len() > 4 {
        Some(candidate.to_string())
    } else {
        None
    }
}

fn priority_reason(
    req: &ReportRequirement,
    violation_targets: &BTreeSet<&str>,
) -> Option<(u8, String)> {
    match req.verification_state {
        VerificationState::Failed => Some((0, "Failing testcase".to_string())),
        _ if violation_targets.contains(req.id.as_str()) => {
            Some((1, "Structural finding".to_string()))
        }
        VerificationState::Skipped => Some((2, "Skipped testcase".to_string())),
        VerificationState::Unverified => Some((3, "Unverified requirement".to_string())),
        VerificationState::StaticOnly => Some((4, "Static verification only".to_string())),
        _ => None,
    }
}

fn build_active_context(req: &ReportRequirement) -> OverviewActiveContext {
    OverviewActiveContext {
        id: req.id.clone(),
        ops_code: ops_code(req),
        title: req.title.clone(),
        group: requirement_group(req),
        verification_state: req.verification_state,
        covered: req.covered,
        file: req.file.clone(),
        line: req.line,
    }
}

/// Computes the deterministic workspace overview from a `CheckReport`.
pub fn query_overview(
    report: &CheckReport,
    _groups: &BTreeMap<String, String>,
    query: &OverviewQuery,
) -> OverviewResult {
    let coverage = OverviewCoverage {
        total: report.summary.total,
        active: report.summary.active,
        waived: report.summary.waived,
        deprecated: report.summary.deprecated,
        covered: report.summary.covered,
        uncovered: report.summary.uncovered,
        coverage_percent: report.summary.coverage_percent,
    };

    let mut passed_tests: BTreeSet<(&str, &str)> = BTreeSet::new();
    let mut failed_tests: BTreeSet<(&str, &str)> = BTreeSet::new();
    let mut skipped_tests: BTreeSet<(&str, &str)> = BTreeSet::new();
    for req in &report.requirements {
        for tc in &req.ver_tests {
            let key = (tc.classname.as_str(), tc.name.as_str());
            match tc.outcome {
                "passed" => {
                    passed_tests.insert(key);
                }
                "failed" => {
                    failed_tests.insert(key);
                }
                "skipped" => {
                    skipped_tests.insert(key);
                }
                _ => {
                    failed_tests.insert(key);
                }
            }
        }
    }
    let testcases = OverviewTestcaseTotals {
        total: passed_tests.len() + failed_tests.len() + skipped_tests.len(),
        passed: passed_tests.len(),
        failed: failed_tests.len(),
        skipped: skipped_tests.len(),
    };

    let mut by_code: BTreeMap<String, usize> = BTreeMap::new();
    let mut violation_targets: BTreeSet<&str> = BTreeSet::new();
    let mut structural_violations = 0usize;
    for v in &report.violations {
        if v.code == crate::error::E_TEST_FAILED {
            continue;
        }
        structural_violations += 1;
        *by_code.entry(v.code.clone()).or_insert(0) += 1;
        if let Some(target_id) = v.target_id.as_deref() {
            violation_targets.insert(target_id);
        }
    }
    for w in &report.warnings {
        *by_code.entry(w.code.clone()).or_insert(0) += 1;
    }
    let findings = OverviewFindings {
        violations: structural_violations,
        warnings: report.warnings.len(),
        total: structural_violations + report.warnings.len(),
        by_code,
    };

    let first_req_sample = report.requirements.first().map(|r| r.id.clone());
    let mut arch_impl_count = 0usize;
    let mut arch_impl_sample: Option<String> = None;
    let mut ver_link_count = 0usize;
    let mut ver_link_sample: Option<String> = None;
    let mut passed_sample: Option<String> = None;
    let mut skipped_sample: Option<String> = None;
    let mut failed_sample: Option<String> = None;

    let mut priority_queue = Vec::new();
    for req in &report.requirements {
        if !req.arch_links.is_empty() || !req.impl_links.is_empty() {
            arch_impl_count += 1;
            if arch_impl_sample.is_none() {
                arch_impl_sample = Some(req.id.clone());
            }
        }
        if !req.ver_static_links.is_empty() || !req.ver_tests.is_empty() {
            ver_link_count += 1;
            if ver_link_sample.is_none() {
                ver_link_sample = Some(req.id.clone());
            }
        }
        if passed_sample.is_none()
            && (req.verification_state == VerificationState::Verified
                || req.ver_tests.iter().any(|tc| tc.outcome == "passed"))
        {
            passed_sample = Some(req.id.clone());
        }
        if skipped_sample.is_none()
            && (req.verification_state == VerificationState::Skipped
                || req.ver_tests.iter().any(|tc| tc.outcome == "skipped"))
        {
            skipped_sample = Some(req.id.clone());
        }
        if failed_sample.is_none()
            && (req.verification_state == VerificationState::Failed
                || req
                    .ver_tests
                    .iter()
                    .any(|tc| tc.outcome != "passed" && tc.outcome != "skipped"))
        {
            failed_sample = Some(req.id.clone());
        }

        if let Some((severity_rank, reason)) = priority_reason(req, &violation_targets) {
            priority_queue.push(OverviewPriorityItem {
                id: req.id.clone(),
                ops_code: ops_code(req),
                title: req.title.clone(),
                group: requirement_group(req),
                verification_state: req.verification_state,
                reason,
                severity_rank,
                file: req.file.clone(),
                line: req.line,
            });
        }
    }

    priority_queue.sort_by(|a, b| {
        a.severity_rank
            .cmp(&b.severity_rank)
            .then_with(|| a.id.cmp(&b.id))
    });
    let limit = query.priority_limit.unwrap_or(DEFAULT_PRIORITY_LIMIT);
    priority_queue.truncate(limit);

    let flow = OverviewFlow {
        total_requirements: report.summary.total,
        bands: vec![
            OverviewFlowBand {
                key: "requirements".to_string(),
                label: "Requirements".to_string(),
                count: report.summary.total,
                target_mode: "specify".to_string(),
                health_filter: None,
                sample_id: first_req_sample,
            },
            OverviewFlowBand {
                key: "arch_impl_links".to_string(),
                label: "ARCH & IMPL Links".to_string(),
                count: arch_impl_count,
                target_mode: "trace".to_string(),
                health_filter: None,
                sample_id: arch_impl_sample,
            },
            OverviewFlowBand {
                key: "ver_links".to_string(),
                label: "Verification Links".to_string(),
                count: ver_link_count,
                target_mode: "trace".to_string(),
                health_filter: None,
                sample_id: ver_link_sample,
            },
            OverviewFlowBand {
                key: "junit_passed".to_string(),
                label: "Passed JUnit".to_string(),
                count: testcases.passed,
                target_mode: "specify".to_string(),
                health_filter: Some("passed".to_string()),
                sample_id: passed_sample,
            },
            OverviewFlowBand {
                key: "junit_skipped".to_string(),
                label: "Skipped JUnit".to_string(),
                count: testcases.skipped,
                target_mode: "repair".to_string(),
                health_filter: Some("skipped".to_string()),
                sample_id: skipped_sample,
            },
            OverviewFlowBand {
                key: "junit_failed".to_string(),
                label: "Failed JUnit".to_string(),
                count: testcases.failed,
                target_mode: "repair".to_string(),
                health_filter: Some("failed".to_string()),
                sample_id: failed_sample,
            },
        ],
    };

    let active_req = query
        .active_id
        .as_deref()
        .and_then(|id| report.requirements.iter().find(|r| r.id == id))
        .or_else(|| {
            priority_queue
                .first()
                .and_then(|item| report.requirements.iter().find(|r| r.id == item.id))
        })
        .or_else(|| report.requirements.first());
    let active_context = active_req.map(build_active_context);

    OverviewResult {
        coverage,
        testcases,
        findings,
        flow,
        priority_queue,
        active_context,
    }
}

/// Loads and analyzes a workspace manifest, then returns its deterministic overview.
pub fn query_overview_workspace(
    manifest_path: &Path,
    query: &OverviewQuery,
) -> Result<OverviewResult, Vec<Diagnostic>> {
    let manifest = load_manifest(manifest_path).map_err(|d| vec![d])?;
    let root = manifest_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let outcome = check_workspace_with_workers(root, &manifest, Some(0));
    let Some(report) = build_check_report(&outcome) else {
        return Err(outcome.diagnostics);
    };
    Ok(query_overview(&report, &manifest.groups, query))
}
