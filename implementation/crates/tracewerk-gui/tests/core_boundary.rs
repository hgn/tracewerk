//! REQ-0043: the GUI calls only the public analysis entry point.
use crate::common;

use std::fs;
use std::path::Path;

fn rust_sources(dir: &Path, out: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs")
            && !path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.ends_with("-tests.rs"))
        {
            out.push((
                path.display().to_string(),
                fs::read_to_string(&path).unwrap(),
            ));
        }
    }
}

#[test]
fn gui_uses_no_adapter_graph_or_coverage_code() {
    let mut files = Vec::new();
    rust_sources(&common::crate_dir().join("src"), &mut files);
    assert!(!files.is_empty());
    let forbidden = [
        "adapters",
        "extract",
        "graph",
        "coverage",
        "intermediate",
        "walker",
        "policy",
        "verdict",
        "impact",
        "model::",
        "id::",
        "tokens::",
    ];
    let allowed_paths = [
        "tracewerk_core::check::check_workspace_with_workers",
        "tracewerk_core::check::check_workspace",
        "tracewerk_core::manifest::load_manifest",
        "tracewerk_core::report::CheckReport",
        "tracewerk_core::report::ReportRequirement",
        "tracewerk_core::report::ReportSummary",
        "tracewerk_core::report::ReportViolation",
        "tracewerk_core::report::ReportWarning",
        "tracewerk_core::report::build_check_report",
        "tracewerk_core::generate_id",
        "tracewerk_core::GeneratedId",
        "tracewerk_core::LinkRole",
        "tracewerk_core::NewIdFormat",
        "tracewerk_core::NewIdMode",
        "tracewerk_core::NewIdRequest",
        "tracewerk_core::NewIdResult",
        "tracewerk_core::PasteTarget",
        "tracewerk_core::TitleMatch",
        "tracewerk_core::TitleMatchKind",
        "tracewerk_core::prepare_new_id_from_report",
        "tracewerk_core::prepare_new_id_workspace",
        "tracewerk_core::DefinitionFields",
        "tracewerk_core::DefinitionFormat",
        "tracewerk_core::LINK_ROLES",
        "tracewerk_core::render_definition",
        "tracewerk_core::render_new_definition",
        "tracewerk_core::render_link",
        "tracewerk_core::validate_definition",
        "tracewerk_core::RevisionWorkspace",
        "tracewerk_core::RevisionBase",
        "tracewerk_core::ImpactDirection",
        "tracewerk_core::ImpactReport",
        "tracewerk_core::impact",
        "tracewerk_core::CategoriesResult",
        "tracewerk_core::CategoryBranch",
        "tracewerk_core::CategoryQuery",
        "tracewerk_core::CategoryRow",
        "tracewerk_core::query_categories",
        "tracewerk_core::OverviewActiveContext",
        "tracewerk_core::OverviewCoverage",
        "tracewerk_core::OverviewFindings",
        "tracewerk_core::OverviewFlow",
        "tracewerk_core::OverviewFlowBand",
        "tracewerk_core::OverviewPriorityItem",
        "tracewerk_core::OverviewQuery",
        "tracewerk_core::OverviewResult",
        "tracewerk_core::OverviewTestcaseTotals",
        "tracewerk_core::ops_code",
        "tracewerk_core::query_overview",
        "tracewerk_core::TraceDepth",
        "tracewerk_core::TraceDirection",
        "tracewerk_core::TraceEdge",
        "tracewerk_core::TraceLocation",
        "tracewerk_core::TraceNode",
        "tracewerk_core::TraceQuery",
        "tracewerk_core::TraceResult",
        "tracewerk_core::query_trace",
        "tracewerk_core::query_trace_with_workspace",
        "tracewerk_core::query_trace_expanded_with_workspace",
        "tracewerk_core::RepairGroupBy",
        "tracewerk_core::RepairItem",
        "tracewerk_core::RepairLocation",
        "tracewerk_core::RepairsQuery",
        "tracewerk_core::RepairsResult",
        "tracewerk_core::query_repairs",
        "tracewerk_core::query_repairs_with_workspace",
        "tracewerk_core::MatrixQuery",
        "tracewerk_core::MatrixResult",
        "tracewerk_core::MatrixOrder",
        "tracewerk_core::MatrixCell",
        "tracewerk_core::MatrixLocation",
        "tracewerk_core::MatrixRow",
        "tracewerk_core::MatrixCategoryRollup",
        "tracewerk_core::DEFAULT_MATRIX_COLUMNS",
        "tracewerk_core::UNCATEGORIZED_PATH",
        "tracewerk_core::available_matrix_sites",
        "tracewerk_core::query_matrix",
        "tracewerk_core::query_matrix_with_workspace",
        "tracewerk_core::render_matrix_csv",
        "tracewerk_core::format_matrix_citation",
    ];
    for (name, text) in &files {
        for (i, line) in text.lines().enumerate() {
            let mut rest = line;
            while let Some(at) = rest.find("tracewerk_core::") {
                let tail = &rest[at..];
                let item: String = tail
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == ':')
                    .collect();
                let module = item.trim_start_matches("tracewerk_core::");
                assert!(!item.ends_with("::"), "{name}:{} use full paths", i + 1);
                let facade_impact =
                    module == "impact" && tail[item.len()..].trim_start().starts_with('(');
                assert!(
                    facade_impact || !forbidden.iter().any(|f| module.starts_with(f)),
                    "{name}:{} uses forbidden core item {item}",
                    i + 1
                );
                assert!(
                    allowed_paths.iter().any(|&path| {
                        item == path
                            || item
                                .strip_prefix(path)
                                .is_some_and(|member| member.starts_with("::"))
                    }),
                    "{name}:{} uses unexpected core item {item}",
                    i + 1
                );
                rest = &tail["tracewerk_core::".len()..];
            }
        }
    }
}

#[test]
fn core_manifest_lists_no_gui_crates() {
    let manifest =
        fs::read_to_string(common::crate_dir().join("../tracewerk-core/Cargo.toml")).unwrap();
    for gui in [
        "gpui", "gpui-kit", "gpui-pre", "egui", "iced", "slint", "tauri", "gtk",
    ] {
        assert!(!manifest.contains(gui), "tracewerk-core lists {gui}");
    }
}
