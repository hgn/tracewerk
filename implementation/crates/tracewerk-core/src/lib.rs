//! Headless Tracewerk engine. No terminal, subprocess, or network access lives here.
#![forbid(unsafe_code)]

pub mod adapters;
pub mod categories;
pub use categories::{
    CategoriesResult, CategoryBranch, CategoryQuery, CategoryRow, UNCATEGORIZED_PATH,
    query_categories, query_categories_workspace,
};
pub mod check;
pub mod coverage;
pub mod error;
pub mod extract;
pub mod graph;
pub mod id;
pub use id::{GeneratedId, generate_id};
pub mod impact;
pub use impact::{ImpactDirection, impact};
pub mod impact_report;
pub use impact_report::ImpactReport;
pub mod intermediate;
pub mod manifest;
pub mod matrix;
pub use matrix::{
    DEFAULT_MATRIX_COLUMNS, MatrixCategoryRollup, MatrixCell, MatrixLocation, MatrixOrder,
    MatrixQuery, MatrixResult, MatrixRow, available_matrix_sites, format_matrix_citation,
    is_valid_matrix_column, query_matrix, query_matrix_with_workspace, query_matrix_workspace,
    render_matrix_csv, site_segment,
};
pub mod model;
pub use model::LinkRole;
pub mod new_id;
pub use new_id::{
    NewIdFormat, NewIdMode, NewIdRequest, NewIdResult, PasteTarget, TitleMatch, TitleMatchKind,
    prepare_new_id_from_report, prepare_new_id_workspace,
};
pub mod overview;
pub use overview::{
    OverviewActiveContext, OverviewCoverage, OverviewFindings, OverviewFlow, OverviewFlowBand,
    OverviewPriorityItem, OverviewQuery, OverviewResult, OverviewTestcaseTotals, ops_code,
    query_overview, query_overview_workspace,
};
pub mod policy;
pub mod policy_dir;
pub(crate) mod policy_merge;
pub(crate) mod policy_verify;
pub mod provenance;
pub use provenance::{
    EvidenceLocation, ProvenanceQuery, ProvenanceResult, RequirementProvenance, TestcaseProvenance,
    query_evidence_provenance, query_evidence_provenance_workspace,
};
pub mod render;
pub use render::{
    DefinitionFields, DefinitionFormat, LINK_ROLES, RenderError, render_definition, render_link,
    render_new_definition, validate_definition,
};
pub mod repairs;
pub use repairs::{
    RepairGroupBy, RepairItem, RepairLocation, RepairsQuery, RepairsResult, query_repairs,
    query_repairs_with_workspace, query_repairs_workspace,
};
pub mod report;
pub mod report_markdown;
mod revision;
pub use revision::{RevisionBase, RevisionWorkspace};
pub mod tokens;
pub mod trace;
pub use trace::{
    TraceDepth, TraceDirection, TraceEdge, TraceLocation, TraceNode, TraceQuery, TraceResult,
    query_trace, query_trace_expanded_with_workspace, query_trace_expanded_workspace,
    query_trace_with_workspace, query_trace_workspace,
};
pub mod verdict;
pub mod walker;
