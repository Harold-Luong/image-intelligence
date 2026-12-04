mod commands;
mod scan_commands;

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}!", name)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(scan_commands::ScanState::default())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            greet,
            commands::compare_images,
            scan_commands::scan_images,
            scan_commands::recluster_images
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
