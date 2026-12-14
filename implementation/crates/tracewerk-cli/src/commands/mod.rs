//! Subcommand dispatch. Every command returns the process exit code.

pub mod check;
pub mod extract;
pub mod id;
pub mod impact;
pub mod new_id;
mod output;
pub mod query;

use std::path::Path;

use clap::ValueEnum;

use crate::{Cli, Command};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Format {
    Terminal,
    Json,
    Markdown,
}

fn workspace_root(manifest: Option<&Path>) -> &Path {
    manifest
        .and_then(Path::parent)
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

pub fn run(cli: Cli) -> u8 {
    match cli.command {
        Command::Check(args) => check::run(&args),
        Command::Extract(args) => extract::run(&args),
        Command::Id(args) => id::run(&args),
        Command::Impact(args) => impact::run(&args),
        Command::NewId(args) => new_id::run(&args),
        Command::Query(args) => query::run(&args),
    }
}
