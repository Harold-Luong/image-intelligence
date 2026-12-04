use dinov2_engine::folder_scan::{ScanProgress, ScanResult, ScanSnapshot, scan_folder};

use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use tauri::{AppHandle, Manager, State, ipc::Channel};

// Application state.
#[derive(Default)]
pub struct ScanState(Mutex<Option<Arc<ScanSnapshot>>>);

// Scan folder and extract embeddings.
#[tauri::command]
pub async fn scan_images(
    app: AppHandle,
    state: State<'_, ScanState>,
    directory: String,
    threshold: f32,
    on_progress: Channel<ScanProgress>,
) -> Result<ScanResult, String> {
    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;

    fs::create_dir_all(&data_dir).map_err(|e| e.to_string())?;

    let cache_path = data_dir.join("embeddings.db");

    let (result, snapshot) = tauri::async_runtime::spawn_blocking(move || {
        let model_path =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../models/dinov2-small.onnx");

        scan_folder(
            &PathBuf::from(directory),
            &model_path,
            &cache_path,
            threshold,
            |progress| {
                let _ = on_progress.send(progress);
            },
        )
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())??;

    *state.0.lock().map_err(|e| e.to_string())? = Some(Arc::new(snapshot));

    Ok(result)
}

// Regroup images without running inference.
#[tauri::command]
pub async fn recluster_images(
    state: State<'_, ScanState>,
    threshold: f32,
) -> Result<ScanResult, String> {
    let snapshot = state
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .clone()
        .ok_or_else(|| "Please scan a folder first".to_string())?;

    tauri::async_runtime::spawn_blocking(move || {
        snapshot.recluster(threshold).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
