//! `tracewerk` command line. Thin shell over `tracewerk-core`.
#![forbid(unsafe_code)]

use std::process::ExitCode;

fn main() -> ExitCode {
    let code = tracewerk_cli::main_code(std::env::args_os(), &mut std::io::stderr().lock());
    ExitCode::from(code)
}
