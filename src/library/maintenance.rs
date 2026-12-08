use super::LibraryStore;
use anyhow::{Result, ensure};
use serde::Serialize;
use std::path::Path;

#[derive(Serialize)]
pub struct StorageStatus {
    pub database_bytes: u64,
    pub aligned_bytes: u64,
    pub thumbnail_bytes: u64,
    pub visual_vectors: u64,
    pub face_vectors: u64,
    pub candidate_sets: u64,
    pub detection_sets: u64,
    pub models: Vec<ModelStatus>,
}
#[derive(Serialize)]
pub struct ModelStatus {
    pub name: String,
    pub available: bool,
    pub bytes: u64,
}

impl LibraryStore {
    fn table_exists(&self, table: &str) -> Result<bool> {
        Ok(self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
            [table],
            |r| r.get(0),
        )?)
    }
    pub fn storage_status(
        &self,
        database: &Path,
        artifacts: &Path,
        models: &Path,
    ) -> Result<StorageStatus> {
        let count = |table: &str| -> Result<u64> {
            if !self.table_exists(table)? {
                return Ok(0);
            }
            Ok(self
                .db
                .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?)
        };
        let mut status = StorageStatus {
            database_bytes: 0,
            aligned_bytes: 0,
            thumbnail_bytes: 0,
            visual_vectors: count("embeddings")?,
            face_vectors: count("face_vectors")?,
            candidate_sets: count("face_candidates")?,
            detection_sets: count("face_processed")?,
            models: Vec::new(),
        };
        for suffix in ["", "-wal", "-shm"] {
            let path = std::path::PathBuf::from(format!("{}{suffix}", database.display()));
            status.database_bytes += path.metadata().map(|m| m.len()).unwrap_or(0);
        }
        if artifacts.exists() {
            for entry in walkdir::WalkDir::new(artifacts).follow_links(false) {
                let entry = entry?;
                if entry.file_type().is_file() {
                    let size = entry.metadata()?.len();
                    if entry.path().starts_with(artifacts.join("aligned")) {
                        status.aligned_bytes += size;
                    }
                    if entry.path().starts_with(artifacts.join("thumbnails")) {
                        status.thumbnail_bytes += size;
                    }
                }
            }
        }
        for name in [
            "dinov2-small.onnx",
            "face_detection_yunet_2026may.onnx",
            "face_recognition_sface_2021dec.onnx",
        ] {
            let metadata = models.join(name).metadata().ok();
            status.models.push(ModelStatus {
                name: name.into(),
                available: metadata.as_ref().is_some_and(|m| m.is_file()),
                bytes: metadata.map(|m| m.len()).unwrap_or(0),
            });
        }
        Ok(status)
    }
    pub fn clear_model(&self, model: &str, confirmed: bool) -> Result<()> {
        ensure!(confirmed, "Cần xác nhận xóa cache");
        ensure!(
            ["dinov2", "yunet", "sface"].contains(&model),
            "Invalid model"
        );
        let tx = self.db.unchecked_transaction()?;
        let tables: &[&str] = match model {
            "dinov2" => &["embeddings"],
            "yunet" => &["face_candidates", "face_processed"],
            _ => &["face_vectors"],
        };
        for table in tables {
            if self.table_exists(table)? {
                tx.execute(&format!("DELETE FROM {table}"), [])?;
            }
        }
        // Preserve membership, history and user exclusions; cache consumers validate every read.
        tx.commit()?;
        Ok(())
    }
    /// Only generated files without a reference in any valid processed detection can be removed.
    /// Corrupt metadata aborts cleanup instead of guessing which crops are safe to delete.
    pub fn cleanup_orphans(&self, artifacts: &Path, confirmed: bool) -> Result<u64> {
        ensure!(confirmed, "Cần xác nhận dọn cache");
        if !artifacts.exists() {
            return Ok(0);
        }
        ensure!(
            !std::fs::symlink_metadata(artifacts)?
                .file_type()
                .is_symlink(),
            "Cache root must not be a link"
        );
        let root = artifacts.canonicalize()?;
        self.db.execute_batch("CREATE TEMP TABLE IF NOT EXISTS artifact_references(path TEXT PRIMARY KEY); DELETE FROM artifact_references;")?;
        if self.table_exists("face_processed")? {
            let mut query = self
                .db
                .prepare("SELECT result,checksum FROM face_processed")?;
            let mut rows = query.query([])?;
            while let Some(row) = rows.next()? {
                let json: String = row.get(0)?;
                let checksum: String = row.get(1)?;
                ensure!(
                    crate::face_engine::cache::digest(&json) == checksum,
                    "Corrupt detection record: repair cache before cleanup"
                );
                let result: crate::face_engine::processing::FaceResult =
                    serde_json::from_str(&json)?;
                for face in result.faces {
                    for path in [face.aligned_path, face.thumbnail_path]
                        .into_iter()
                        .flatten()
                    {
                        self.db.execute(
                            "INSERT OR IGNORE INTO artifact_references VALUES(?1)",
                            [path.to_string_lossy()],
                        )?;
                    }
                }
            }
        }
        let mut removed = 0;
        for kind in ["aligned", "thumbnails"] {
            let directory = root.join(kind);
            if !directory.exists() {
                continue;
            }
            ensure!(
                !std::fs::symlink_metadata(&directory)?
                    .file_type()
                    .is_symlink(),
                "Cache subdirectory must not be a link"
            );
            for entry in walkdir::WalkDir::new(&directory).follow_links(false) {
                let entry = entry?;
                if !entry.file_type().is_file() {
                    continue;
                }
                let path = entry.path();
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                let key = name.split('.').next().unwrap_or("");
                if key.len() != 64 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
                    continue;
                }
                if path
                    .extension()
                    .and_then(|s| s.to_str())
                    .is_none_or(|s| s != "png" && s != "tmp")
                {
                    continue;
                }
                let resolved = path.canonicalize()?;
                ensure!(
                    resolved.starts_with(&root) && resolved != root,
                    "Artifact escaped cache root"
                );
                let referenced: bool = self.db.query_row(
                    "SELECT EXISTS(SELECT 1 FROM artifact_references WHERE path=?1)",
                    [resolved.to_string_lossy()],
                    |r| r.get(0),
                )?;
                if !referenced {
                    std::fs::remove_file(&resolved)?;
                    removed += 1;
                }
            }
        }
        Ok(removed)
    }
}
