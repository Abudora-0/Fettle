#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if std::env::args().any(|a| a == "--spike") {
        println!("{}", serde_json::to_string_pretty(&fettle_lib::spike_report()).unwrap_or_default());
        return;
    }
    fettle_lib::run();
}
