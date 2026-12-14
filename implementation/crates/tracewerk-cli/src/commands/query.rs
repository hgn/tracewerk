//! CLI entry point for headless workspace queries (`REQ-0131`, `REQ-0141`).

use std::io::{self, Write};
use std::path::PathBuf;

use clap::{Args, Subcommand, ValueEnum};
use tracewerk_core::{CategoryQuery, query_categories_workspace};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum QueryFormat {
    Json,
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
    }
}

fn run_categories(args: &CategoriesArgs) -> u8 {
    if args.page == Some(0) {
        eprintln!("ERROR: E_CLI: --page must be at least 1");
        return 2;
    }
    if args.page_size == Some(0) {
        eprintln!("ERROR: E_CLI: --page-size must be at least 1");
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

    let rendered = match args.format {
        QueryFormat::Json => match serde_json::to_string_pretty(&result) {
            Ok(json) => format!("{json}\n"),
            Err(err) => {
                eprintln!("ERROR: E_IO: failed to serialize query output: {err}");
                return 2;
            }
        },
    };

    if let Err(err) = io::stdout().write_all(rendered.as_bytes()) {
        eprintln!("ERROR: E_IO: failed to write stdout: {err}");
        return 2;
    }
    0
}
