use crate::{face_commands::FaceState, operation_state::OperationState, scan_commands::ScanState};
use dinov2_engine::{
    image_retrieval::CollectionInfo,
    library::{
        IndexConfig, Item, Job, Library, LibraryStore, engine::IndexEngine,
        maintenance::StorageStatus,
    },
};
use std::{path::PathBuf, sync::Arc};
use tauri::{AppHandle, Manager, State, ipc::Channel};

pub(crate) fn models(app: &AppHandle) -> Result<PathBuf, String> {
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../models");
    if dev.is_dir() {
        Ok(dev)
    } else {
        Ok(app
            .path()
            .resource_dir()
            .map_err(|e| e.to_string())?
            .join("models"))
    }
}
pub(crate) fn database(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(crate::storage_paths::data(&app)
        .map_err(|e| e.to_string())?
        .join("embeddings.db"))
}
pub(crate) fn artifacts(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(crate::storage_paths::local(&app)
        .map_err(|e| e.to_string())?
        .join("faces/cache-v1"))
}
pub(crate) fn store(app: &AppHandle) -> Result<LibraryStore, String> {
    LibraryStore::open(&database(app)?).map_err(|e| e.to_string())
}

#[derive(serde::Serialize)]
pub struct CurrentLibrary {
    library: Option<Library>,
    collection: Option<CollectionInfo>,
    warnings: Vec<String>,
}
fn restore(app: &AppHandle, state: &ScanState) -> Result<CurrentLibrary, String> {
    let store = store(app)?;
    let library = store.active().map_err(|e| e.to_string())?;
    let mut warnings = Vec::new();
    let snapshot =
        match store.visual_snapshot(&database(app)?, &models(app)?.join("dinov2-small.onnx")) {
            Ok(snapshot) => snapshot,
            Err(e) => {
                warnings.push(e.to_string());
                None
            }
        };
    if let Some(snapshot) = &snapshot {
        for path in snapshot.image_paths() {
            app.asset_protocol_scope()
                .allow_file(path)
                .map_err(|e| e.to_string())?;
        }
    }
    let collection = snapshot.as_ref().map(|s| s.collection_info());
    *state.0.lock().map_err(|e| e.to_string())? = snapshot.map(Arc::new);
    Ok(CurrentLibrary {
        library,
        collection,
        warnings,
    })
}
#[tauri::command]
pub async fn library_current(
    app: AppHandle,
    state: State<'_, ScanState>,
    operations: State<'_, OperationState>,
) -> Result<CurrentLibrary, String> {
    let operation = operations.begin()?;
    let state = ScanState(Arc::clone(&state.0));
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = operation;
        restore(&app, &state)
    })
    .await
    .map_err(|e| e.to_string())?
}
#[derive(serde::Serialize)]
pub struct IndexResult {
    job: Job,
    current: CurrentLibrary,
    visual_inferences: u64,
    visual_hits: u64,
    face_counters: dinov2_engine::face_engine::cache::CacheCounters,
}
#[tauri::command]
pub async fn library_index(
    app: AppHandle,
    state: State<'_, ScanState>,
    faces: State<'_, FaceState>,
    duplicates: State<'_, crate::duplicate_commands::DuplicateState>,
    operations: State<'_, OperationState>,
    directory: Option<String>,
    config: Option<IndexConfig>,
    job_id: Option<i64>,
    action: String,
    on_progress: Channel<Job>,
) -> Result<IndexResult, String> {
    let operation = operations.begin()?;
    let state = ScanState(Arc::clone(&state.0));
    let faces = Arc::clone(&faces.0);
    duplicates.invalidate()?;
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = operation;
        let store = store(&app)?;
        let id = match action.as_str() {
            "start" => store
                .start(
                    &PathBuf::from(directory.ok_or("Thiếu thư mục")?),
                    &config.ok_or("Thiếu cấu hình")?,
                )
                .map_err(|e| e.to_string())?,
            "resume" => {
                let id = job_id.ok_or("Thiếu lượt quét")?;
                store.resume(id).map_err(|e| e.to_string())?;
                id
            }
            "retry" => store
                .retry(job_id.ok_or("Thiếu lượt quét")?)
                .map_err(|e| e.to_string())?,
            _ => return Err("Thao tác không hợp lệ".into()),
        };
        let _ = on_progress.send(store.job(id).map_err(|e| e.to_string())?);
        let data = database(&app)?;
        let artifact_root = artifacts(&app)?;
        let session_root = crate::storage_paths::local(&app)
            .map_err(|e| e.to_string())?
            .join("faces/sessions");
        std::fs::create_dir_all(&artifact_root).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&session_root).map_err(|e| e.to_string())?;
        let excluded = vec![
            artifact_root.canonicalize().map_err(|e| e.to_string())?,
            session_root.canonicalize().map_err(|e| e.to_string())?,
        ];
        let mut engine = IndexEngine::new(
            &data,
            &models(&app)?,
            &artifact_root,
            &session_root.join(format!("index-{id}")),
        )
        .map_err(|e| e.to_string())?;
        let job = store
            .run(
                id,
                &excluded,
                |p, c| engine.process(p, c),
                |j| {
                    let _ = on_progress.send(j);
                },
            )
            .map_err(|e| e.to_string())?;
        if job.state == "completed" {
            *faces.lock().map_err(|e| e.to_string())? = None;
        }
        Ok(IndexResult {
            job,
            current: restore(&app, &state)?,
            visual_inferences: engine.visual_inferences,
            visual_hits: engine.visual_hits,
            face_counters: engine.face_counters().map_err(|e| e.to_string())?,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn library_history(app: AppHandle, before: Option<i64>) -> Result<Vec<Job>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        store(&app)?.history(before, 20).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn library_files(
    app: AppHandle,
    scan_id: i64,
    after: String,
    failures_only: bool,
) -> Result<Vec<Item>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        store(&app)?
            .page(scan_id, &after, 100, failures_only)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn library_control(app: AppHandle, job_id: i64, action: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        store(&app)?
            .request(job_id, &action)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn library_storage(app: AppHandle) -> Result<StorageStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        store(&app)?
            .storage_status(&database(&app)?, &artifacts(&app)?, &models(&app)?)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn library_maintain(
    app: AppHandle,
    operations: State<'_, OperationState>,
    state: State<'_, ScanState>,
    faces: State<'_, FaceState>,
    memory: State<'_, crate::retrieval_commands::MultiScaleState>,
    action: String,
    confirmed: bool,
) -> Result<u64, String> {
    let operation = operations.begin()?;
    let state = Arc::clone(&state.0);
    let faces = Arc::clone(&faces.0);
    let memory = Arc::clone(&memory.0);
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = operation;
        let store = store(&app)?;
        let removed = if action == "orphans" {
            store
                .cleanup_orphans(&artifacts(&app)?, confirmed)
                .map_err(|e| e.to_string())?
        } else {
            store
                .clear_model(&action, confirmed)
                .map_err(|e| e.to_string())?;
            0
        };
        *state.lock().map_err(|e| e.to_string())? = None;
        *faces.lock().map_err(|e| e.to_string())? = None;
        *memory.lock().map_err(|e| e.to_string())? = Default::default();
        Ok(removed)
    })
    .await
    .map_err(|e| e.to_string())?
}
