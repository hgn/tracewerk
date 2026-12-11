//! Subcommand dispatch. Every command returns the process exit code.

pub mod check;
pub mod extract;
pub mod id;
mod output;

use crate::{Cli, Command};

pub fn run(cli: Cli) -> u8 {
    match cli.command {
        Command::Check(args) => check::run(&args),
        Command::Extract(args) => extract::run(&args),
        Command::Id(args) => id::run(&args),
    }
}
