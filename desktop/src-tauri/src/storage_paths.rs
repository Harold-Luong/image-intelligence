//! Explicit portable/test data root; default desktop locations remain unchanged.
use std::path::PathBuf;
use tauri::{AppHandle, Manager};
fn override_root(kind: &str) -> Result<Option<PathBuf>, String> {
    let Some(value) = std::env::var_os("IMAGE_INTELLIGENCE_DATA_DIR") else {
        return Ok(None);
    };
    let root = PathBuf::from(value);
    if !root.is_absolute() {
        return Err("IMAGE_INTELLIGENCE_DATA_DIR must be absolute".into());
    }
    Ok(Some(root.join(kind)))
}
pub fn data(app: &AppHandle) -> Result<PathBuf, String> {
    match override_root("data")? {
        Some(root) => Ok(root),
        None => app.path().app_data_dir().map_err(|e| e.to_string()),
    }
}
pub fn local(app: &AppHandle) -> Result<PathBuf, String> {
    match override_root("local")? {
        Some(root) => Ok(root),
        None => app.path().app_local_data_dir().map_err(|e| e.to_string()),
    }
}
