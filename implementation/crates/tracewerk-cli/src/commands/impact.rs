//! CLI entry point for impact reports.

use std::path::{Path, PathBuf};

use clap::{Args, ValueEnum};
use tracewerk_core::error::Diagnostic;
use tracewerk_core::impact::{
    ImpactDirection, ImpactOutcome, impact_intermediates_in, impact_workspace_with_workers,
};
use tracewerk_core::impact_report::{render_json, render_markdown, render_terminal};
use tracewerk_core::manifest::{load_gate_config, load_manifest};

use super::output::{identity_of, intermediate_identities, write_output};
use super::{Format, workspace_root};

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Direction {
    Upstream,
    Downstream,
    Both,
}

impl From<Direction> for ImpactDirection {
    fn from(direction: Direction) -> Self {
        match direction {
            Direction::Upstream => Self::Upstream,
            Direction::Downstream => Self::Downstream,
            Direction::Both => Self::Both,
        }
    }
}

#[derive(Debug, Args)]
pub struct ImpactArgs {
    /// Bare 16-character uppercase hex Tracewerk IDs.
    #[arg(required = true, value_name = "ID", allow_negative_numbers = true)]
    ids: Vec<String>,
    /// Path to the manifest (default: ./tracewerk.toml). Its directory is the workspace root.
    #[arg(long)]
    manifest: Option<PathBuf>,
    /// Read this intermediate file instead of the workspace. Repeat for more files.
    #[arg(long)]
    intermediate: Vec<PathBuf>,
    /// Which refinement links to follow.
    #[arg(long, value_enum, default_value = "both")]
    direction: Direction,
    /// Report format.
    #[arg(long, value_enum, default_value = "terminal")]
    format: Format,
    /// Write the report to this file instead of stdout.
    #[arg(long)]
    out: Option<PathBuf>,
}

fn evaluate(args: &ImpactArgs) -> Result<ImpactOutcome, Diagnostic> {
    let direction = args.direction.into();
    if args.intermediate.is_empty() {
        let path = args
            .manifest
            .as_deref()
            .unwrap_or(Path::new("tracewerk.toml"));
        let manifest = load_manifest(path)?;
        let mut outcome = impact_workspace_with_workers(
            workspace_root(Some(path)),
            &manifest,
            &args.ids,
            direction,
            Some(0),
        );
        if args.out.is_some() {
            outcome.source_identities.push(identity_of(path));
        }
        return Ok(outcome);
    }
    if let Some(path) = &args.manifest {
        load_gate_config(path)?;
    }
    let root = workspace_root(args.manifest.as_deref());
    let mut outcome = impact_intermediates_in(root, &args.intermediate, &args.ids, direction);
    if let Some(graph) = outcome.intermediate.as_ref().filter(|_| args.out.is_some()) {
        outcome.source_identities = intermediate_identities(graph, &args.intermediate, root);
        outcome
            .source_identities
            .extend(args.manifest.as_deref().map(identity_of));
    }
    Ok(outcome)
}

pub fn run(args: &ImpactArgs) -> u8 {
    let outcome = match evaluate(args) {
        Ok(outcome) => outcome,
        Err(diagnostic) => {
            eprintln!("{diagnostic}");
            return 2;
        }
    };
    for diagnostic in &outcome.diagnostics {
        eprintln!("{diagnostic}");
    }
    let Some(report) = &outcome.report else {
        return outcome.exit_code;
    };
    let text = match args.format {
        Format::Terminal => render_terminal(report),
        Format::Json => render_json(report),
        Format::Markdown => render_markdown(report),
    };
    match write_output(args.out.as_deref(), &text, &outcome.source_identities) {
        Ok(()) => outcome.exit_code,
        Err(diagnostic) => {
            eprintln!("{diagnostic}");
            2
        }
    }
}
