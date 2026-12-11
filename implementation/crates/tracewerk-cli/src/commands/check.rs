//! `tracewerk check [--manifest PATH] [--intermediate PATH]... [--format FMT] [--out PATH]`.
//!
//! This command validates the traceability graph and writes every diagnostic to stderr.
//! The exit code is 2 for an input error, 1 for a violation, else 0.

use std::path::{Path, PathBuf};

use clap::{Args, ValueEnum};
use tracewerk_core::check::{CheckOutcome, check_intermediates_in, check_workspace};
use tracewerk_core::manifest::load_manifest;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Format {
    Terminal,
    Json,
    Markdown,
}

#[derive(Debug, Args)]
pub struct CheckArgs {
    /// Path to the manifest. Its directory is the workspace root.
    #[arg(long)]
    manifest: Option<PathBuf>,
    /// Check this intermediate file instead of the workspace. Repeat for more files.
    #[arg(long)]
    intermediate: Vec<PathBuf>,
    /// Report format on stdout.
    #[arg(long, value_enum, default_value = "terminal")]
    format: Format,
    /// Write the report in the `--format` format to this file.
    #[arg(long, conflicts_with_all = ["json_out", "md_out"])]
    out: Option<PathBuf>,
    /// Write the JSON report to this file.
    #[arg(long)]
    json_out: Option<PathBuf>,
    /// Write the Markdown report to this file.
    #[arg(long)]
    md_out: Option<PathBuf>,
}

/// Loads a manifest. A failure is reported on stderr and gives exit code 2.
fn manifest_or_exit(path: &Path) -> Result<tracewerk_core::manifest::Manifest, u8> {
    load_manifest(path).map_err(|error| {
        eprintln!("{error}");
        2
    })
}

fn run_check(args: &CheckArgs) -> Result<CheckOutcome, u8> {
    if !args.intermediate.is_empty() {
        // An explicit manifest is validated even when the input is intermediate files.
        if let Some(path) = &args.manifest {
            manifest_or_exit(path)?;
        }
        let root = match args.manifest.as_deref().and_then(Path::parent) {
            Some(parent) if !parent.as_os_str().is_empty() => parent,
            _ => Path::new("."),
        };
        return Ok(check_intermediates_in(root, &args.intermediate));
    }
    let path = args
        .manifest
        .as_deref()
        .unwrap_or(Path::new("tracewerk.toml"));
    let manifest = manifest_or_exit(path)?;
    let root = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    Ok(check_workspace(root, &manifest))
}

pub fn run(args: &CheckArgs) -> u8 {
    match run_check(args) {
        Ok(outcome) => {
            for diagnostic in &outcome.diagnostics {
                eprintln!("{diagnostic}");
            }
            outcome.exit_code
        }
        Err(code) => code,
    }
}
