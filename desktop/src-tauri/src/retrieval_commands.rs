use crate::{operation_state::OperationState, scan_commands::ScanState};
use dinov2_engine::{
    folder_scan::{ScanProgress, index_folder},
    image_retrieval::{
        CollectionInfo, RetrievalOptions, RetrievalResponse, retrieve_similar_images as retrieve,
    },
};
use dinov2_engine::{
    multiscale::{FeatureMemory, ViewPreview, preview_views},
    multiscale_retrieval::{PreparationResponse, prepare_multiscale, retrieve_multiscale},
    multiscale_similarity::MultiScaleOptions,
};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};
use tauri::{AppHandle, Manager, State, ipc::Channel};

#[derive(Default)]
pub struct MultiScaleState(pub Arc<Mutex<FeatureMemory>>);

#[tauri::command]
pub fn indexed_collection(state: State<'_, ScanState>) -> Result<Option<CollectionInfo>, String> {
    Ok(state
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .as_ref()
        .map(|s| s.collection_info()))
}

#[tauri::command]
pub async fn index_image_collection(
    app: AppHandle,
    state: State<'_, ScanState>,
    operations: State<'_, OperationState>,
    directory: String,
    on_progress: Channel<ScanProgress>,
) -> Result<CollectionInfo, String> {
    let operation = operations.begin()?;
    let data = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let state = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = operation;
        *state.lock().map_err(|e| e.to_string())? = None;
        std::fs::create_dir_all(&data).map_err(|e| e.to_string())?;
        let model =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../models/dinov2-small.onnx");
        let snapshot = index_folder(
            &PathBuf::from(directory),
            &model,
            &data.join("embeddings.db"),
            |p| {
                let _ = on_progress.send(p);
            },
        )
        .map_err(|e| e.to_string())?;
        let info = snapshot.collection_info();
        *state.lock().map_err(|e| e.to_string())? = Some(Arc::new(snapshot));
        Ok(info)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn retrieve_similar_images(
    app: AppHandle,
    state: State<'_, ScanState>,
    operations: State<'_, OperationState>,
    query_image: String,
    options: RetrievalOptions,
) -> Result<RetrievalResponse, String> {
    let operation = operations.begin()?;
    options.validate().map_err(|e| e.to_string())?;
    let snapshot = state
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .clone()
        .ok_or("Chưa có bộ ảnh. Hãy lập chỉ mục hoặc quét thư mục trước.")?;
    let data = app.path().app_data_dir().map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = operation;
        let model =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../models/dinov2-small.onnx");
        retrieve(
            &snapshot,
            &PathBuf::from(query_image),
            &model,
            &data.join("embeddings.db"),
            &options,
        )
        .map_err(|e| format!("Không thể tìm ảnh: {e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn retrieve_multiscale_images(
    app: AppHandle,
    state: State<'_, ScanState>,
    operations: State<'_, OperationState>,
    memory: State<'_, MultiScaleState>,
    query_image: String,
    options: RetrievalOptions,
    config: MultiScaleOptions,
    on_progress: Channel<ScanProgress>,
) -> Result<RetrievalResponse, String> {
    let operation = operations.begin()?;
    options.validate().map_err(|e| e.to_string())?;
    config.validate().map_err(|e| e.to_string())?;
    let snapshot = state
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .clone()
        .ok_or("Chưa có bộ ảnh")?;
    let data = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let memory = Arc::clone(&memory.0);
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = operation;
        let model =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../models/dinov2-small.onnx");
        retrieve_multiscale(
            &snapshot,
            &PathBuf::from(query_image),
            &model,
            &data.join("embeddings.db"),
            &options,
            &config,
            &mut *memory.lock().map_err(|e| e.to_string())?,
            |p| {
                let _ = on_progress.send(p);
            },
        )
        .map_err(|e| format!("Không thể tìm ảnh multi-scale: {e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn prepare_multiscale_collection(
    app: AppHandle,
    state: State<'_, ScanState>,
    operations: State<'_, OperationState>,
    memory: State<'_, MultiScaleState>,
    config: MultiScaleOptions,
    on_progress: Channel<ScanProgress>,
) -> Result<PreparationResponse, String> {
    let operation = operations.begin()?;
    let snapshot = state
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .clone()
        .ok_or("Chưa có bộ ảnh")?;
    let data = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let memory = Arc::clone(&memory.0);
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = operation;
        let model =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../models/dinov2-small.onnx");
        prepare_multiscale(
            &snapshot,
            &model,
            &data.join("embeddings.db"),
            &config,
            &mut *memory.lock().map_err(|e| e.to_string())?,
            |p| {
                let _ = on_progress.send(p);
            },
        )
        .map_err(|e| format!("Không thể chuẩn bị multi-scale: {e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn image_view_previews(image_path: String) -> Result<Vec<ViewPreview>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        preview_views(&PathBuf::from(image_path))
            .map_err(|e| format!("Không thể xem vùng ảnh: {e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}
