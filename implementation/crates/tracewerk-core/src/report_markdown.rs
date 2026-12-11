//! Markdown rendering of the check report (`REQ-0030`). No I/O.

use crate::report::{CheckReport, ReportRequirement};

/// Escapes one table cell: `|` would end the cell, a line break would end the row.
pub(crate) fn cell(text: &str) -> String {
    text.replace('\r', "")
        .replace('|', "\\|")
        .replace('\n', "<br>")
}

fn row(cells: &[String]) -> String {
    format!("| {} |\n", cells.join(" | "))
}

pub(crate) fn table(header: &[&str], rows: &[Vec<String>]) -> String {
    let mut out = row(&header.iter().map(|h| h.to_string()).collect::<Vec<_>>());
    out.push_str(&row(&vec!["---".to_string(); header.len()]));
    for cells in rows {
        out.push_str(&row(cells));
    }
    out
}

fn requirement_row(r: &ReportRequirement<'_>) -> Vec<String> {
    let count = |outcome: &str| r.ver_tests.iter().filter(|t| t.outcome == outcome).count();
    let attributes: Vec<String> = r
        .attributes
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect();
    let state = r.verification_state.label();
    vec![
        format!("`{}`", r.id),
        cell(r.title),
        cell(r.status),
        format!("{} ({state})", if r.covered { "yes" } else { "no" }),
        r.arch_links.len().to_string(),
        r.impl_links.len().to_string(),
        format!(
            "{}/{}/{}/{}",
            count("passed"),
            count("failed"),
            count("skipped"),
            r.ver_static_links.len()
        ),
        cell(r.note),
        cell(&attributes.join(", ")),
    ]
}

pub fn render_markdown(report: &CheckReport<'_>) -> String {
    let s = &report.summary;
    let mut out = String::from("# Tracewerk Traceability Report\n\n## Summary\n\n");
    out.push_str(&table(
        &[
            "Total",
            "Active",
            "Waived",
            "Deprecated",
            "Covered",
            "Uncovered",
            "Coverage",
            "Threshold",
            "Gate Mode",
            "Status",
        ],
        &[vec![
            s.total.to_string(),
            s.active.to_string(),
            s.waived.to_string(),
            s.deprecated.to_string(),
            s.covered.to_string(),
            s.uncovered.to_string(),
            format!("{:.2}%", s.coverage_percent),
            format!("{:.2}%", report.coverage_threshold),
            report.gate_mode.to_string(),
            report.status.to_string(),
        ]],
    ));
    out.push_str("\n## Requirements\n\n");
    let rows: Vec<Vec<String>> = report.requirements.iter().map(requirement_row).collect();
    out.push_str(&table(
        &[
            "ID",
            "Title",
            "Status",
            "Coverage",
            "ARCH",
            "IMPL",
            "VER (Pass/Fail/Skip/Static)",
            "Note",
            "Attributes",
        ],
        &rows,
    ));
    if !report.violations.is_empty() {
        out.push_str("\n## Violations\n\n");
        let rows: Vec<Vec<String>> = report
            .violations
            .iter()
            .map(|v| {
                vec![
                    cell(&v.code),
                    cell(&v.file),
                    v.line.to_string(),
                    v.target_id
                        .as_ref()
                        .map_or_else(String::new, |id| format!("`{id}`")),
                    cell(&v.message),
                ]
            })
            .collect();
        out.push_str(&table(
            &["Code", "File", "Line", "Target", "Message"],
            &rows,
        ));
    }
    if !report.warnings.is_empty() {
        out.push_str("\n## Warnings\n\n");
        let rows: Vec<Vec<String>> = report
            .warnings
            .iter()
            .map(|w| vec![cell(&w.code), cell(&w.file), cell(&w.message)])
            .collect();
        out.push_str(&table(&["Code", "File", "Message"], &rows));
    }
    out
}
