//! `tracewerk` command line. Thin shell over `tracewerk-core`.
//!
//! The library exists so tests can drive a command in process with an injected clock.
#![forbid(unsafe_code)]

pub mod commands;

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
