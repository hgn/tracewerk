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
pub mod model;
pub use model::LinkRole;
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
pub mod render;
pub use render::{
    DefinitionFields, DefinitionFormat, LINK_ROLES, RenderError, render_definition, render_link,
    validate_definition,
};
pub mod report;
pub mod report_markdown;
mod revision;
pub use revision::{RevisionBase, RevisionWorkspace};
pub mod tokens;
pub mod verdict;
pub mod walker;
