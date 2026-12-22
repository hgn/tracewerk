//! `tracewerk check [--manifest PATH] [--intermediate PATH]... [--format FMT] [--out PATH]`.
//!
//! This command validates the traceability graph, evaluates coverage, writes every diagnostic
//! to stderr and the report to stdout or files. The exit code is 2 for an input error, 1 for
//! a violation or a strict coverage failure, else 0.

use std::io::Write;
use std::path::{Path, PathBuf};

use clap::Args;
use tracewerk_core::check::{
    CheckOutcome, GateSettings, check_intermediates_in, check_workspace_with_workers,
};
use tracewerk_core::error::Diagnostic;
use tracewerk_core::error::E_CLI;
use tracewerk_core::extract::FileIdentity;
use tracewerk_core::manifest::{GateMode, Manifest, load_gate_config, load_manifest};
use tracewerk_core::report::{CheckReport, build_check_report, render_json, render_terminal};
use tracewerk_core::report_markdown::render_markdown;

use super::output::{
    identity_of, intermediate_identities, publish, same_destination, write_output,
};
use super::{Format, workspace_root};

#[derive(Debug, Args)]
pub struct CheckArgs {
    /// Path to the manifest (default: ./tracewerk.toml). Its directory is the workspace root.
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
fn manifest_or_exit(path: &Path) -> Result<Manifest, u8> {
    load_manifest(path).map_err(|error| {
        eprintln!("{error}");
        2
    })
}

fn run_check(args: &CheckArgs) -> Result<CheckOutcome, u8> {
    if !args.intermediate.is_empty() {
        // An explicit manifest is validated, and only its gate settings are used.
        let settings = match &args.manifest {
            Some(path) => load_gate_config(path)
                .map(GateSettings::from)
                .map_err(|error| {
                    eprintln!("{error}");
                    2
                })?,
            None => GateSettings::default(),
        };
        let root = workspace_root(args.manifest.as_deref());
        let mut outcome = check_intermediates_in(root, &args.intermediate, &settings);
        if let Some(graph) = outcome
            .intermediate
            .as_ref()
            .filter(|_| has_file_output(args))
        {
            outcome.source_identities = intermediate_identities(graph, &args.intermediate, root);
            outcome
                .source_identities
                .extend(args.manifest.as_deref().map(identity_of));
        }
        return Ok(outcome);
    }
    let path = args
        .manifest
        .as_deref()
        .unwrap_or(Path::new("tracewerk.toml"));
    let manifest = manifest_or_exit(path)?;
    let mut outcome = check_workspace_with_workers(workspace_root(Some(path)), &manifest, Some(0));
    if has_file_output(args) {
        outcome.source_identities.push(identity_of(path));
    }
    Ok(outcome)
}

fn has_file_output(args: &CheckArgs) -> bool {
    args.out.is_some() || args.json_out.is_some() || args.md_out.is_some()
}

/// Writes the report. `--json-out` and `--md-out` each write their own file and leave stdout
/// empty. Otherwise `--format` picks one report for `--out` or stdout.
fn emit(
    args: &CheckArgs,
    report: &CheckReport,
    sources: &[Option<FileIdentity>],
) -> Result<(), Diagnostic> {
    if args.json_out.is_some() || args.md_out.is_some() {
        let files = [
            (&args.json_out, render_json(report)),
            (&args.md_out, render_markdown(report)),
        ];
        for (path, text) in &files {
            if let Some(path) = path {
                publish(path, sources, |file| file.write_all(text.as_bytes()))?;
            }
        }
        return Ok(());
    }
    let text = match args.format {
        Format::Terminal => render_terminal(report),
        Format::Json => render_json(report),
        Format::Markdown => render_markdown(report),
    };
    write_output(args.out.as_deref(), &text, sources)
}

pub fn run(args: &CheckArgs) -> u8 {
    // Both reports cannot share one file. Reject this before any report is written.
    if args
        .json_out
        .as_ref()
        .zip(args.md_out.as_ref())
        .is_some_and(|(json, md)| same_destination(json, md))
    {
        let message = "--json-out and --md-out name the same file";
        eprintln!("{}", Diagnostic::error(E_CLI, None, None, message));
        return 2;
    }
    let outcome = match run_check(args) {
        Ok(outcome) => outcome,
        Err(code) => return code,
    };
    for diagnostic in &outcome.diagnostics {
        eprintln!("{diagnostic}");
    }
    // An input error leaves no report to write.
    let Some(report) = build_check_report(&outcome) else {
        return outcome.exit_code;
    };
    match emit(args, &report, &outcome.source_identities) {
        Ok(()) => {
            if args.format == Format::Terminal
                && args.json_out.is_none()
                && args.md_out.is_none()
                && outcome.violations.is_empty()
                && outcome.settings.gate_mode == GateMode::Strict
                && outcome.coverage.as_ref().is_some_and(|c| {
                    c.summary.coverage_percent_exact < outcome.settings.coverage_threshold
                })
            {
                eprintln!(
                    "coverage {:.2}% is below coverage_threshold {:.2}% (gate_mode strict)",
                    report.summary.coverage_percent, report.coverage_threshold
                );
            }
            outcome.exit_code
        }
        Err(diagnostic) => {
            eprintln!("{diagnostic}");
            2
        }
    }
}
