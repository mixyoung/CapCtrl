#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use screen_guardian_core::{self, WindowInfo};
use tauri::{Manager, AppHandle, RunEvent};
use tauri::api::dialog::MessageDialogBuilder;
use tauri::api::dialog::MessageDialogKind;

#[tauri::command]
fn list_windows() -> Result<Vec<WindowInfo>, String> {
    screen_guardian_core::enumerate_windows().map_err(|e| e.to_string())
}

#[tauri::command]
fn set_protection(hwnd: isize, pid: u32, protect: bool) -> Result<(), String> {
    let affinity = if protect { 1 } else { 0 };
    screen_guardian_core::set_window_display_affinity_external(hwnd, pid, affinity)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn main() {
    let builder = tauri::Builder::default()
        .setup(|app| {
            let handle = app.handle().clone();
            // Try to acquire privileges at startup
            if let Err(e) = screen_guardian_core::init() {
                let msg = format!("Failed to acquire necessary privileges: {}. Please try running as Administrator.", e);
                MessageDialogBuilder::new("Privilege Warning", msg)
                    .kind(MessageDialogKind::Warning)
                    .show(|_| {});
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_windows,
            set_protection
        ]);

    builder
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
