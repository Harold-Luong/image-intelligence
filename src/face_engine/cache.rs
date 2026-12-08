//! Persistent, content-addressed face cache. Existing DINOv2 rows are untouched.
use super::{processing::FaceResult, yunet::FaceDetection};
use crate::embedding_cache::sha256_file;
use anyhow::{Context, Result, ensure};
use image::RgbImage;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};

pub const DETECTION_VERSION: &str = "yunet-rgb-bgr-triangle-pad32-orientation-v1";
pub const SFACE_VERSION: &str = "sface-rgb-chw-raw-l2-v1";
const MAX_CANDIDATES: usize = 400_000;

#[derive(Clone, Default, Serialize, Debug)]
pub struct CacheCounters {
    pub processed_hits: u64,
    pub candidate_hits: u64,
    pub candidate_misses: u64,
    pub yunet_inferences: u64,
    pub embedding_hits: u64,
    pub embedding_misses: u64,
    pub sface_inferences: u64,
    pub artifacts_written: u64,
}

#[derive(Serialize)]
pub struct CacheStatus {
    pub candidates: u64,
    pub detection_sets: u64,
    pub embeddings: u64,
    pub locations: u64,
    pub strict_verification: bool,
    pub counters: CacheCounters,
}

pub struct FaceCache {
    connection: Connection,
    pub root: PathBuf,
    pub counters: CacheCounters,
    fingerprints: HashMap<PathBuf, (String, String)>,
}

pub fn digest(data: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(data.as_ref()))
}

/// A stamp is a fast hint, not proof of content equality. Strict mode ignores it.
pub fn file_stamp(path: &Path) -> Result<String> {
    let metadata = path.metadata()?;
    ensure!(metadata.is_file(), "Not a regular file");
    Ok(format!(
        "{}:{}",
        metadata.len(),
        metadata.modified()?.duration_since(UNIX_EPOCH)?.as_nanos()
    ))
}

pub fn aligned_key(hash: &str, landmarks: &[[f32; 2]; 5]) -> String {
    let mut bytes = format!("{hash}:align-similarity112-template-v1:orientation-v1").into_bytes();
    for v in landmarks.iter().flatten() {
        bytes.extend(v.to_le_bytes());
    }
    digest(bytes)
}

pub fn thumbnail_key(hash: &str, bbox: &[f32; 4]) -> String {
    let mut bytes = format!("{hash}:thumb256-expand1.5-lanczos3-v1:orientation-v1").into_bytes();
    for v in bbox {
        bytes.extend(v.to_le_bytes());
    }
    digest(bytes)
}

pub fn valid_vector(vector: &[f32]) -> bool {
    vector.len() == 128
        && vector.iter().all(|v| v.is_finite())
        && (vector.iter().map(|v| v * v).sum::<f32>().sqrt() - 1.).abs() < 0.001
}

