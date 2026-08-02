// 防止 release 模式下 Windows 出现多余控制台窗口，勿删。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod error;
mod ir;
mod paths;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            commands::detect_tools,
            commands::read_config,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
