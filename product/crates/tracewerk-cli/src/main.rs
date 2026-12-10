//! `tracewerk` command line. Thin shell over `tracewerk-core`.
#![forbid(unsafe_code)]

mod commands;

use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(name = "tracewerk", version, about = "Git-native traceability engine")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Run the source adapters and write the canonical intermediate file.
    Extract(commands::extract::ExtractArgs),
    /// Generate Tracewerk IDs and optional policy files.
    Id(commands::id::IdArgs),
}

fn main() {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) if !error.use_stderr() => {
            let _ = error.print();
            std::process::exit(0);
        }
        Err(error) => {
            let text = error.to_string();
            let first = text.lines().next().unwrap_or_default();
            let message = first.strip_prefix("error: ").unwrap_or(first);
            eprintln!("ERROR: E_CLI: {message}");
            std::process::exit(2);
        }
    };
    std::process::exit(i32::from(commands::run(cli)));
}
