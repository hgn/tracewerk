#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod window;

use tracewerk_gui::model::ViewModel;

fn main() {
    let launch_start = std::time::Instant::now();
    let args: Vec<String> = std::env::args().skip(1).collect();
    window::run_with_start(ViewModel::open_from_args(&args), launch_start);
}
