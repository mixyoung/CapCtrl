#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use screen_guardian_core::{enumerate_windows, set_window_display_affinity};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct WindowInfo {
    hwnd: isize,
    pid: u32,
    executable_path: String,
    window_title: String,
    class_name: String,
    is_protected: bool,
}

#[tauri::command]
fn enumerate_windows_command() -> Result<Vec<WindowInfo>, String> {
    match enumerate_windows() {
        Ok(windows) => {
            let window_infos: Vec<WindowInfo> = windows
                .into_iter()
                .map(|w| WindowInfo {
                    hwnd: w.hwnd,
                    pid: w.pid,
                    executable_path: w.executable_path,
                    window_title: w.window_title,
                    class_name: w.class_name,
                    is_protected: w.is_protected,
                })
                .collect();
            Ok(window_infos)
        }
        Err(e) => Err(format!("获取窗口列表失败: {}", e)),
    }
}

#[tauri::command]
fn set_window_display_affinity_command(hwnd: isize, affinity: u32) -> Result<(), String> {
    match set_window_display_affinity(hwnd, affinity) {
        Ok(_) => Ok(()),
        Err(e) => Err(format!("设置窗口显示亲和性失败: {}", e)),
    }
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            enumerate_windows_command,
            set_window_display_affinity_command
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}