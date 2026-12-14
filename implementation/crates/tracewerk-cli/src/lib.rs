//! `tracewerk` command line. Thin shell over `tracewerk-core`.
//!
//! The library exists so tests can drive a command in process with an injected clock.
#![forbid(unsafe_code)]

pub mod commands;

use std::ffi::OsString;
use std::io::Write;

use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(name = "tracewerk", version, about = "Git-native traceability engine")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Validate integrity and report violations.
    Check(commands::check::CheckArgs),
    /// Run the source adapters and write the canonical intermediate file.
    Extract(commands::extract::ExtractArgs),
    /// Generate Tracewerk IDs and optional policy files.
    Id(commands::id::IdArgs),
    /// Find requirements and links affected by a change.
    Impact(commands::impact::ImpactArgs),
    /// Prepare a New ID draft, title matches, snippet, and paste target from JSON stdin.
    NewId(commands::new_id::NewIdArgs),
    /// Run headless workspace queries.
    Query(commands::query::QueryArgs),
}

/// Parses `argv`, runs the command, and returns the process exit code.
///
/// `main` only wraps this function, so tests see the same exit code the process returns.
/// Help and version text go to the real stdout and exit 0. A bad command line writes one
/// `E_CLI` line to `stderr` and exits 2.
pub fn main_code<I, T>(argv: I, stderr: &mut impl Write) -> u8
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    match Cli::try_parse_from(argv) {
        Ok(cli) => commands::run(cli),
        Err(error) if !error.use_stderr() => {
            let _ = error.print();
            0
        }
        Err(error) => {
            let text = error.to_string();
            let first = text.lines().next().unwrap_or_default();
            let message = first.strip_prefix("error: ").unwrap_or(first);
            let _ = writeln!(stderr, "ERROR: E_CLI: {message}");
            2
        }
    }
}
