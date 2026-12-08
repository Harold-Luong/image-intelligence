use crate::{operation_state::OperationState, scan_commands::ScanState};
use dinov2_engine::duplicates::{
    DuplicateProgress, DuplicateReport, DuplicateSnapshot, RecycleOutcome, scan_duplicate_paths,
};
use std::sync::{Arc, Mutex};
use tauri::{State, ipc::Channel};

#[derive(Default)]
pub struct DuplicateState(Arc<Mutex<DuplicateSession>>);

#[derive(Default)]
struct DuplicateSession {
    generation: u64,
    snapshot: Option<DuplicateSnapshot>,
}

impl DuplicateSession {
    fn invalidate(&mut self) -> Result<(), String> {
        self.snapshot = None;
        self.generation = self
            .generation
            .checked_add(1)
            .ok_or("Hãy khởi động lại ứng dụng.")?;
        Ok(())
    }

    fn current(&mut self, scan_id: u64) -> Result<&mut DuplicateSnapshot, String> {
        if self.generation != scan_id {
            return Err("Kết quả quét đã cũ. Hãy quét lại trước khi dọn ảnh.".into());
        }
        self.snapshot
            .as_mut()
            .ok_or_else(|| "Hãy quét ảnh trùng trước khi dọn.".into())
    }
}

impl DuplicateState {
    pub fn invalidate(&self) -> Result<(), String> {
        self.0.lock().map_err(|e| e.to_string())?.invalidate()
    }
}

#[tauri::command]
pub async fn scan_duplicate_images(
    state: State<'_, DuplicateState>,
    library: State<'_, ScanState>,
    operations: State<'_, OperationState>,
    on_progress: Channel<DuplicateProgress>,
) -> Result<DuplicateReport, String> {
    let operation = operations.begin()?;
    let library = library
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .clone()
        .ok_or_else(|| "Hãy quét thư mục ảnh dùng chung trước.".to_string())?;
    let state = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = operation;
        let mut session = state.lock().map_err(|e| e.to_string())?;
        session.invalidate()?;
        let snapshot = scan_duplicate_paths(
            library.directory(),
            library.image_paths(),
            session.generation,
            |progress| {
                let _ = on_progress.send(progress);
            },
        )
        .map_err(|e| e.to_string())?;
        let report = snapshot.report.clone();
        session.snapshot = Some(snapshot);
        Ok(report)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn recycle_duplicate_group(
    state: State<'_, DuplicateState>,
    similarity: State<'_, ScanState>,
    operations: State<'_, OperationState>,
    scan_id: u64,
    group_hash: String,
    keep_path: String,
) -> Result<RecycleOutcome, String> {
    let operation = operations.begin()?;
    let state = Arc::clone(&state.0);
    let similarity = Arc::clone(&similarity.0);
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = operation;
        let mut session = state.lock().map_err(|e| e.to_string())?;
        let snapshot = session.current(scan_id)?;
        // Invalidate before mutation, including partial failures or aborted IPC.
        // The content-based SQLite cache remains available for the next scan.
        *similarity.lock().map_err(|e| e.to_string())? = None;
        snapshot
            .recycle_group(&group_hash, &keep_path, |path| {
                trash::delete(path)?;
                Ok(())
            })
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    use dinov2_engine::duplicates::scan_duplicates;

    #[test]
    fn reject_stale_scan_and_absent_snapshot() {
        let mut session = DuplicateSession {
            generation: 2,
            snapshot: None,
        };
        assert!(session.current(1).unwrap_err().contains("đã cũ"));
        assert!(session.current(2).unwrap_err().contains("quét ảnh trùng"));
    }

    #[test]
    fn changing_library_invalidates_duplicate_cleanup_session() {
        let temp = tempfile::tempdir().unwrap();
        let paths = [temp.path().join("a.png"), temp.path().join("b.png")];
        for path in &paths {
            std::fs::write(path, b"same content").unwrap();
        }
        let state = DuplicateState::default();
        {
            let mut session = state.0.lock().unwrap();
            session.snapshot = Some(scan_duplicate_paths(temp.path(), &paths, 0, |_| {}).unwrap());
            assert!(session.current(0).is_ok());
        }
        state.invalidate().unwrap();
        let mut session = state.0.lock().unwrap();
        assert!(session.snapshot.is_none());
        assert!(session.current(0).unwrap_err().contains("đã cũ"));
    }

    #[test]
    #[ignore = "Explicit Windows Recycle Bin integration test; uses only generated fixture files"]
    #[cfg(windows)]
    fn recycle_generated_duplicate_and_keep_original() {
        let fixture = tempfile::tempdir().unwrap();
        let keep = fixture.path().join("keep.png");
        let duplicate = fixture.path().join("duplicate.png");
        std::fs::write(&keep, b"image-intelligence-recycle-integration-fixture").unwrap();
        std::fs::copy(&keep, &duplicate).unwrap();
        let mut snapshot = scan_duplicates(fixture.path(), 1, |_| {}).unwrap();
        let hash = snapshot.report.groups[0].hash.clone();
        let outcome = snapshot
            .recycle_group(&hash, keep.to_str().unwrap(), |path| {
                trash::delete(path)?;
                Ok(())
            })
            .unwrap();
        assert!(outcome.failures.is_empty(), "{:?}", outcome.failures);
        assert_eq!(outcome.removed.len(), 1);
        assert!(keep.is_file());
        assert!(!duplicate.exists());
        assert!(snapshot.report.groups.is_empty());
        // Verify recoverability and restore only this test's generated file.
        let items: Vec<_> = trash::os_limited::list()
            .unwrap()
            .into_iter()
            .filter(|item| item.original_path() == duplicate)
            .collect();
        assert_eq!(
            items.len(),
            1,
            "Expected the generated duplicate in the Recycle Bin"
        );
        trash::os_limited::restore_all(items).unwrap();
        assert_eq!(
            std::fs::read(&duplicate).unwrap(),
            std::fs::read(&keep).unwrap()
        );
    }
}
