//! `tracewerk check [--manifest PATH] [--intermediate PATH]... [--format FMT] [--out PATH]`.
//!
//! This command validates the traceability graph, evaluates coverage, writes every diagnostic
//! to stderr and the report to stdout or files. The exit code is 2 for an input error, 1 for
//! a violation or a strict coverage failure, else 0.

use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use clap::{Args, ValueEnum};
use tracewerk_core::check::{CheckOutcome, GateSettings, check_intermediates_in, check_workspace};
use tracewerk_core::error::Diagnostic;
use tracewerk_core::error::E_CLI;
use tracewerk_core::extract::FileIdentity;
use tracewerk_core::manifest::{Manifest, load_gate_config, load_manifest};
use tracewerk_core::report::{CheckReport, build_check_report, render_json, render_terminal};
use tracewerk_core::report_markdown::render_markdown;

use super::output::{publish, same_destination, write_output};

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
fn manifest_or_exit(path: &Path) -> Result<Manifest, u8> {
    load_manifest(path).map_err(|error| {
        eprintln!("{error}");
        2
    })
}

/// Identity of a file, or `None` when it cannot be opened.
fn identity_of(path: &Path) -> Option<FileIdentity> {
    fs::File::open(path)
        .ok()
        .and_then(|file| FileIdentity::of(&file))
}

/// Identities of the files an intermediate input describes, found under any of `roots`. A
/// report must not replace one of them. A named file that does not exist under a root cannot be
/// replaced there, so it is skipped.
fn referenced_sources(outcome: &CheckOutcome, roots: &[PathBuf]) -> Vec<Option<FileIdentity>> {
    let Some(graph) = &outcome.intermediate else {
        return Vec::new();
    };
    let names: BTreeSet<&str> = graph
        .requirements
        .iter()
        .map(|r| r.file.as_str())
        .chain(graph.links.iter().map(|l| l.file.as_str()))
        .chain(graph.test_results.iter().map(|t| t.file.as_str()))
        .chain(graph.malformed_tokens.iter().map(|t| t.file.as_str()))
        .chain(graph.warnings.iter().map(|w| w.file.as_str()))
        .filter(|name| !name.is_empty())
        .collect();
    names
        .into_iter()
        .flat_map(|name| roots.iter().map(move |root| root.join(name)))
        .filter(|path| path.exists())
        .map(|path| identity_of(&path))
        .collect()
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
        let root = match args.manifest.as_deref().and_then(Path::parent) {
            Some(parent) if !parent.as_os_str().is_empty() => parent,
            _ => Path::new("."),
        };
        let mut outcome = check_intermediates_in(root, &args.intermediate, &settings);
        // An output file must replace neither an input file nor a source file it describes.
        let mut identities: Vec<_> = args.intermediate.iter().map(|p| identity_of(p)).collect();
        // Source paths are relative to the workspace that made the intermediate file. That is
        // the root (current directory or manifest directory) or the directory of the file.
        let mut roots = vec![root.to_path_buf()];
        for file in &args.intermediate {
            let dir = match file.parent() {
                Some(parent) if !parent.as_os_str().is_empty() => parent,
                _ => Path::new("."),
            };
            if !roots.iter().any(|known| known == dir) {
                roots.push(dir.to_path_buf());
            }
        }
        identities.extend(referenced_sources(&outcome, &roots));
        outcome.source_identities = identities;
        return Ok(outcome);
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
    if let (Some(json), Some(md)) = (&args.json_out, &args.md_out)
        && same_destination(json, md)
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
        Ok(()) => outcome.exit_code,
        Err(diagnostic) => {
            eprintln!("{diagnostic}");
            2
        }
    }
}
