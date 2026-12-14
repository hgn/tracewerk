#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod window;

use tracewerk_gui::model::ViewModel;

fn main() {
    let launch_start = std::time::Instant::now();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let initial_manifest = ViewModel::manifest_path_from_args(&args);
    let mut model = ViewModel::empty();
    model.set_os_reduced_motion(ViewModel::detect_os_reduced_motion());
    window::run_with_start(model, initial_manifest, launch_start);
}
