//! `tracewerk new-id [--manifest PATH] --format json`: prepare a New ID draft from stdin (`REQ-0154`).

use std::io::{self, Read, Write};
use std::path::PathBuf;

use clap::{Args, ValueEnum};
use tracewerk_core::{NewIdRequest, prepare_new_id_workspace};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum NewIdOutputFormat {
    Json,
}

#[derive(Debug, Args)]
#[command(after_help = "\
Stdin JSON keys (unknown keys are rejected):
  mode                requirement (default), evidence, or batch
  format              markdown (default), yaml, or id
  title               draft title string (default: \"\")
  description         draft description string (default: \"\")
  category            group path string or null
  parent_id           parent Tracewerk ID string or null
  evidence_target_id  target requirement ID string or null
  evidence_role       ARCH, IMPL, VER, or null
  batch_count         integer (2..=20) or null
  draft_ids           array of previously generated IDs
  excluded_ids        array of IDs to exclude from generation")]
pub struct NewIdArgs {
    /// Optional path to `tracewerk.toml`. Omit for a standalone draft without a workspace.
    #[arg(long)]
    pub manifest: Option<PathBuf>,
    /// Output format.
    #[arg(long, value_enum, default_value = "json")]
    pub format: NewIdOutputFormat,
}

pub fn run(args: &NewIdArgs) -> u8 {
    let mut input = String::new();
    if let Err(err) = io::stdin().read_to_string(&mut input) {
        eprintln!("ERROR: E_IO: failed to read stdin: {err}");
        return 2;
    }
    let request: NewIdRequest = match serde_json::from_str(&input) {
        Ok(req) => req,
        Err(err) => {
            eprintln!("ERROR: E_CLI: invalid New ID request JSON: {err}");
            return 2;
        }
    };
    let result = match prepare_new_id_workspace(args.manifest.as_deref(), &request) {
        Ok(res) => res,
        Err(diagnostics) => {
            for diag in diagnostics {
                eprintln!("{diag}");
            }
            return 2;
        }
    };
    let NewIdOutputFormat::Json = args.format;
    match serde_json::to_string_pretty(&result) {
        Ok(json) => {
            let stdout = io::stdout();
            let mut out = stdout.lock();
            if writeln!(out, "{json}").is_err() {
                eprintln!("ERROR: E_IO: failed to write stdout");
                return 2;
            }
            0
        }
        Err(err) => {
            eprintln!("ERROR: E_CLI: failed to serialize New ID result: {err}");
            2
        }
    }
}
