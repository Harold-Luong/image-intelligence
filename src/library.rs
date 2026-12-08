//! Durable library membership and resumable, bounded indexing. No pairwise grouping here.
use crate::face_engine::{
    cache::{digest, file_stamp},
    processing::FaceConfig,
};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub mod engine;
pub mod maintenance;
#[cfg(test)]
mod tests;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndexConfig {
    pub mode: String,
    pub recursive: bool,
    pub strict: bool,
    pub face: FaceConfig,
}
impl Default for IndexConfig {
    fn default() -> Self {
        Self {
            mode: "all".into(),
            recursive: true,
            strict: false,
            face: FaceConfig {
                threshold: 0.6,
                multiscale: true,
                max_side: 1280,
                local_nms: 0.3,
                global_nms: 0.3,
            },
        }
    }
}
impl IndexConfig {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            ["all", "visual", "faces"].contains(&self.mode.as_str()),
            "Invalid indexing mode"
        );
        self.face.validate()
    }
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Item {
    pub path: PathBuf,
    pub stamp: String,
    pub hash: String,
    pub visual: String,
    pub detection: String,
    pub embedding: String,
    pub error: String,
}
impl Item {
    pub fn pending(path: PathBuf) -> Self {
        Self {
            path,
            stamp: String::new(),
            hash: String::new(),
            visual: "pending".into(),
            detection: "pending".into(),
            embedding: "pending".into(),
            error: String::new(),
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Job {
    pub id: i64,
    pub library_id: String,
    pub directory: PathBuf,
    pub state: String,
    pub config: IndexConfig,
    pub total: usize,
    pub processed: usize,
    pub failed: usize,
    pub created_ms: u64,
    pub updated_ms: u64,
    pub error: String,
}
#[derive(Serialize)]
pub struct Library {
    pub id: String,
    pub directory: PathBuf,
    pub scan_id: i64,
    pub total: usize,
    pub config: IndexConfig,
}
pub struct LibraryStore {
    pub(super) db: Connection,
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

impl LibraryStore {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut db = Connection::open(path)?;
        db.busy_timeout(Duration::from_secs(5))?;
        db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;
        let has_migrations: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='ai_cache_migrations')",
            [],
            |r| r.get(0),
        )?;
        if has_migrations {
            let version: Option<i64> = db
                .query_row(
                    "SELECT version FROM ai_cache_migrations WHERE component='library'",
                    [],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(version) = version {
                ensure!((1..=2).contains(&version), "Unsupported library schema");
                if version == 2 {
                    return Ok(Self { db });
                }
            }
        }
        let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        tx.execute_batch("
            CREATE TABLE IF NOT EXISTS ai_cache_migrations(component TEXT PRIMARY KEY, version INTEGER NOT NULL);
            CREATE TABLE IF NOT EXISTS libraries(id TEXT PRIMARY KEY, directory TEXT NOT NULL, current_scan INTEGER);
            CREATE TABLE IF NOT EXISTS library_settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS library_scans(
                id INTEGER PRIMARY KEY AUTOINCREMENT, library_id TEXT NOT NULL REFERENCES libraries(id),
                config TEXT NOT NULL, state TEXT NOT NULL, request TEXT NOT NULL DEFAULT '',
                discovered INTEGER NOT NULL DEFAULT 0, error TEXT NOT NULL DEFAULT '',
                created_ms INTEGER NOT NULL, updated_ms INTEGER NOT NULL,
                total INTEGER NOT NULL DEFAULT 0, processed INTEGER NOT NULL DEFAULT 0, failed INTEGER NOT NULL DEFAULT 0);
            CREATE TABLE IF NOT EXISTS library_items(
                scan_id INTEGER NOT NULL REFERENCES library_scans(id), path TEXT NOT NULL,
                stamp TEXT NOT NULL DEFAULT '', hash TEXT NOT NULL DEFAULT '',
                visual TEXT NOT NULL DEFAULT 'pending', detection TEXT NOT NULL DEFAULT 'pending',
                embedding TEXT NOT NULL DEFAULT 'pending', error TEXT NOT NULL DEFAULT '',
                done INTEGER NOT NULL DEFAULT 0, PRIMARY KEY(scan_id,path));
            CREATE INDEX IF NOT EXISTS library_items_pending ON library_items(scan_id,done,path);
            CREATE INDEX IF NOT EXISTS library_items_hash ON library_items(hash);
            CREATE INDEX IF NOT EXISTS library_items_location ON library_items(path,stamp,scan_id);
        ")?;
        let version: Option<i64> = tx
            .query_row(
                "SELECT version FROM ai_cache_migrations WHERE component='library'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        ensure!(
            (1..=2).contains(&version.unwrap_or(2)),
            "Unsupported library schema"
        );
        if version == Some(1) {
            tx.execute_batch("ALTER TABLE library_scans ADD COLUMN total INTEGER NOT NULL DEFAULT 0;
                ALTER TABLE library_scans ADD COLUMN processed INTEGER NOT NULL DEFAULT 0;
                ALTER TABLE library_scans ADD COLUMN failed INTEGER NOT NULL DEFAULT 0;
                UPDATE library_scans SET
                    total=(SELECT COUNT(*) FROM library_items WHERE scan_id=library_scans.id),
                    processed=(SELECT COALESCE(SUM(done),0) FROM library_items WHERE scan_id=library_scans.id),
                    failed=(SELECT COUNT(*) FROM library_items WHERE scan_id=library_scans.id AND error<>'');")?;
        }
        // Keep progress reads O(1), including during a 100k-file scan. Counters commit atomically with items.
        tx.execute_batch("CREATE TRIGGER IF NOT EXISTS library_item_insert AFTER INSERT ON library_items BEGIN
            UPDATE library_scans SET total=total+1,processed=processed+NEW.done,failed=failed+(NEW.error<>'') WHERE id=NEW.scan_id; END;
            CREATE TRIGGER IF NOT EXISTS library_item_update AFTER UPDATE ON library_items BEGIN
            UPDATE library_scans SET processed=processed+NEW.done-OLD.done,failed=failed+(NEW.error<>'')-(OLD.error<>'') WHERE id=NEW.scan_id; END;
            CREATE TRIGGER IF NOT EXISTS library_item_delete AFTER DELETE ON library_items BEGIN
            UPDATE library_scans SET total=total-1,processed=processed-OLD.done,failed=failed-(OLD.error<>'') WHERE id=OLD.scan_id; END;")?;
        tx.execute(
            "INSERT INTO ai_cache_migrations VALUES('library',2) ON CONFLICT(component) DO UPDATE SET version=2",
            [],
        )?;
        tx.commit()?;
        Ok(Self { db })
    }

    /// Call once on application startup, never from a concurrent status request.
    pub fn recover_interrupted(&self) -> Result<()> {
        self.db.execute("UPDATE library_scans SET state='interrupted',request='',updated_ms=?1 WHERE state IN ('pending','running','discovering')", [now()])?;
        Ok(())
    }
    pub fn start(&self, directory: &Path, config: &IndexConfig) -> Result<i64> {
        config.validate()?;
        ensure!(directory.is_dir(), "Không truy cập được thư mục");
        let directory = directory.canonicalize()?;
        let path = directory.to_str().context("Đường dẫn không phải Unicode")?;
        let id = digest(path);
        self.db.execute(
            "INSERT OR IGNORE INTO libraries(id,directory) VALUES(?1,?2)",
            params![id, path],
        )?;
        self.db.execute("INSERT INTO library_scans(library_id,config,state,created_ms,updated_ms) VALUES(?1,?2,'pending',?3,?3)", params![id,serde_json::to_string(config)?,now()])?;
        Ok(self.db.last_insert_rowid())
    }
    pub fn job(&self, id: i64) -> Result<Job> {
        let mut job = self.db.query_row("SELECT s.library_id,l.directory,s.state,s.config,s.created_ms,s.updated_ms,s.error FROM library_scans s JOIN libraries l ON l.id=s.library_id WHERE s.id=?1", [id], |r| {
            Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?,r.get::<_,u64>(4)?,r.get::<_,u64>(5)?,r.get::<_,String>(6)?))
        }).map(|(library_id,directory,state,config,created_ms,updated_ms,error)| -> Result<Job> {
            Ok(Job { id,library_id,directory: directory.into(),state,config: serde_json::from_str(&config)?,total:0,processed:0,failed:0,created_ms,updated_ms,error })
        })??;
        (job.total, job.processed, job.failed) = self.db.query_row(
            "SELECT total,processed,failed FROM library_scans WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        Ok(job)
    }
    pub fn history(&self, before: Option<i64>, limit: usize) -> Result<Vec<Job>> {
        ensure!((1..=100).contains(&limit), "Invalid page size");
        let mut q = self
            .db
            .prepare("SELECT id FROM library_scans WHERE id<?1 ORDER BY id DESC LIMIT ?2")?;
        let ids = q
            .query_map(params![before.unwrap_or(i64::MAX), limit], |r| {
                r.get::<_, i64>(0)
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        ids.into_iter().map(|id| self.job(id)).collect()
    }
    pub fn active(&self) -> Result<Option<Library>> {
        let row: Option<(String,String,i64)> = self.db.query_row("SELECT l.id,l.directory,l.current_scan FROM libraries l JOIN library_settings s ON s.key='active' AND s.value=l.id WHERE l.current_scan IS NOT NULL", [], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?;
        row.map(|(id, directory, scan_id)| {
            let job = self.job(scan_id)?;
            Ok(Library {
                id,
                directory: directory.into(),
                scan_id,
                total: job.total,
                config: job.config,
            })
        })
        .transpose()
    }
    pub fn page(
        &self,
        scan: i64,
        after: &str,
        limit: usize,
        failures_only: bool,
    ) -> Result<Vec<Item>> {
        ensure!((1..=500).contains(&limit), "Page size must be 1–500");
        let mut q = self.db.prepare("SELECT path,stamp,hash,visual,detection,embedding,error FROM library_items WHERE scan_id=?1 AND path>?2 AND (?4=0 OR error<>'') ORDER BY path LIMIT ?3")?;
        Ok(
            q.query_map(params![scan, after, limit, failures_only], |r| {
                Ok(Item {
                    path: PathBuf::from(r.get::<_, String>(0)?),
                    stamp: r.get(1)?,
                    hash: r.get(2)?,
                    visual: r.get(3)?,
                    detection: r.get(4)?,
                    embedding: r.get(5)?,
                    error: r.get(6)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?,
        )
    }
    pub fn paths_for(&self, directory: &Path) -> Result<Option<Vec<PathBuf>>> {
        let Some(active) = self.active()? else {
            return Ok(None);
        };
        if directory.canonicalize()? != active.directory {
            return Ok(None);
        }
        ensure!(
            active.total <= 500,
            "Thư viện đã được lưu, nhưng tính năng này chỉ hỗ trợ 500 ảnh. Chọn thư viện nhỏ hơn."
        );
        Ok(Some(
            self.page(active.scan_id, "", 500, false)?
                .into_iter()
                .map(|i| i.path)
                .collect(),
        ))
    }
    pub fn request(&self, id: i64, action: &str) -> Result<()> {
        ensure!(
            ["pause", "cancel"].contains(&action),
            "Invalid control action"
        );
        let changed = self.db.execute("UPDATE library_scans SET request=?2 WHERE id=?1 AND state IN ('pending','running','discovering')", params![id,action])?;
        ensure!(changed == 1, "Lượt quét không đang chạy");
        Ok(())
    }
    pub fn resume(&self, id: i64) -> Result<()> {
        let job = self.job(id)?;
        ensure!(
            ["paused", "cancelled", "interrupted", "failed"].contains(&job.state.as_str()),
            "Lượt quét không thể tiếp tục"
        );
        let tx = self.db.unchecked_transaction()?;
        // Revalidate every location/model on resume; durable inference caches avoid repeated AI.
        tx.execute("UPDATE library_items SET done=0 WHERE scan_id=?1", [id])?;
        tx.execute("UPDATE library_scans SET state='pending',request='',error='',updated_ms=?2 WHERE id=?1", params![id,now()])?;
        tx.commit()?;
        Ok(())
    }
    pub fn retry(&self, id: i64) -> Result<i64> {
        let job = self.job(id)?;
        ensure!(
            job.state == "completed" && job.failed > 0,
            "Không có mục lỗi để thử lại"
        );
        // A new generation keeps the published snapshot intact until retry finishes.
        let next = self.start(&job.directory, &job.config)?;
        self.db.execute("INSERT INTO library_items SELECT ?1,path,stamp,hash,visual,detection,embedding,error,0 FROM library_items WHERE scan_id=?2", params![next,id])?;
        self.db
            .execute("UPDATE library_scans SET discovered=1 WHERE id=?1", [next])?;
        Ok(next)
    }
    fn boundary(&self, id: i64) -> Result<bool> {
        let request: String =
            self.db
                .query_row("SELECT request FROM library_scans WHERE id=?1", [id], |r| {
                    r.get(0)
                })?;
        let state = match request.as_str() {
            "pause" => "paused",
            "cancel" => "cancelled",
            _ => return Ok(false),
        };
        self.state(id, state, "")?;
        Ok(true)
    }
    fn state(&self, id: i64, state: &str, error: &str) -> Result<()> {
        self.db.execute(
            "UPDATE library_scans SET state=?2,error=?3,updated_ms=?4 WHERE id=?1",
            params![id, state, error, now()],
        )?;
        Ok(())
    }
    fn save_item(&self, scan: i64, item: &Item) -> Result<()> {
        self.db.execute("UPDATE library_items SET stamp=?3,hash=?4,visual=?5,detection=?6,embedding=?7,error=?8,done=1 WHERE scan_id=?1 AND path=?2",
            params![scan,item.path.to_string_lossy(),item.stamp,item.hash,item.visual,item.detection,item.embedding,item.error])?;
        Ok(())
    }
    /// One item at a time; short DB writes never span inference. Callback enables model-free tests.
    pub fn run(
        &self,
        id: i64,
        excluded: &[PathBuf],
        mut process: impl FnMut(&Path, &IndexConfig) -> Result<Item>,
        mut progress: impl FnMut(Job),
    ) -> Result<Job> {
        let job = self.job(id)?;
        ensure!(job.state == "pending", "Lượt quét đã chạy hoặc đã kết thúc");
        let outcome = (|| -> Result<()> {
            if self.boundary(id)? {
                return Ok(());
            }
            let discovered: bool = self.db.query_row(
                "SELECT discovered FROM library_scans WHERE id=?1",
                [id],
                |r| r.get(0),
            )?;
            if !discovered {
                self.state(id, "discovering", "")?;
                // Restart discovery from the root after interruption. Never reconcile a partial walk.
                self.db
                    .execute("DELETE FROM library_items WHERE scan_id=?1", [id])?;
                ensure!(job.directory.is_dir(), "Thư mục không truy cập được");
                let depth = if job.config.recursive { usize::MAX } else { 1 };
                let walk = walkdir::WalkDir::new(&job.directory)
                    .follow_links(false)
                    .max_depth(depth)
                    .into_iter()
                    .filter_entry(|e| !excluded.iter().any(|p| e.path().starts_with(p)));
                let mut count = 0;
                for entry in walk {
                    if self.boundary(id)? {
                        return Ok(());
                    }
                    let entry =
                        entry.context("Không thể duyệt toàn bộ thư mục; giữ thư viện trước đó")?;
                    if !entry.file_type().is_file() {
                        continue;
                    }
                    let ext = entry
                        .path()
                        .extension()
                        .and_then(|v| v.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if !["jpg", "jpeg", "png", "webp", "bmp", "tif", "tiff"].contains(&ext.as_str())
                    {
                        continue;
                    }
                    let path = entry
                        .path()
                        .to_str()
                        .context("Đường dẫn không phải Unicode")?;
                    self.db.execute(
                        "INSERT OR IGNORE INTO library_items(scan_id,path) VALUES(?1,?2)",
                        params![id, path],
                    )?;
                    count += 1;
                    if count % 100 == 0 {
                        progress(self.job(id)?);
                    }
                }
                self.db
                    .execute("UPDATE library_scans SET discovered=1 WHERE id=?1", [id])?;
            }
            ensure!(job.directory.is_dir(), "Thư mục không truy cập được");
            self.state(id, "running", "")?;
            progress(self.job(id)?);
            let mut last_progress = std::time::Instant::now();
            loop {
                if self.boundary(id)? {
                    return Ok(());
                }
                let path: Option<String> = self.db.query_row("SELECT path FROM library_items WHERE scan_id=?1 AND done=0 ORDER BY path LIMIT 1",[id],|r|r.get(0)).optional()?;
                let Some(path) = path else { break };
                let path = PathBuf::from(path);
                let item = match process(&path, &job.config) {
                    Ok(item) => {
                        ensure!(item.path == path, "Processor changed location");
                        item
                    }
                    Err(e) => {
                        let mut item = Item::pending(path);
                        item.error = format!("{e:#}");
                        item.visual = if job.config.mode == "faces" {
                            "skipped"
                        } else {
                            "failed"
                        }
                        .into();
                        item.detection = if job.config.mode == "visual" {
                            "skipped"
                        } else {
                            "failed"
                        }
                        .into();
                        item.embedding = item.detection.clone();
                        item
                    }
                };
                self.save_item(id, &item)?;
                if last_progress.elapsed() >= Duration::from_millis(150) {
                    progress(self.job(id)?);
                    last_progress = std::time::Instant::now();
                }
            }
            if self.boundary(id)? {
                return Ok(());
            }
            // Losing access after discovery must not publish a deletion reconciliation.
            std::fs::read_dir(&job.directory).context("Thư mục không còn truy cập được")?;
            let tx = self.db.unchecked_transaction()?;
            tx.execute(
                "UPDATE libraries SET current_scan=?1 WHERE id=?2",
                params![id, job.library_id],
            )?;
            tx.execute("INSERT INTO library_settings VALUES('active',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [&job.library_id])?;
            tx.execute(
                "UPDATE library_scans SET state='completed',updated_ms=?2 WHERE id=?1",
                params![id, now()],
            )?;
            tx.commit()?;
            Ok(())
        })();
        if let Err(e) = outcome {
            self.state(id, "failed", &format!("{e:#}"))?;
        }
        let result = self.job(id)?;
        progress(result.clone());
        Ok(result)
    }

    /// Restore only compatible vectors, never load a neural model during startup.
    pub fn visual_snapshot(
        &self,
        database: &Path,
        model: &Path,
    ) -> Result<Option<crate::folder_scan::ScanSnapshot>> {
        let Some(active) = self.active()? else {
            return Ok(None);
        };
        if active.total > 500 {
            return Ok(None);
        }
        let items = self.page(active.scan_id, "", 500, false)?;
        let paths = items.iter().map(|i| i.path.clone()).collect();
        if active.config.mode == "faces" {
            // Exact/visual duplicate checks use membership, without requiring a DINO model.
            return Ok(Some(crate::folder_scan::ScanSnapshot {
                paths,
                features: Vec::new(),
                directory: active.directory,
                model_key: String::new(),
                total: active.total,
                failed: 0,
                errors: Vec::new(),
                cache_hits: 0,
                inferred: 0,
            }));
        }
        let cache = crate::embedding_cache::EmbeddingCache::new(database, model)?;
        let mut features = Vec::new();
        let mut errors = Vec::new();
        for item in items {
            let restored = (|| -> Result<_> {
                ensure!(
                    item.visual == "complete" && file_stamp(&item.path)? == item.stamp,
                    "Ảnh cần cập nhật"
                );
                if active.config.strict {
                    ensure!(
                        crate::embedding_cache::sha256_file(&item.path)? == item.hash,
                        "Nội dung ảnh đã đổi"
                    );
                }
                let stamp = crate::image_retrieval::FileStamp::read(&item.path)?;
                let embedding = cache
                    .get(&item.hash)?
                    .context("Thiếu vector tương thích; cập nhật thư viện")?;
                Ok(crate::folder_scan::ImageFeature {
                    path: item.path.clone(),
                    hash: item.hash.clone(),
                    stamp,
                    embedding,
                })
            })();
            match restored {
                Ok(f) => features.push(f),
                Err(e) => errors.push(format!("{}: {e}", item.path.display())),
            }
        }
        let hits = features.len();
        Ok(Some(crate::folder_scan::ScanSnapshot {
            paths,
            features,
            directory: active.directory,
            model_key: cache.model_key().into(),
            total: active.total,
            failed: errors.len(),
            errors,
            cache_hits: hits,
            inferred: 0,
        }))
    }
}
