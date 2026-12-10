//! Subcommand dispatch. Every command returns the process exit code.

pub mod extract;
pub mod id;

use crate::{Cli, Command};

pub fn run(cli: Cli) -> u8 {
    match cli.command {
        Command::Extract(args) => extract::run(&args),
        Command::Id(args) => id::run(&args),
    }
}
