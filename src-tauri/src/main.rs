// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// CEF starts this same executable again for its renderer, GPU and utility processes; the macro
// runs those and returns before the app (or the command line) is built.
#[tauri_runtime_cef::cef_entry_point]
fn main() {
    laufzeit_lib::run()
}
