use dinov2_engine::folder_scan::{ScanProgress, ScanResult, ScanSnapshot, scan_folder};

use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use crate::operation_state::OperationState;
use tauri::{AppHandle, Manager, State, ipc::Channel};

// Application state.
#[derive(Default)]
pub struct ScanState(pub Arc<Mutex<Option<Arc<ScanSnapshot>>>>);

// Scan folder and extract embeddings.
#[tauri::command]
pub async fn scan_images(
    app: AppHandle,
    state: State<'_, ScanState>,
    duplicates: State<'_, crate::duplicate_commands::DuplicateState>,
    operations: State<'_, OperationState>,
    directory: String,
    threshold: f32,
    on_progress: Channel<ScanProgress>,
) -> Result<ScanResult, String> {
    let operation = operations.begin()?;
    duplicates.invalidate()?;
    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;

    fs::create_dir_all(&data_dir).map_err(|e| e.to_string())?;

    let cache_path = data_dir.join("embeddings.db");

    let snapshot_state = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = operation;
        *snapshot_state.lock().map_err(|e| e.to_string())? = None;
        let model_path =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../models/dinov2-small.onnx");

        let (result, snapshot) = scan_folder(
            &PathBuf::from(directory),
            &model_path,
            &cache_path,
            threshold,
            |progress| {
                let _ = on_progress.send(progress);
            },
        )
        .map_err(|e| e.to_string())?;
        *snapshot_state.lock().map_err(|e| e.to_string())? = Some(Arc::new(snapshot));
        Ok(result)
    })
    .await
    .map_err(|e| e.to_string())?
}

// Regroup images without running inference.
#[tauri::command]
pub async fn recluster_images(
    state: State<'_, ScanState>,
    operations: State<'_, OperationState>,
    threshold: f32,
) -> Result<ScanResult, String> {
    let operation = operations.begin()?;
    let snapshot = state
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .clone()
        .ok_or_else(|| "Please scan a folder first".to_string())?;

    tauri::async_runtime::spawn_blocking(move || {
        let _operation = operation;
        snapshot.recluster(threshold).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
