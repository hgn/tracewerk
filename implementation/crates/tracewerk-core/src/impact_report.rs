//! Impact report schema and deterministic renderers (REQ-0031).

use std::fmt::Write as _;

use serde::Serialize;

use crate::impact::ImpactDirection;
use crate::model::{Link, Requirement};
use crate::report_markdown::{cell, table};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImpactReport {
    pub schema_version: u32,
    pub query_ids: Vec<String>,
    pub direction: ImpactDirection,
    pub upstream: Vec<ImpactRequirement>,
    pub downstream: Vec<ImpactRequirement>,
    pub arch_links: Vec<ImpactLink>,
    pub impl_links: Vec<ImpactLink>,
    pub ver_links: Vec<ImpactVerification>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImpactRequirement {
    pub id: String,
    pub title: String,
    pub status: String,
    pub file: String,
    pub line: u32,
}

impl From<&Requirement> for ImpactRequirement {
    fn from(requirement: &Requirement) -> Self {
        Self {
            id: requirement.id.clone(),
            title: requirement.title.clone(),
            status: requirement.status.clone(),
            file: requirement.file.clone(),
            line: requirement.line,
        }
    }
}

/// Field order matches the canonical sort key.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct ImpactLink {
    pub target_id: String,
    pub file: String,
    pub line: u32,
}

impl From<&Link> for ImpactLink {
    fn from(link: &Link) -> Self {
        Self {
            target_id: link.target_id.clone(),
            file: link.file.clone(),
            line: link.line,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum VerificationKind {
    Junit,
    Static,
}

impl VerificationKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Junit => "junit",
            Self::Static => "static",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImpactVerification {
    pub target_id: String,
    pub kind: VerificationKind,
    pub classname: Option<String>,
    pub name: Option<String>,
    pub outcome: Option<&'static str>,
    pub file: String,
    pub line: u32,
}

impl ImpactVerification {
    pub(crate) fn sort_key(&self) -> (&str, VerificationKind, Option<&str>, &str, u32) {
        (
            &self.target_id,
            self.kind,
            self.name.as_deref(),
            &self.file,
            self.line,
        )
    }
}

pub fn render_json(report: &ImpactReport) -> String {
    // All report fields can be serialized as JSON.
    let mut json = serde_json::to_string_pretty(report).unwrap_or_default();
    json.push('\n');
    json
}

pub fn render_markdown(report: &ImpactReport) -> String {
    let ids = report
        .query_ids
        .iter()
        .map(|id| format!("`{id}`"))
        .collect::<Vec<_>>()
        .join(", ");
    let mut out = format!(
        "# Tracewerk Impact Report\n\n- Query IDs: {ids}\n- Direction: {}\n",
        report.direction.as_str()
    );
    for (heading, requirements) in [
        ("Upstream Requirements", &report.upstream),
        ("Downstream Requirements", &report.downstream),
    ] {
        let _ = write!(out, "\n## {heading}\n\n");
        let rows: Vec<_> = requirements
            .iter()
            .map(|r| {
                vec![
                    format!("`{}`", r.id),
                    cell(&r.title),
                    cell(&r.status),
                    cell(&r.file),
                    r.line.to_string(),
                ]
            })
            .collect();
        out.push_str(&table(&["ID", "Title", "Status", "File", "Line"], &rows));
    }
    for (heading, links) in [
        ("Architecture Links", &report.arch_links),
        ("Implementation Links", &report.impl_links),
    ] {
        let _ = write!(out, "\n## {heading}\n\n");
        let rows: Vec<_> = links
            .iter()
            .map(|row| {
                vec![
                    format!("`{}`", row.target_id),
                    cell(&row.file),
                    row.line.to_string(),
                ]
            })
            .collect();
        out.push_str(&table(&["Target ID", "File", "Line"], &rows));
    }
    out.push_str("\n## Verification Links\n\n");
    let rows: Vec<_> = report
        .ver_links
        .iter()
        .map(|row| {
            vec![
                format!("`{}`", row.target_id),
                row.kind.as_str().to_string(),
                cell(row.classname.as_deref().unwrap_or_default()),
                cell(row.name.as_deref().unwrap_or_default()),
                row.outcome.unwrap_or_default().to_string(),
                cell(&row.file),
                row.line.to_string(),
            ]
        })
        .collect();
    out.push_str(&table(
        &[
            "Target ID",
            "Kind",
            "Classname",
            "Name",
            "Outcome",
            "File",
            "Line",
        ],
        &rows,
    ));
    out
}

pub fn render_terminal(report: &ImpactReport) -> String {
    let mut out = format!(
        "query: {} (direction={})\n",
        report.query_ids.join(", "),
        report.direction.as_str()
    );
    for (heading, requirements) in [
        ("upstream", &report.upstream),
        ("downstream", &report.downstream),
    ] {
        if !requirements.is_empty() {
            let _ = writeln!(out, "{heading}:");
            for r in requirements {
                let _ = writeln!(
                    out,
                    "- {} {} ({}) {}:{}",
                    r.id, r.title, r.status, r.file, r.line
                );
            }
        }
    }
    for (heading, links) in [("arch", &report.arch_links), ("impl", &report.impl_links)] {
        if !links.is_empty() {
            let _ = writeln!(out, "{heading}:");
            for row in links {
                let _ = writeln!(out, "- {} {}:{}", row.target_id, row.file, row.line);
            }
        }
    }
    if !report.ver_links.is_empty() {
        out.push_str("ver:\n");
        for row in &report.ver_links {
            let _ = write!(out, "- {} {}", row.target_id, row.kind.as_str());
            if let (Some(classname), Some(name), Some(outcome)) =
                (&row.classname, &row.name, row.outcome)
            {
                let _ = write!(out, " {classname}/{name} ({outcome})");
            }
            let _ = writeln!(out, " {}:{}", row.file, row.line);
        }
    }
    out
}
