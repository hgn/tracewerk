//! The check report (`REQ-0030`): the data model, JSON and terminal rendering. No I/O.
//!
//! Field order of every struct equals the JSON key order of `specs/spec.md`.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::check::CheckOutcome;
use crate::coverage::{Location, VerTest, first_definitions};
use crate::manifest::GateMode;
use crate::model::DEFAULT_ORIGIN;
use crate::verdict::VerificationState;

pub const REPORT_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReportSummary {
    pub total: usize,
    pub active: usize,
    pub waived: usize,
    pub deprecated: usize,
    pub covered: usize,
    pub uncovered: usize,
    pub coverage_percent: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReportRequirement {
    pub id: String,
    pub title: String,
    pub status: String,
    pub coverage_rule: String,
    pub covered: bool,
    pub verification_state: VerificationState,
    pub note: String,
    pub attributes: BTreeMap<String, String>,
    pub file: String,
    pub line: u32,
    pub origin: String,
    pub parent_ids: Vec<String>,
    pub child_ids: Vec<String>,
    pub arch_links: Vec<Location>,
    pub impl_links: Vec<Location>,
    pub ver_static_links: Vec<Location>,
    pub ver_tests: Vec<VerTest>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportViolation {
    pub code: String,
    pub file: String,
    pub line: u32,
    pub target_id: Option<String>,
    pub target_title: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportWarning {
    pub code: String,
    /// Empty for a warning that belongs to no file.
    pub file: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CheckReport {
    pub schema_version: u32,
    pub status: &'static str,
    pub gate_mode: &'static str,
    pub coverage_threshold: f64,
    pub summary: ReportSummary,
    pub requirements: Vec<ReportRequirement>,
    pub violations: Vec<ReportViolation>,
    pub warnings: Vec<ReportWarning>,
}

fn gate_mode_name(mode: GateMode) -> &'static str {
    match mode {
        GateMode::Strict => "strict",
        GateMode::Advisory => "advisory",
    }
}

/// Builds the report of a finished check. `None` after an input error: no report exists then.
pub fn build_check_report(outcome: &CheckOutcome) -> Option<CheckReport> {
    let (intermediate, coverage) = outcome
        .intermediate
        .as_ref()
        .zip(outcome.coverage.as_ref())?;
    let summary = &coverage.summary;
    let definitions: BTreeMap<&str, _> = first_definitions(intermediate)
        .into_iter()
        .map(|r| (r.id.as_str(), r))
        .collect();
    let requirements = coverage
        .requirements
        .iter()
        .filter_map(|c| {
            let r = definitions.get(c.id.as_str())?;
            Some(ReportRequirement {
                id: c.id.clone(),
                title: r.title.clone(),
                status: r.status.clone(),
                coverage_rule: r.coverage_rule.clone(),
                covered: c.covered,
                verification_state: c.verification_state,
                note: r.note.clone(),
                attributes: r.attributes.clone(),
                file: r.file.clone(),
                line: r.line,
                origin: r
                    .origin
                    .clone()
                    .unwrap_or_else(|| DEFAULT_ORIGIN.to_string()),
                parent_ids: c.parent_ids.clone(),
                child_ids: c.child_ids.clone(),
                arch_links: c.arch_links.clone(),
                impl_links: c.impl_links.clone(),
                ver_static_links: c.ver_static_links.clone(),
                ver_tests: c.ver_tests.clone(),
            })
        })
        .collect();
    let mut violations: Vec<ReportViolation> = outcome
        .violations
        .iter()
        .map(|v| ReportViolation {
            code: v.code.to_string(),
            file: v.file.clone(),
            line: v.line,
            target_id: v.target_id.clone(),
            target_title: v.target_title.clone(),
            message: v.message.clone(),
        })
        .collect();
    violations.sort_by(|a, b| {
        let key =
            |v: &ReportViolation| (v.code.clone(), v.file.clone(), v.line, v.target_id.clone());
        key(a).cmp(&key(b)).then_with(|| a.message.cmp(&b.message))
    });
    let mut warnings: Vec<ReportWarning> = outcome
        .warnings
        .iter()
        .map(|w| ReportWarning {
            code: w.code.to_string(),
            file: w.file.clone().unwrap_or_default(),
            message: w.message.clone(),
        })
        .collect();
    warnings.sort_by(|a, b| (&a.code, &a.file, &a.message).cmp(&(&b.code, &b.file, &b.message)));
    Some(CheckReport {
        schema_version: REPORT_SCHEMA_VERSION,
        status: outcome.status.label(),
        gate_mode: gate_mode_name(outcome.settings.gate_mode),
        coverage_threshold: outcome.settings.coverage_threshold,
        summary: ReportSummary {
            total: summary.total,
            active: summary.active,
            waived: summary.waived,
            deprecated: summary.deprecated,
            covered: summary.covered,
            uncovered: summary.uncovered,
            coverage_percent: summary.coverage_percent(),
        },
        requirements,
        violations,
        warnings,
    })
}

/// Pretty JSON with a final newline.
pub fn render_json(report: &CheckReport) -> String {
    // Serialization cannot fail: every map key is a string and no float is NaN or infinite.
    let mut json = serde_json::to_string_pretty(report).unwrap_or_default();
    json.push('\n');
    json
}

/// The five summary lines of `--format terminal`.
pub fn render_terminal(report: &CheckReport) -> String {
    let s = &report.summary;
    format!(
        "status: {}\n\
         requirements: {} (active={}, waived={}, deprecated={})\n\
         coverage: {}/{} ({:.2}%, threshold={:.2}%, mode={})\n\
         violations: {}\n\
         warnings: {}\n",
        report.status,
        s.total,
        s.active,
        s.waived,
        s.deprecated,
        s.covered,
        s.covered + s.uncovered,
        s.coverage_percent,
        report.coverage_threshold,
        report.gate_mode,
        report.violations.len(),
        report.warnings.len(),
    )
}
