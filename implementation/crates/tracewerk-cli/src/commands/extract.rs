//! `tracewerk extract [--manifest PATH] [--out PATH]`.

use std::path::{Path, PathBuf};

use clap::Args;
use tracewerk_core::error::Diagnostic;
use tracewerk_core::extract::extract_workspace_with_workers;
use tracewerk_core::manifest::load_manifest;

use super::output::write_output;

#[derive(Debug, Args)]
pub struct ExtractArgs {
    /// Path to the manifest. Its directory is the workspace root.
    #[arg(long, default_value = "tracewerk.toml")]
    manifest: PathBuf,
    /// Write the intermediate file here instead of stdout.
    #[arg(long)]
    out: Option<PathBuf>,
}

fn report(diagnostic: &Diagnostic) {
    eprintln!("{diagnostic}");
}

pub fn run(args: &ExtractArgs) -> u8 {
    let manifest = match load_manifest(&args.manifest) {
        Ok(manifest) => manifest,
        Err(diagnostic) => {
            report(&diagnostic);
            return 2;
        }
    };
    let workspace = match args.manifest.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    let outcome = extract_workspace_with_workers(workspace, &manifest, Some(0));
    outcome.diagnostics.iter().for_each(report);
    if let Some(intermediate) = &outcome.intermediate {
        let json = intermediate.to_canonical_json();
        let sources = &outcome.source_identities;
        if let Err(diagnostic) = write_output(args.out.as_deref(), &json, sources) {
            report(&diagnostic);
            return 2;
        }
    }
    outcome.exit_code
}
