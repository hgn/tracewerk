//! `tracewerk` command line. Thin shell over `tracewerk-core`.
#![forbid(unsafe_code)]

use clap::Parser;
use tracewerk_cli::{Cli, commands};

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
