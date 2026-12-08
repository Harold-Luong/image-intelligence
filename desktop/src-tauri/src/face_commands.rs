use crate::operation_state::{OperationState, SearchState};
use dinov2_engine::face_engine::folder::{FaceFolderResult, FolderProgress};
use dinov2_engine::face_engine::processing::{
    Comparison, FaceConfig, FaceResult, FaceSelection, FaceSession,
};
use dinov2_engine::face_engine::search::FaceSearchResult;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager, State, ipc::Channel};

#[derive(Default)]
pub struct FaceState(pub(crate) Arc<Mutex<Option<FaceSession>>>);

#[tauri::command]
pub async fn scan_face_library(
    app: AppHandle,
    state: State<'_, FaceState>,
    operations: State<'_, OperationState>,
    searches: State<'_, SearchState>,
    request_id: String,
    directory: String,
    config: FaceConfig,
    on_progress: Channel<FolderProgress>,
) -> Result<FaceFolderResult, String> {
    let operation = operations.begin()?;
    let request = searches.begin(request_id)?;
    let state = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = operation;
        let mut slot = state.lock().map_err(|e| e.to_string())?;
        let directory = PathBuf::from(directory);
        let paths = crate::library_commands::store(&app)?
            .paths_for(&directory)
            .map_err(|e| e.to_string())?;
        let session = session(&mut slot, &app)?;
        let progress = |p| {
            let _ = on_progress.send(p);
        };
        let result = match paths {
            Some(paths) => session.scan_indexed_paths(
                &directory,
                paths,
                config,
                None,
                false,
                &request.token,
                progress,
            ),
            None => session.scan_face_library(&directory, config, &request.token, progress),
        }
        .map_err(|e| format!("{e:#}"))?;
        authorize_folder_previews(&app, &result)?;
        Ok(result)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn face_library_snapshot(
    app: AppHandle,
    state: State<'_, FaceState>,
    operations: State<'_, OperationState>,
) -> Result<Option<FaceFolderResult>, String> {
    let operation = operations.begin()?;
    let state = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = operation;
        let mut slot = state.lock().map_err(|e| e.to_string())?;
        let mut result = slot.as_ref().and_then(FaceSession::face_library_snapshot);
        if result.is_none() {
            let store = crate::library_commands::store(&app)?;
            if let Some(active) = store.active().map_err(|e| e.to_string())? {
                if active.total <= 500 && active.config.mode != "visual" {
                    let paths = store
                        .paths_for(&active.directory)
                        .map_err(|e| e.to_string())?
                        .unwrap_or_default();
                    result = Some(
                        session(&mut slot, &app)?
                            .scan_indexed_paths(
                                &active.directory,
                                paths,
                                active.config.face,
                                None,
                                true,
                                &Default::default(),
                                |_| {},
                            )
                            .map_err(|e| e.to_string())?,
                    );
                }
            }
        }
        if let Some(ref result) = result {
            authorize_folder_previews(&app, result)?;
        }
        Ok(result)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn search_face_library(
    state: State<'_, FaceState>,
    operations: State<'_, OperationState>,
    searches: State<'_, SearchState>,
    request_id: String,
    scan_id: String,
    query: FaceSelection,
    threshold: f32,
    exclude_query_image: bool,
) -> Result<FaceSearchResult, String> {
    let operation = operations.begin()?;
    let request = searches.begin(request_id)?;
    let state = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = operation;
        state
            .lock()
            .map_err(|e| e.to_string())?
            .as_mut()
            .ok_or("Chưa quét thư viện khuôn mặt")?
            .search_face_library(
                &scan_id,
                query,
                threshold,
                exclude_query_image,
                &request.token,
            )
            .map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

fn authorize_folder_previews(app: &AppHandle, result: &FaceFolderResult) -> Result<(), String> {
    let mut paths = std::collections::HashSet::new();
    for face in &result.faces {
        for path in [&face.source_path, &face.thumbnail_path, &face.aligned_path] {
            if paths.insert(path) {
                app.asset_protocol_scope()
                    .allow_file(path)
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn scan_face_folder(
    app: AppHandle,
    state: State<'_, FaceState>,
    operations: State<'_, OperationState>,
    searches: State<'_, SearchState>,
    request_id: String,
    directory: String,
    config: FaceConfig,
    threshold: f32,
    on_progress: Channel<FolderProgress>,
) -> Result<FaceFolderResult, String> {
    let operation = operations.begin()?;
    let request = searches.begin(request_id)?;
    let state = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = operation;
        let mut slot = state.lock().map_err(|e| e.to_string())?;
        let directory = PathBuf::from(directory);
        let paths = crate::library_commands::store(&app)?
            .paths_for(&directory)
            .map_err(|e| e.to_string())?;
        let session = session(&mut slot, &app)?;
        let progress = |p| {
            let _ = on_progress.send(p);
        };
        let result = match paths {
            Some(paths) => session.scan_indexed_paths(
                &directory,
                paths,
                config,
                Some(threshold),
                false,
                &request.token,
                progress,
            ),
            None => {
                session.scan_face_folder(&directory, config, threshold, &request.token, progress)
            }
        }
        .map_err(|e| format!("{e:#}"))?;
        authorize_folder_previews(&app, &result)?;
        Ok(result)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn regroup_face_folder(
    state: State<'_, FaceState>,
    operations: State<'_, OperationState>,
    searches: State<'_, SearchState>,
    request_id: String,
    scan_id: String,
    threshold: f32,
    excluded_ids: Vec<String>,
) -> Result<FaceFolderResult, String> {
    let operation = operations.begin()?;
    let request = searches.begin(request_id)?;
    let state = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = operation;
        let mut slot = state.lock().map_err(|e| e.to_string())?;
        slot.as_mut()
            .ok_or("Chưa quét thư mục khuôn mặt")?
            .regroup_face_folder(&scan_id, threshold, excluded_ids, &request.token)
            .map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn face_folder_snapshot(
    app: AppHandle,
    state: State<'_, FaceState>,
) -> Result<Option<FaceFolderResult>, String> {
    let state = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let result = state
            .lock()
            .map_err(|e| e.to_string())?
            .as_ref()
            .and_then(FaceSession::face_folder_snapshot);
        if let Some(ref result) = result {
            authorize_folder_previews(&app, result)?;
        }
        Ok(result)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn session<'a>(
    slot: &'a mut Option<FaceSession>,
    app: &AppHandle,
) -> Result<&'a mut FaceSession, String> {
    if slot.is_none() {
        let dev_models = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../models");
        let models = if dev_models.is_dir() {
            dev_models
        } else {
            app.path()
                .resource_dir()
                .map_err(|e| e.to_string())?
                .join("models")
        };
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        let root = crate::storage_paths::local(&app)
            .map_err(|e| e.to_string())?
            .join("faces/sessions")
            .join(format!("{}-{nonce}", std::process::id()));
        let data = crate::storage_paths::data(&app).map_err(|e| e.to_string())?;
        let artifacts = crate::storage_paths::local(&app)
            .map_err(|e| e.to_string())?
            .join("faces/cache-v1");
        *slot = Some(
            FaceSession::persistent(models, root, &data.join("embeddings.db"), &artifacts)
                .map_err(|e| e.to_string())?,
        );
    }
    Ok(slot.as_mut().unwrap())
}

#[tauri::command]
pub async fn authorize_face_image(app: AppHandle, path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let path = PathBuf::from(path)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        let extension = path
            .extension()
            .and_then(|v| v.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !["jpg", "jpeg", "png", "webp", "bmp", "tif", "tiff"].contains(&extension.as_str()) {
            return Err("Chỉ hỗ trợ JPG, PNG, WebP, BMP và TIFF".into());
        }
        let meta = path.metadata().map_err(|e| e.to_string())?;
        if !meta.is_file() || meta.len() > 128 * 1024 * 1024 {
            return Err("Ảnh không hợp lệ hoặc vượt 128 MB".into());
        }
        app.asset_protocol_scope()
            .allow_file(&path)
            .map_err(|e| e.to_string())?;
        Ok(path.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn process_face_image(
    app: AppHandle,
    state: State<'_, FaceState>,
    operations: State<'_, OperationState>,
    searches: State<'_, SearchState>,
    request_id: String,
    path: String,
    config: FaceConfig,
    on_progress: Channel<String>,
) -> Result<FaceResult, String> {
    let operation = operations.begin()?;
    let request = searches.begin(request_id)?;
    let state = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = operation;
        let request = request;
        let mut slot = state.lock().map_err(|e| e.to_string())?;
        let service = session(&mut slot, &app)?;
        let result = service
            .process(&PathBuf::from(path), config, &request.token, |message| {
                let _ = on_progress.send(message.to_owned());
            })
            .map_err(|e| format!("{e:#}"))?;
        let authorized = (|| -> Result<(), String> {
            app.asset_protocol_scope()
                .allow_file(&result.source_path)
                .map_err(|e| e.to_string())?;
            for face in &result.faces {
                for path in [face.aligned_path.as_ref(), face.thumbnail_path.as_ref()]
                    .into_iter()
                    .flatten()
                {
                    app.asset_protocol_scope()
                        .allow_file(path)
                        .map_err(|e| e.to_string())?;
                }
            }
            request.token.check().map_err(|e| e.to_string())
        })();
        if let Err(error) = authorized {
            let _ = service.release(&result.id);
            return Err(error);
        }
        Ok(result)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn compare_face_sets(
    app: AppHandle,
    state: State<'_, FaceState>,
    operations: State<'_, OperationState>,
    searches: State<'_, SearchState>,
    request_id: String,
    a: FaceSelection,
    b: FaceSelection,
    on_progress: Channel<String>,
) -> Result<Comparison, String> {
    let operation = operations.begin()?;
    let request = searches.begin(request_id)?;
    let state = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = operation;
        let mut slot = state.lock().map_err(|e| e.to_string())?;
        session(&mut slot, &app)?
            .compare(a, b, &request.token, |message| {
                let _ = on_progress.send(message.to_owned());
            })
            .map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn cancel_face_operation(
    searches: State<'_, SearchState>,
    request_id: String,
) -> Result<bool, String> {
    searches.cancel(&request_id)
}

#[tauri::command]
pub async fn set_face_excluded(
    state: State<'_, FaceState>,
    operations: State<'_, OperationState>,
    processing_id: String,
    face_id: String,
    excluded: bool,
) -> Result<(), String> {
    let operation = operations.begin()?;
    let state = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = operation;
        state
            .lock()
            .map_err(|e| e.to_string())?
            .as_mut()
            .ok_or("Chưa có phiên khuôn mặt")?
            .exclude(&processing_id, &face_id, excluded)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn release_face_processing(
    state: State<'_, FaceState>,
    operations: State<'_, OperationState>,
    processing_id: String,
) -> Result<(), String> {
    let operation = operations.begin()?;
    let state = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = operation;
        if let Some(service) = state.lock().map_err(|e| e.to_string())?.as_mut() {
            service.release(&processing_id).map_err(|e| e.to_string())?;
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn face_cache_status(
    app: AppHandle,
    state: State<'_, FaceState>,
) -> Result<Option<dinov2_engine::face_engine::cache::CacheStatus>, String> {
    let state = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let mut slot = state.lock().map_err(|e| e.to_string())?;
        session(&mut slot, &app)?
            .cache_status()
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn set_face_cache_verification(
    app: AppHandle,
    state: State<'_, FaceState>,
    strict: bool,
) -> Result<(), String> {
    let state = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let mut slot = state.lock().map_err(|e| e.to_string())?;
        session(&mut slot, &app)?
            .set_strict_verification(strict)
            .map_err(|e| e.to_string())?;
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}