impl FaceCache {
    pub fn strict_verification(&self) -> Result<bool> {
        let value: Option<String> = self
            .connection
            .query_row(
                "SELECT value FROM ai_settings WHERE key='face_strict'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        Ok(value.as_deref() == Some("true"))
    }

    pub fn set_strict_verification(&self, strict: bool) -> Result<()> {
        self.connection.execute("INSERT INTO ai_settings VALUES ('face_strict',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [if strict { "true" } else { "false" }])?;
        Ok(())
    }

    pub fn open(database: &Path, root: &Path) -> Result<Self> {
        if let Some(parent) = database.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::create_dir_all(root)?;
        let mut connection = Connection::open(database)?;
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;
        let has_migrations: bool = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='ai_cache_migrations')",
            [],
            |r| r.get(0),
        )?;
        if has_migrations {
            let version: Option<i64> = connection
                .query_row(
                    "SELECT version FROM ai_cache_migrations WHERE component='face'",
                    [],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(version) = version {
                ensure!(version == 1, "Unsupported face cache schema version");
                return Ok(Self {
                    connection,
                    root: root.canonicalize()?,
                    counters: CacheCounters::default(),
                    fingerprints: HashMap::new(),
                });
            }
        }
        let tx = connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        tx.execute_batch("
            CREATE TABLE IF NOT EXISTS ai_cache_migrations (component TEXT PRIMARY KEY, version INTEGER NOT NULL);
            CREATE TABLE IF NOT EXISTS face_candidates (
                cache_key TEXT PRIMARY KEY, base REAL NOT NULL, count INTEGER NOT NULL,
                data BLOB NOT NULL, checksum TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS face_processed (
                cache_key TEXT PRIMARY KEY, result TEXT NOT NULL, checksum TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS face_vectors (
                alignment_key TEXT NOT NULL, model_key TEXT NOT NULL,
                vector BLOB NOT NULL, checksum TEXT NOT NULL,
                PRIMARY KEY(alignment_key,model_key));
            CREATE TABLE IF NOT EXISTS face_locations (
                path TEXT PRIMARY KEY, stamp TEXT NOT NULL, content_hash TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS face_exclusions (
                path TEXT NOT NULL, alignment_key TEXT NOT NULL,
                PRIMARY KEY(path,alignment_key));
            CREATE TABLE IF NOT EXISTS ai_settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
            CREATE INDEX IF NOT EXISTS face_locations_content ON face_locations(content_hash);
        ")?;
        let version: Option<i64> = tx
            .query_row(
                "SELECT version FROM ai_cache_migrations WHERE component='face'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        ensure!(
            version.unwrap_or(1) == 1,
            "Unsupported face cache schema version"
        );
        tx.execute(
            "INSERT OR IGNORE INTO ai_cache_migrations VALUES ('face',1)",
            [],
        )?;
        tx.commit()?;
        Ok(Self {
            connection,
            root: root.canonicalize()?,
            counters: CacheCounters::default(),
            fingerprints: HashMap::new(),
        })
    }

    pub fn fingerprint(&mut self, model: &Path) -> Result<String> {
        let stamp = file_stamp(model)
            .with_context(|| format!("Không tìm thấy mô hình {}", model.display()))?;
        if let Some((old, hash)) = self.fingerprints.get(model) {
            if old == &stamp {
                return Ok(hash.clone());
            }
        }
        let hash = sha256_file(model)?;
        ensure!(
            file_stamp(model)? == stamp,
            "Model changed during fingerprinting"
        );
        self.fingerprints
            .insert(model.to_owned(), (stamp, hash.clone()));
        Ok(hash)
    }

    pub fn known_hash(&self, path: &Path, stamp: &str) -> Result<Option<String>> {
        Ok(self
            .connection
            .query_row(
                "SELECT content_hash FROM face_locations WHERE path=?1 AND stamp=?2",
                params![path.to_string_lossy(), stamp],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn remember_location(&self, path: &Path, stamp: &str, hash: &str) -> Result<()> {
        self.connection.execute("INSERT INTO face_locations VALUES (?1,?2,?3) ON CONFLICT(path) DO UPDATE SET stamp=excluded.stamp,content_hash=excluded.content_hash WHERE face_locations.stamp<>excluded.stamp OR face_locations.content_hash<>excluded.content_hash",
            params![path.to_string_lossy(), stamp, hash])?;
        Ok(())
    }

    pub fn candidates(&mut self, key: &str, threshold: f32) -> Result<Option<Vec<FaceDetection>>> {
        let row: Option<(f32, usize, Vec<u8>, String)> = self
            .connection
            .query_row(
                "SELECT base,count,data,checksum FROM face_candidates WHERE cache_key=?1",
                [key],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        let result = row.and_then(|(base, count, bytes, checksum)| {
            if !base.is_finite()
                || base > threshold
                || count > MAX_CANDIDATES
                || bytes.len() != count * 60
                || digest(&bytes) != checksum
            {
                return None;
            }
            let mut faces = Vec::with_capacity(count);
            for record in bytes.chunks_exact(60) {
                let values: Vec<_> = record
                    .chunks_exact(4)
                    .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
                    .collect();
                if !values.iter().all(|v| v.is_finite())
                    || !(base..=1.).contains(&values[0])
                    || values[3] <= 0.
                    || values[4] <= 0.
                {
                    return None;
                }
                let mut landmarks = [[0.; 2]; 5];
                for (i, point) in landmarks.iter_mut().enumerate() {
                    *point = [values[5 + i * 2], values[6 + i * 2]];
                }
                faces.push(FaceDetection {
                    confidence: values[0],
                    bbox: values[1..5].try_into().unwrap(),
                    landmarks,
                });
            }
            Some(faces)
        });
        if result.is_some() {
            self.counters.candidate_hits += 1;
        } else {
            self.counters.candidate_misses += 1;
        }
        Ok(result)
    }

    pub fn put_candidates(&self, key: &str, base: f32, faces: &[FaceDetection]) -> Result<()> {
        // Never cache a truncated set. Direct processing can still use the entire result.
        if faces.len() > MAX_CANDIDATES {
            return Ok(());
        }
        let mut bytes = Vec::with_capacity(faces.len() * 60);
        for face in faces {
            for v in std::iter::once(&face.confidence)
                .chain(face.bbox.iter())
                .chain(face.landmarks.iter().flatten())
            {
                ensure!(v.is_finite(), "Invalid candidate");
                bytes.extend(v.to_le_bytes());
            }
        }
        self.connection.execute("INSERT INTO face_candidates VALUES (?1,?2,?3,?4,?5) ON CONFLICT(cache_key) DO UPDATE SET base=excluded.base,count=excluded.count,data=excluded.data,checksum=excluded.checksum",
            params![key, base, faces.len(), bytes, digest(&bytes)])?;
        Ok(())
    }

    pub fn processed(&self, key: &str) -> Result<Option<FaceResult>> {
        let row: Option<(String, String)> = self
            .connection
            .query_row(
                "SELECT result,checksum FROM face_processed WHERE cache_key=?1",
                [key],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        Ok(row.and_then(|(json, checksum)| {
            if digest(&json) == checksum {
                serde_json::from_str(&json).ok()
            } else {
                None
            }
        }))
    }

    pub fn put_processed(&self, key: &str, result: &FaceResult) -> Result<()> {
        // Failed artifacts are retryable; never record the image as fully processed.
        if result.faces.iter().any(|f| f.error.is_some()) {
            return Ok(());
        }
        let json = serde_json::to_string(result)?;
        self.connection.execute("INSERT INTO face_processed VALUES (?1,?2,?3) ON CONFLICT(cache_key) DO UPDATE SET result=excluded.result,checksum=excluded.checksum",
            params![key, json, digest(&json)])?;
        Ok(())
    }

    pub fn artifact_path(&self, key: &str, kind: &str) -> PathBuf {
        self.root
            .join(kind)
            .join(&key[..2])
            .join(format!("{key}.png"))
    }

    pub fn artifact_valid(path: &Path, size: u32) -> bool {
        image::open(path).is_ok_and(|image| image.width() == size && image.height() == size)
    }

    pub fn artifacts_valid(&self, result: &FaceResult) -> bool {
        result.faces.iter().all(|face| {
            let a = self.artifact_path(
                &aligned_key(&result.image_sha256, &face.landmarks),
                "aligned",
            );
            let t = self.artifact_path(
                &thumbnail_key(&result.image_sha256, &face.bbox),
                "thumbnails",
            );
            face.aligned_path.as_ref() == Some(&a)
                && face.thumbnail_path.as_ref() == Some(&t)
                && Self::artifact_valid(&a, 112)
                && Self::artifact_valid(&t, 256)
        })
    }

    pub fn write_artifact(
        &mut self,
        path: &Path,
        size: u32,
        create: impl FnOnce() -> Result<RgbImage>,
    ) -> Result<()> {
        ensure!(path.starts_with(&self.root), "Artifact outside cache root");
        if Self::artifact_valid(path, size) {
            return Ok(());
        }
        std::fs::create_dir_all(path.parent().context("Missing artifact parent")?)?;
        let image = create()?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        image.save_with_format(&tmp, image::ImageFormat::Png)?;
        // Destination is either absent or invalid. No database completion is published yet.
        if path.exists() {
            std::fs::remove_file(path)?;
        }
        std::fs::rename(&tmp, path)?;
        self.counters.artifacts_written += 1;
        Ok(())
    }

    pub fn vector(&mut self, alignment: &str, model: &str) -> Result<Option<Vec<f32>>> {
        let row: Option<(Vec<u8>, String)> = self
            .connection
            .query_row(
                "SELECT vector,checksum FROM face_vectors WHERE alignment_key=?1 AND model_key=?2",
                params![alignment, model],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let result = row.and_then(|(bytes, checksum)| {
            if bytes.len() != 512 || digest(&bytes) != checksum {
                return None;
            }
            let v: Vec<_> = bytes
                .chunks_exact(4)
                .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
                .collect();
            valid_vector(&v).then_some(v)
        });
        if result.is_some() {
            self.counters.embedding_hits += 1;
        } else {
            self.counters.embedding_misses += 1;
        }
        Ok(result)
    }

    pub fn put_vector(&self, alignment: &str, model: &str, vector: &[f32]) -> Result<()> {
        ensure!(valid_vector(vector), "Invalid SFace vector");
        let bytes: Vec<_> = vector.iter().flat_map(|v| v.to_le_bytes()).collect();
        self.connection.execute("INSERT INTO face_vectors VALUES (?1,?2,?3,?4) ON CONFLICT(alignment_key,model_key) DO UPDATE SET vector=excluded.vector,checksum=excluded.checksum",
            params![alignment,model,bytes,digest(&bytes)])?;
        Ok(())
    }

    pub fn set_excluded(&self, path: &Path, alignment: &str, excluded: bool) -> Result<()> {
        if excluded {
            self.connection.execute(
                "INSERT OR IGNORE INTO face_exclusions VALUES (?1,?2)",
                params![path.to_string_lossy(), alignment],
            )?;
        } else {
            self.connection.execute(
                "DELETE FROM face_exclusions WHERE path=?1 AND alignment_key=?2",
                params![path.to_string_lossy(), alignment],
            )?;
        }
        Ok(())
    }

    pub fn is_excluded(&self, path: &Path, alignment: &str) -> Result<bool> {
        Ok(self.connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM face_exclusions WHERE path=?1 AND alignment_key=?2)",
            params![path.to_string_lossy(), alignment],
            |r| r.get(0),
        )?)
    }

    pub fn status(&self) -> Result<CacheStatus> {
        Ok(CacheStatus {
            candidates: self.connection.query_row(
                "SELECT COALESCE(SUM(count),0) FROM face_candidates",
                [],
                |r| r.get(0),
            )?,
            detection_sets: self.connection.query_row(
                "SELECT COUNT(*) FROM face_processed",
                [],
                |r| r.get(0),
            )?,
            embeddings: self.connection.query_row(
                "SELECT COUNT(*) FROM face_vectors",
                [],
                |r| r.get(0),
            )?,
            locations: self.connection.query_row(
                "SELECT COUNT(*) FROM face_locations",
                [],
                |r| r.get(0),
            )?,
            strict_verification: self.strict_verification()?,
            counters: self.counters.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::yunet::filter_candidates;
    use super::*;
    fn cache(root: &Path) -> FaceCache {
        FaceCache::open(&root.join("cache.db"), &root.join("artifacts")).unwrap()
    }
    fn candidate(score: f32, x: f32) -> FaceDetection {
        FaceDetection {
            confidence: score,
            bbox: [x, 0., 10., 10.],
            landmarks: [[1., 2.]; 5],
        }
    }
    fn vector() -> Vec<f32> {
        let mut v = vec![0.; 128];
        v[0] = 1.;
        v
    }

    #[test]
    fn migration_preserves_existing_dino_rows_and_reopens() {
        let temp = tempfile::tempdir().unwrap();
        let db = temp.path().join("cache.db");
        let conn = Connection::open(&db).unwrap();
        conn.execute_batch("CREATE TABLE embeddings (image_hash TEXT PRIMARY KEY,vector BLOB); INSERT INTO embeddings VALUES ('existing',X'0000');").unwrap();
        drop(conn);
        drop(cache(temp.path()));
        drop(cache(temp.path()));
        let conn = Connection::open(db).unwrap();
        assert_eq!(
            conn.query_row("SELECT COUNT(*) FROM embeddings", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
    }

    #[test]
    fn candidate_coverage_zero_faces_corruption_and_persistence() {
        let temp = tempfile::tempdir().unwrap();
        let mut c = cache(temp.path());
        assert!(c.candidates("missing", 0.6).unwrap().is_none());
        c.put_candidates("empty", 0.3, &[]).unwrap();
        assert_eq!(c.candidates("empty", 0.6).unwrap().unwrap().len(), 0);
        assert!(c.candidates("empty", 0.2).unwrap().is_none());
        c.put_candidates("faces", 0.3, &[candidate(0.7, 0.), candidate(0.8, 30.)])
            .unwrap();
        drop(c);
        let mut c = cache(temp.path());
        assert_eq!(c.candidates("faces", 0.6).unwrap().unwrap().len(), 2);
        c.connection
            .execute(
                "UPDATE face_candidates SET data=X'00' WHERE cache_key='faces'",
                [],
            )
            .unwrap();
        assert!(c.candidates("faces", 0.6).unwrap().is_none());
    }

    #[test]
    fn reconstruction_preserves_ties_and_top_k_order() {
        let temp = tempfile::tempdir().unwrap();
        let mut c = cache(temp.path());
        let candidates = vec![
            candidate(0.6, 0.),
            candidate(0.6, 1.),
            candidate(0.9, 100.),
            candidate(0.3, 200.),
        ];
        c.put_candidates("key", 0.3, &candidates).unwrap();
        for threshold in [0.3, 0.6, 0.7, 0.95] {
            let direct = filter_candidates(candidates.clone(), threshold, 0.3);
            let cached = filter_candidates(
                c.candidates("key", threshold).unwrap().unwrap(),
                threshold,
                0.3,
            );
            assert_eq!(
                direct.iter().map(|f| f.bbox).collect::<Vec<_>>(),
                cached.iter().map(|f| f.bbox).collect::<Vec<_>>()
            );
        }
        assert_eq!(filter_candidates(candidates, 0.6, 0.3)[1].bbox[0], 0.);
        let many: Vec<_> = (0..5001).map(|i| candidate(0.6, (i * 20) as f32)).collect();
        c.put_candidates("many", 0.3, &many).unwrap();
        assert_eq!(c.candidates("many", 0.6).unwrap().unwrap().len(), 5001);
        assert_eq!(filter_candidates(many, 0.6, 0.3).len(), 5000);
    }

    #[test]
    fn vectors_validate_blob_norm_finiteness_and_model() {
        let temp = tempfile::tempdir().unwrap();
        let mut c = cache(temp.path());
        c.put_vector("face", "model1", &vector()).unwrap();
        assert_eq!(c.vector("face", "model1").unwrap().unwrap(), vector());
        assert!(c.vector("face", "model2").unwrap().is_none());
        assert!(c.put_vector("face", "bad", &vec![0.; 128]).is_err());
        let mut invalid = vector();
        invalid[1] = f32::NAN;
        assert!(c.put_vector("face", "bad", &invalid).is_err());
        assert!(c.put_vector("face", "bad", &[1.]).is_err());
        c.connection
            .execute("UPDATE face_vectors SET vector=X'00'", [])
            .unwrap();
        assert!(c.vector("face", "model1").unwrap().is_none());
    }

    #[test]
    fn exact_geometry_and_separate_thumbnail_keys() {
        let a = [[1., 2.]; 5];
        let mut b = a;
        b[0][0] += 0.0001;
        assert_ne!(aligned_key("image", &a), aligned_key("image", &b));
        assert_ne!(aligned_key("image", &a), aligned_key("other", &a));
        assert_ne!(
            thumbnail_key("image", &[0., 0., 10., 10.]),
            thumbnail_key("image", &[1., 0., 10., 10.])
        );
    }

    #[test]
    fn location_changes_do_not_invalidate_duplicate_content() {
        let temp = tempfile::tempdir().unwrap();
        let c = cache(temp.path());
        c.remember_location(Path::new("a.png"), "stamp1", "hashA")
            .unwrap();
        c.remember_location(Path::new("b.png"), "stamp1", "hashA")
            .unwrap();
        c.remember_location(Path::new("a.png"), "stamp2", "hashB")
            .unwrap();
        assert_eq!(
            c.known_hash(Path::new("b.png"), "stamp1")
                .unwrap()
                .as_deref(),
            Some("hashA")
        );
        assert!(
            c.known_hash(Path::new("a.png"), "stamp1")
                .unwrap()
                .is_none()
        );
        c.set_excluded(Path::new("a.png"), "face", true).unwrap();
        assert!(c.is_excluded(Path::new("a.png"), "face").unwrap());
        assert!(!c.is_excluded(Path::new("b.png"), "face").unwrap());
    }

    #[test]
    fn artifacts_repair_without_touching_originals() {
        let temp = tempfile::tempdir().unwrap();
        let mut c = cache(temp.path());
        let source = temp.path().join("original.png");
        std::fs::write(&source, b"original").unwrap();
        let dest = c.artifact_path(&digest("face"), "aligned");
        c.write_artifact(&dest, 112, || Ok(RgbImage::new(112, 112)))
            .unwrap();
        c.write_artifact(&dest, 112, || panic!("valid artifact must be reused"))
            .unwrap();
        std::fs::write(&dest, b"broken").unwrap();
        c.write_artifact(&dest, 112, || Ok(RgbImage::new(112, 112)))
            .unwrap();
        assert_eq!(c.counters.artifacts_written, 2);
        assert!(
            c.write_artifact(&source, 112, || Ok(RgbImage::new(112, 112)))
                .is_err()
        );
        assert_eq!(std::fs::read(source).unwrap(), b"original");
    }
}
