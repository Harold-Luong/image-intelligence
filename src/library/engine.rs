use super::{IndexConfig, Item, LibraryStore};
use crate::{
    DinoV2,
    embedding_cache::EmbeddingCache,
    face_engine::{
        cache::{digest, file_stamp},
        processing::FaceSession,
    },
};
use anyhow::{Context, Result, ensure};
use rusqlite::{OptionalExtension, params};
use std::{
    io::{Cursor, Read},
    path::{Path, PathBuf},
};

pub struct IndexEngine {
    store: LibraryStore,
    database: PathBuf,
    models: PathBuf,
    artifacts: PathBuf,
    sessions: PathBuf,
    visual_cache: Option<EmbeddingCache>,
    visual_model: Option<DinoV2>,
    visual_stamp: String,
    faces: Option<FaceSession>,
    face_strict: Option<bool>,
    pub visual_inferences: u64,
    pub visual_hits: u64,
}
impl IndexEngine {
    pub fn new(database: &Path, models: &Path, artifacts: &Path, sessions: &Path) -> Result<Self> {
        Ok(Self {
            store: LibraryStore::open(database)?,
            database: database.into(),
            models: models.into(),
            artifacts: artifacts.into(),
            sessions: sessions.into(),
            visual_cache: None,
            visual_model: None,
            visual_stamp: String::new(),
            faces: None,
            face_strict: None,
            visual_inferences: 0,
            visual_hits: 0,
        })
    }
    fn visual(&mut self, path: &Path, hash: &str) -> Result<()> {
        let model = self.models.join("dinov2-small.onnx");
        let stamp = file_stamp(&model)?;
        if self.visual_cache.is_none() || self.visual_stamp != stamp {
            self.visual_cache = Some(EmbeddingCache::new(&self.database, &model)?);
            self.visual_model = None;
            self.visual_stamp = stamp.clone();
        }
        let cache = self.visual_cache.as_ref().unwrap();
        if cache.get(hash)?.is_some() {
            self.visual_hits += 1;
            return Ok(());
        }
        // Decode the exact bytes hashed; preserve legacy DINO orientation/preprocessing keys.
        let bytes = read_image(path)?;
        ensure!(
            digest(&bytes) == hash,
            "Image changed before visual inference"
        );
        let mut reader = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
        let mut limits = image::Limits::default();
        limits.max_alloc = Some(256 * 1024 * 1024);
        reader.limits(limits);
        let image = reader.decode()?.to_rgb8();
        ensure!(
            u64::from(image.width()) * u64::from(image.height()) <= 40_000_000,
            "Image exceeds 40 megapixels"
        );
        if self.visual_model.is_none() {
            self.visual_model = Some(DinoV2::new(&model)?);
        }
        let tensor = crate::preprocess::normalize(&crate::preprocess::global_image(&image));
        self.visual_inferences += 1;
        let vector = self.visual_model.as_mut().unwrap().embed_tensor(tensor)?;
        ensure!(
            file_stamp(&model)? == stamp,
            "Model changed during inference"
        );
        cache.put(hash, &vector)
    }
    pub fn process(&mut self, path: &Path, config: &IndexConfig) -> Result<Item> {
        let stamp = file_stamp(path)?;
        let known: Option<String> = if config.strict {
            None
        } else {
            self.store.db.query_row("SELECT hash FROM library_items WHERE path=?1 AND stamp=?2 AND hash<>'' AND done=1 ORDER BY scan_id DESC LIMIT 1",params![path.to_string_lossy(),stamp],|r|r.get(0)).optional()?
        };
        let hash = match known {
            Some(hash) => hash,
            None => digest(read_image(path)?),
        };
        let mut item = Item::pending(path.into());
        item.hash = hash.clone();
        item.stamp = stamp.clone();
        let mut errors = Vec::new();
        if config.mode != "faces" {
            match self.visual(path, &hash) {
                Ok(()) => item.visual = "complete".into(),
                Err(e) => {
                    item.visual = "failed".into();
                    errors.push(format!("DINOv2: {e:#}"));
                }
            }
        } else {
            item.visual = "skipped".into();
        }
        if config.mode != "visual" {
            let outcome = (|| -> Result<_> {
                if self.faces.is_none() {
                    self.faces = Some(FaceSession::persistent(
                        self.models.clone(),
                        self.sessions.clone(),
                        &self.database,
                        &self.artifacts,
                    )?);
                }
                let faces = self.faces.as_mut().unwrap();
                if self.face_strict != Some(config.strict) {
                    faces.set_strict_verification(config.strict)?;
                    self.face_strict = Some(config.strict);
                }
                faces.index_source(path, config.face.clone())
            })();
            match outcome {
                Ok((face_hash, detection_error, embedding_error)) => {
                    ensure!(face_hash == hash, "Image changed between analysis stages");
                    item.detection = if detection_error.is_empty() {
                        "complete"
                    } else {
                        "failed"
                    }
                    .into();
                    item.embedding = if embedding_error.is_empty() && detection_error.is_empty() {
                        "complete"
                    } else {
                        "failed"
                    }
                    .into();
                    if !detection_error.is_empty() {
                        errors.push(detection_error);
                    }
                    if !embedding_error.is_empty() {
                        errors.push(embedding_error);
                    }
                }
                Err(e) => {
                    item.detection = "failed".into();
                    item.embedding = "failed".into();
                    errors.push(format!("Face: {e:#}"));
                }
            }
        } else {
            item.detection = "skipped".into();
            item.embedding = "skipped".into();
        }
        ensure!(file_stamp(path)? == stamp, "Image changed during indexing");
        item.error = errors.join("; ");
        Ok(item)
    }
    pub fn face_counters(&self) -> Result<crate::face_engine::cache::CacheCounters> {
        Ok(self
            .faces
            .as_ref()
            .map(|f| f.cache_status())
            .transpose()?
            .flatten()
            .map(|s| s.counters)
            .unwrap_or_default())
    }
}
fn read_image(path: &Path) -> Result<Vec<u8>> {
    const MAX: u64 = 128 * 1024 * 1024;
    let file = std::fs::File::open(path).context("Cannot read image")?;
    ensure!(file.metadata()?.len() <= MAX, "Image exceeds 128 MB");
    let mut bytes = Vec::new();
    file.take(MAX + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= MAX, "Image exceeds 128 MB");
    Ok(bytes)
}
