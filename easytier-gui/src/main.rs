#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() && args.iter().any(|a| a != "--no-elevate") {
        easytier_gui::run_cli()
    } else {
        easytier_gui::run_gui()
    }
}
