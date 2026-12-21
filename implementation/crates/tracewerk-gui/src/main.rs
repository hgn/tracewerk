#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod window;

use tracewerk_gui::model::{GuiAction, ViewModel};

fn main() {
    let launch_start = std::time::Instant::now();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let initial_manifest = match ViewModel::cli_action_from_args(&args) {
        GuiAction::Help => {
            print!("{}", ViewModel::cli_help_text());
            return;
        }
        GuiAction::Version => {
            println!("{}", ViewModel::cli_version_text());
            return;
        }
        GuiAction::Open(path) => path,
    };
    let mut model = ViewModel::empty();
    model.set_os_reduced_motion(ViewModel::detect_os_reduced_motion());
    window::run_with_start(model, initial_manifest, launch_start);
}
