use crate::operation_state::SearchState;
use crate::{operation_state::OperationState, scan_commands::ScanState};
use dinov2_engine::multireference_retrieval::{
    MultiReferenceOptions, MultiReferenceResponse, retrieve_multireference,
};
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

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MultiReferenceRequest {
    pub request_id: String,
    pub query_images: Vec<String>,
    pub options: RetrievalOptions,
    pub fusion: MultiReferenceOptions,
}

#[derive(serde::Serialize)]
pub struct SearchError {
    code: &'static str,
    message: String,
}
impl From<String> for SearchError {
    fn from(message: String) -> Self {
        Self {
            code: "search_failed",
            message,
        }
    }
}

#[tauri::command]
pub fn cancel_image_search(
    searches: State<'_, SearchState>,
    request_id: String,
) -> Result<bool, String> {
    // Cancellation must not acquire OperationState or FeatureMemory, held by the worker.
    searches.cancel(&request_id)
}

#[tauri::command]
pub async fn retrieve_reference_images(
    app: AppHandle,
    state: State<'_, ScanState>,
    operations: State<'_, OperationState>,
    searches: State<'_, SearchState>,
    memory: State<'_, MultiScaleState>,
    request: MultiReferenceRequest,
    on_progress: Channel<ScanProgress>,
) -> Result<MultiReferenceResponse, SearchError> {
    let operation = operations.begin()?;
    let search = searches.begin(request.request_id)?;
    let snapshot = state
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .clone()
        .ok_or_else(|| "Chưa có bộ ảnh".to_string())?;
    let data = crate::storage_paths::data(&app).map_err(|e| e.to_string())?;
    let memory = Arc::clone(&memory.0);
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = operation;
        let model =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../models/dinov2-small.onnx");
        let paths = request
            .query_images
            .iter()
            .map(PathBuf::from)
            .collect::<Vec<_>>();
        retrieve_multireference(
            &snapshot,
            &paths,
            &model,
            &data.join("embeddings.db"),
            &request.options,
            &request.fusion,
            &mut *memory.lock().map_err(|e| e.to_string())?,
            &search.token,
            |p| {
                let _ = on_progress.send(p);
            },
        )
        .map_err(|e| SearchError {
            code: if e
                .downcast_ref::<dinov2_engine::search_control::SearchCancelled>()
                .is_some()
            {
                "cancelled"
            } else {
                "search_failed"
            },
            message: format!("{e:#}"),
        })
    })
    .await
    .map_err(|e| SearchError::from(e.to_string()))?
}

#[derive(serde::Serialize)]
pub struct ReferenceSelection {
    paths: Vec<String>,
    warnings: Vec<String>,
}

#[tauri::command]
pub async fn authorize_reference_images(
    app: AppHandle,
    image_paths: Vec<String>,
) -> Result<ReferenceSelection, String> {
    if image_paths.len() > 20 {
        return Err("Chỉ có thể thêm tối đa 20 ảnh mẫu mỗi lần".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let mut selection = ReferenceSelection {
            paths: Vec::new(),
            warnings: Vec::new(),
        };
        for input in image_paths {
            let outcome = (|| -> Result<String, String> {
                let (path, _, _) = dinov2_engine::multireference_retrieval::inspect_reference(
                    &PathBuf::from(&input),
                )
                .map_err(|e| e.to_string())?;
                app.asset_protocol_scope()
                    .allow_file(&path)
                    .map_err(|e| e.to_string())?;
                path.to_str()
                    .map(str::to_owned)
                    .ok_or_else(|| "Đường dẫn không phải Unicode".into())
            })();
            match outcome {
                Ok(path) => selection.paths.push(path),
                Err(e) => selection.warnings.push(format!("{input}: {e}")),
            }
        }
        Ok(selection)
    })
    .await
    .map_err(|e| e.to_string())?
}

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
    duplicates: State<'_, crate::duplicate_commands::DuplicateState>,
    operations: State<'_, OperationState>,
    directory: String,
    on_progress: Channel<ScanProgress>,
) -> Result<CollectionInfo, String> {
    let operation = operations.begin()?;
    duplicates.invalidate()?;
    let data = crate::storage_paths::data(&app).map_err(|e| e.to_string())?;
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
    let data = crate::storage_paths::data(&app).map_err(|e| e.to_string())?;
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
    let data = crate::storage_paths::data(&app).map_err(|e| e.to_string())?;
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
    let data = crate::storage_paths::data(&app).map_err(|e| e.to_string())?;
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
