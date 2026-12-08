mod commands;
mod duplicate_commands;
mod face_commands;
mod library_commands;
mod operation_state;
mod retrieval_commands;
mod scan_commands;
mod storage_paths;

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}!", name)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(face_commands::FaceState::default())
        .manage(scan_commands::ScanState::default())
        .manage(retrieval_commands::MultiScaleState::default())
        .manage(duplicate_commands::DuplicateState::default())
        .manage(operation_state::OperationState::default())
        .manage(operation_state::SearchState::default())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let database = storage_paths::data(app.handle())?.join("embeddings.db");
            dinov2_engine::library::LibraryStore::open(&database)?.recover_interrupted()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            greet,
            library_commands::library_current,
            library_commands::library_index,
            library_commands::library_history,
            library_commands::library_files,
            library_commands::library_control,
            library_commands::library_storage,
            library_commands::library_maintain,
            face_commands::face_cache_status,
            face_commands::set_face_cache_verification,
            face_commands::authorize_face_image,
            face_commands::process_face_image,
            face_commands::compare_face_sets,
            face_commands::set_face_excluded,
            face_commands::release_face_processing,
            face_commands::cancel_face_operation,
            face_commands::scan_face_folder,
            face_commands::regroup_face_folder,
            face_commands::face_folder_snapshot,
            face_commands::scan_face_library,
            face_commands::face_library_snapshot,
            face_commands::search_face_library,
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
