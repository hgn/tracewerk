//! Subcommand dispatch. Every command returns the process exit code.

pub mod extract;

use crate::{Cli, Command};

pub fn run(cli: Cli) -> u8 {
    match cli.command {
        Command::Extract(args) => extract::run(&args),
    }
}
