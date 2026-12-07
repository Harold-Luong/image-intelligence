mod commands;
mod duplicate_commands;
mod operation_state;
mod retrieval_commands;
mod scan_commands;

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}!", name)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(scan_commands::ScanState::default())
        .manage(retrieval_commands::MultiScaleState::default())
        .manage(duplicate_commands::DuplicateState::default())
        .manage(operation_state::OperationState::default())
        .manage(operation_state::SearchState::default())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            greet,
            commands::compare_images,
            scan_commands::scan_images,
            scan_commands::recluster_images,
            retrieval_commands::indexed_collection,
            retrieval_commands::index_image_collection,
            retrieval_commands::retrieve_similar_images,
            retrieval_commands::retrieve_multiscale_images,
            retrieval_commands::prepare_multiscale_collection,
            retrieval_commands::image_view_previews,
            retrieval_commands::retrieve_reference_images,
            retrieval_commands::cancel_image_search,
            retrieval_commands::authorize_reference_images,
            duplicate_commands::scan_duplicate_images,
            duplicate_commands::recycle_duplicate_group
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
