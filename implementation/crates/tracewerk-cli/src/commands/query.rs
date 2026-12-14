//! CLI entry point for headless workspace queries (`REQ-0131`, `REQ-0141`).

use std::io::{self, Write};
use std::path::PathBuf;

use clap::{Args, Subcommand, ValueEnum};
use tracewerk_core::{
    CategoryQuery, MatrixOrder, MatrixQuery, OverviewQuery, ProvenanceQuery, RepairGroupBy,
    RepairsQuery, TraceDepth, TraceDirection, TraceQuery, is_valid_matrix_column,
    query_categories_workspace, query_evidence_provenance_workspace, query_matrix_workspace,
    query_overview_workspace, query_repairs_workspace, query_trace_workspace, render_matrix_csv,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum QueryFormat {
    Json,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum MatrixFormat {
    Json,
    Csv,
}

#[derive(Debug, Args)]
pub struct QueryArgs {
    #[command(subcommand)]
    pub command: QueryCommand,
}

#[derive(Debug, Subcommand)]
pub enum QueryCommand {
    /// Return requirement category branches, counts, health totals, and scoped rows.
    Categories(CategoriesArgs),
    /// Return layered upstream/downstream trace nodes and edges for a requirement ID.
    Trace(TraceArgs),
    /// Return actionable repair items for failed/skipped tests, missing evidence, and findings.
    Repairs(RepairsArgs),
    /// Return the scoped coverage matrix as JSON or audit CSV.
    Matrix(MatrixArgs),
    /// Return workspace overview coverage, testcase outcomes, findings, flow, and priority queue.
    Overview(OverviewArgs),
    /// Return source ownership and evidence provenance for requirements and testcases.
    Provenance(ProvenanceArgs),
}

#[derive(Debug, Args)]
pub struct TraceArgs {
    /// Focus requirement ID.
    pub id: String,
    /// Path to the manifest. Its directory is the workspace root.
    #[arg(long, default_value = "tracewerk.toml")]
    pub manifest: PathBuf,
    /// Output format.
    #[arg(long, value_enum, default_value = "json")]
    pub format: QueryFormat,
    /// Traversal depth (`1`, `2`, or `all`).
    #[arg(long, default_value = "1")]
    pub depth: String,
    /// Traversal direction (`upstream`, `downstream`, or `both`).
    #[arg(long, default_value = "both")]
    pub direction: String,
}

#[derive(Debug, Args)]
pub struct RepairsArgs {
    /// Path to the manifest. Its directory is the workspace root.
    #[arg(long, default_value = "tracewerk.toml")]
    pub manifest: PathBuf,
    /// Output format.
    #[arg(long, value_enum, default_value = "json")]
    pub format: QueryFormat,
    /// Case-insensitive substring filter over ID, title, group, or file.
    #[arg(long)]
    pub search: Option<String>,
    /// Filter by repair category (`failed`, `skipped`, `missing_evidence`, `structural_finding`).
    #[arg(long)]
    pub category: Option<String>,
    /// Grouping mode (`cause-category` or `source`).
    #[arg(long, default_value = "cause-category")]
    pub group_by: String,
    /// One-based page number.
    #[arg(long)]
    pub page: Option<usize>,
    /// Number of items per page.
    #[arg(long)]
    pub page_size: Option<usize>,
}

#[derive(Debug, Args)]
pub struct MatrixArgs {
    /// Path to the manifest. Its directory is the workspace root.
    #[arg(long, default_value = "tracewerk.toml")]
    pub manifest: PathBuf,
    /// Output format (`json` or `csv`).
    #[arg(long, value_enum, default_value = "json")]
    pub format: MatrixFormat,
    /// Scope rows to this category path (or `Uncategorized`).
    #[arg(long)]
    pub group: Option<String>,
    /// Include descendant branches when `--group` is set.
    #[arg(long)]
    pub descendants: bool,
    /// Filter by site path segment.
    #[arg(long)]
    pub site: Option<String>,
    /// Keep only rows with missing direct evidence or failed/skipped runs.
    #[arg(long)]
    pub gaps_only: bool,
    /// Keep only rows with a failed direct JUnit testcase outcome.
    #[arg(long)]
    pub failed_only: bool,
    /// Row ordering (`id` or `gaps-first`).
    #[arg(long, default_value = "id")]
    pub order: String,
    /// Comma-separated subset of `arch,impl,ver_link,junit_run`.
    #[arg(long)]
    pub columns: Option<String>,
    /// One-based page number.
    #[arg(long)]
    pub page: Option<usize>,
    /// Number of rows per page.
    #[arg(long)]
    pub page_size: Option<usize>,
}

#[derive(Debug, Args)]
pub struct OverviewArgs {
    /// Path to the manifest. Its directory is the workspace root.
    #[arg(long, default_value = "tracewerk.toml")]
    pub manifest: PathBuf,
    /// Output format.
    #[arg(long, value_enum, default_value = "json")]
    pub format: QueryFormat,
    /// Optional active requirement ID to highlight in active context.
    #[arg(long)]
    pub active_id: Option<String>,
    /// Maximum number of priority queue items to return.
    #[arg(long)]
    pub priority_limit: Option<usize>,
}

#[derive(Debug, Args)]
pub struct ProvenanceArgs {
    /// Optional requirement ID to filter provenance results.
    #[arg(long)]
    pub id: Option<String>,
    /// Path to the manifest. Its directory is the workspace root.
    #[arg(long, default_value = "tracewerk.toml")]
    pub manifest: PathBuf,
    /// Output format.
    #[arg(long, value_enum, default_value = "json")]
    pub format: QueryFormat,
}

#[derive(Debug, Args)]
pub struct CategoriesArgs {
    /// Path to the manifest. Its directory is the workspace root.
    #[arg(long, default_value = "tracewerk.toml")]
    pub manifest: PathBuf,
    /// Output format.
    #[arg(long, value_enum, default_value = "json")]
    pub format: QueryFormat,
    /// Scope rows to this category path (or `Uncategorized`).
    #[arg(long)]
    pub group: Option<String>,
    /// Include descendant branches when `--group` is set.
    #[arg(long)]
    pub descendants: bool,
    /// Case-insensitive substring filter over ID, title, and group path.
    #[arg(long)]
    pub search: Option<String>,
    /// Filter by verification state label.
    #[arg(long)]
    pub health: Option<String>,
    /// Filter by requirement kind (for example `REQ` or `HLR`).
    #[arg(long)]
    pub kind: Option<String>,
    /// One-based page number.
    #[arg(long)]
    pub page: Option<usize>,
    /// Number of rows per page.
    #[arg(long)]
    pub page_size: Option<usize>,
}

pub fn run(args: &QueryArgs) -> u8 {
    match &args.command {
        QueryCommand::Categories(cat_args) => run_categories(cat_args),
        QueryCommand::Trace(trace_args) => run_trace(trace_args),
        QueryCommand::Repairs(repairs_args) => run_repairs(repairs_args),
        QueryCommand::Matrix(matrix_args) => run_matrix(matrix_args),
        QueryCommand::Overview(ov_args) => run_overview(ov_args),
        QueryCommand::Provenance(prov_args) => run_provenance(prov_args),
    }
}

fn validate_paging(page: Option<usize>, page_size: Option<usize>) -> bool {
    if page == Some(0) {
        eprintln!("ERROR: E_CLI: --page must be at least 1");
        return false;
    }
    if page_size == Some(0) {
        eprintln!("ERROR: E_CLI: --page-size must be at least 1");
        return false;
    }
    true
}

fn write_text_stdout(text: &str) -> u8 {
    if let Err(err) = io::stdout().write_all(text.as_bytes()) {
        eprintln!("ERROR: E_IO: failed to write stdout: {err}");
        return 2;
    }
    0
}

fn write_json_result(format: QueryFormat, rendered: Result<String, serde_json::Error>) -> u8 {
    let rendered = match format {
        QueryFormat::Json => match rendered {
            Ok(json) => format!("{json}\n"),
            Err(err) => {
                eprintln!("ERROR: E_IO: failed to serialize query output: {err}");
                return 2;
            }
        },
    };
    write_text_stdout(&rendered)
}

fn run_overview(args: &OverviewArgs) -> u8 {
    let query = OverviewQuery {
        active_id: args.active_id.clone(),
        priority_limit: args.priority_limit,
    };
    let result = match query_overview_workspace(&args.manifest, &query) {
        Ok(result) => result,
        Err(diagnostics) => {
            for diag in diagnostics {
                eprintln!("{diag}");
            }
            return 2;
        }
    };
    write_json_result(args.format, serde_json::to_string_pretty(&result))
}

fn run_trace(args: &TraceArgs) -> u8 {
    let Some(depth) = TraceDepth::parse(&args.depth) else {
        eprintln!("ERROR: E_CLI: --depth must be 1, 2, or all");
        return 2;
    };
    let Some(direction) = TraceDirection::parse(&args.direction) else {
        eprintln!("ERROR: E_CLI: --direction must be upstream, downstream, or both");
        return 2;
    };
    let query = TraceQuery {
        focus_id: args.id.clone(),
        depth,
        direction,
    };
    let result = match query_trace_workspace(&args.manifest, &query) {
        Ok(result) => result,
        Err(diagnostics) => {
            for diag in diagnostics {
                eprintln!("{diag}");
            }
            return 2;
        }
    };
    write_json_result(args.format, serde_json::to_string_pretty(&result))
}

fn run_repairs(args: &RepairsArgs) -> u8 {
    if !validate_paging(args.page, args.page_size) {
        return 2;
    }
    let Some(group_by) = RepairGroupBy::parse(&args.group_by) else {
        eprintln!("ERROR: E_CLI: --group-by must be cause-category or source");
        return 2;
    };
    let query = RepairsQuery {
        search: args.search.clone(),
        category: args.category.clone(),
        group_by,
        page: args.page,
        page_size: args.page_size,
    };
    let result = match query_repairs_workspace(&args.manifest, &query) {
        Ok(result) => result,
        Err(diagnostics) => {
            for diag in diagnostics {
                eprintln!("{diag}");
            }
            return 2;
        }
    };
    write_json_result(args.format, serde_json::to_string_pretty(&result))
}

fn run_matrix(args: &MatrixArgs) -> u8 {
    if !validate_paging(args.page, args.page_size) {
        return 2;
    }
    let Some(order) = MatrixOrder::parse(&args.order) else {
        eprintln!("ERROR: E_CLI: --order must be id or gaps-first");
        return 2;
    };
    let columns = if let Some(raw) = args.columns.as_ref() {
        let parsed: Vec<String> = raw
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if parsed.is_empty() || parsed.iter().any(|c| !is_valid_matrix_column(c)) {
            eprintln!(
                "ERROR: E_CLI: --columns must be a comma-separated subset of arch, impl, ver_link, junit_run"
            );
            return 2;
        }
        Some(parsed)
    } else {
        None
    };
    let query = MatrixQuery {
        group: args.group.clone(),
        descendants: args.descendants,
        site: args.site.clone(),
        gaps_only: args.gaps_only,
        failed_only: args.failed_only,
        order,
        columns,
        page: args.page,
        page_size: args.page_size,
    };
    let result = match query_matrix_workspace(&args.manifest, &query) {
        Ok(result) => result,
        Err(diagnostics) => {
            for diag in diagnostics {
                eprintln!("{diag}");
            }
            return 2;
        }
    };
    match args.format {
        MatrixFormat::Json => {
            write_json_result(QueryFormat::Json, serde_json::to_string_pretty(&result))
        }
        MatrixFormat::Csv => write_text_stdout(&render_matrix_csv(&result)),
    }
}

fn run_categories(args: &CategoriesArgs) -> u8 {
    if !validate_paging(args.page, args.page_size) {
        return 2;
    }

    let query = CategoryQuery {
        group: args.group.clone(),
        descendants: args.descendants,
        search: args.search.clone(),
        health: args.health.clone(),
        kind: args.kind.clone(),
        page: args.page,
        page_size: args.page_size,
    };

    let result = match query_categories_workspace(&args.manifest, &query) {
        Ok(result) => result,
        Err(diagnostics) => {
            for diag in diagnostics {
                eprintln!("{diag}");
            }
            return 2;
        }
    };

    write_json_result(args.format, serde_json::to_string_pretty(&result))
}

fn run_provenance(args: &ProvenanceArgs) -> u8 {
    let query = ProvenanceQuery {
        id: args.id.clone(),
    };
    let result = match query_evidence_provenance_workspace(&args.manifest, &query) {
        Ok(result) => result,
        Err(diagnostics) => {
            for diag in diagnostics {
                eprintln!("{diag}");
            }
            return 2;
        }
    };
    write_json_result(args.format, serde_json::to_string_pretty(&result))
}
