//! Session-scoped face processing shared by native clients. CLI defaults remain independent.
use super::{
    alignment::align_face,
    cache::{
        CacheStatus, DETECTION_VERSION, FaceCache, SFACE_VERSION, aligned_key, digest, file_stamp,
        thumbnail_key,
    },
    sface::{SFace, cosine_similarity},
    thumbnail::create_thumbnail,
    yunet::YuNet,
};
use crate::search_control::SearchCancellation;
use anyhow::{Context, Result, ensure};
use image::{ImageDecoder, ImageReader};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    time::Instant,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FaceConfig {
    pub threshold: f32,
    pub multiscale: bool,
    pub max_side: u32,
    pub local_nms: f32,
    pub global_nms: f32,
}
impl FaceConfig {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.threshold.is_finite() && (0.3..=0.95).contains(&self.threshold),
            "Ngưỡng phát hiện phải từ 0.30 đến 0.95"
        );
        ensure!(
            (32..=4096).contains(&self.max_side),
            "Kích thước phải từ 32 đến 4096"
        );
        for value in [self.local_nms, self.global_nms] {
            ensure!(
                value.is_finite() && (0.0..=1.0).contains(&value),
                "NMS IoU phải từ 0 đến 1"
            );
        }
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct ProcessedFace {
    pub id: String,
    pub index: usize,
    pub confidence: f32,
    pub bbox: [f32; 4],
    pub landmarks: [[f32; 2]; 5],
    pub aligned_path: Option<PathBuf>,
    pub thumbnail_path: Option<PathBuf>,
    pub embedding_ready: bool,
    pub excluded: bool,
    pub error: Option<String>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct FaceResult {
    pub id: String,
    pub source_path: PathBuf,
    pub image_sha256: String,
    /// Compatibility field: display reads the original source, not a generated full-image copy.
    pub preview_path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub config: FaceConfig,
    pub faces: Vec<ProcessedFace>,
    pub elapsed_ms: u128,
}
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FaceSelection {
    pub processing_id: String,
    pub face_ids: Vec<String>,
}
#[derive(Serialize)]
pub struct FacePair {
    pub a: String,
    pub b: String,
    pub score: f32,
}
#[derive(Serialize)]
pub struct Comparison {
    pub pairs: Vec<FacePair>,
    pub elapsed_ms: u128,
}

pub struct FaceSession {
    pub(crate) inference_allowed: bool,
    pub(super) cache: Option<FaceCache>,
    detector_key: String,
    pub(super) recognizer_key: String,
    strict_verification: bool,
    pub(super) detector: Option<YuNet>,
    pub(super) recognizer: Option<SFace>,
    pub(super) results: HashMap<String, FaceResult>,
    pub(super) embeddings: HashMap<String, Vec<f32>>,
    pub(super) sequence: u64,
    pub(super) model_directory: PathBuf,
    pub(super) root: PathBuf,
    pub(super) folder: Option<super::folder::FaceFolderSnapshot>,
    pub(super) library: Option<super::folder::FaceFolderSnapshot>,
}
impl FaceSession {
    pub fn new(model_directory: PathBuf, root: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&root)?;
        let root = root.canonicalize()?;
        Ok(Self {
            inference_allowed: true,
            cache: None,
            detector_key: String::new(),
            recognizer_key: String::new(),
            strict_verification: false,
            detector: None,
            recognizer: None,
            results: HashMap::new(),
            embeddings: HashMap::new(),
            sequence: 0,
            model_directory,
            root,
            folder: None,
            library: None,
        })
    }

    pub fn persistent(
        model_directory: PathBuf,
        session_root: PathBuf,
        database: &Path,
        artifacts: &Path,
    ) -> Result<Self> {
        let mut session = Self::new(model_directory, session_root)?;
        session.cache = Some(FaceCache::open(database, artifacts)?);
        let cache_root = &session.cache.as_ref().unwrap().root;
        ensure!(
            !cache_root.starts_with(&session.root) && !session.root.starts_with(cache_root),
            "Persistent artifacts and temporary session roots must be separate"
        );
        session.strict_verification = session.cache.as_ref().unwrap().strict_verification()?;
        Ok(session)
    }

    pub fn cache_status(&self) -> Result<Option<CacheStatus>> {
        self.cache.as_ref().map(FaceCache::status).transpose()
    }

    pub fn set_strict_verification(&mut self, strict: bool) -> Result<()> {
        if let Some(cache) = &self.cache {
            cache.set_strict_verification(strict)?;
        }
        self.strict_verification = strict;
        Ok(())
    }

    fn processed_key(&mut self, hash: &str, config: &FaceConfig) -> Result<Option<String>> {
        let model = self
            .model_directory
            .join("face_detection_yunet_2026may.onnx");
        self.cache
            .as_mut()
            .map(|cache| {
                Ok(digest(format!(
                    "{hash}:{}:{DETECTION_VERSION}:processed-align1-thumb1-top5000-v1:{}",
                    cache.fingerprint(&model)?,
                    serde_json::to_string(config)?
                )))
            })
            .transpose()
    }

    fn restore_cached(
        &mut self,
        path: &Path,
        hash: &str,
        config: &FaceConfig,
        stamp: &str,
    ) -> Result<Option<FaceResult>> {
        let Some(key) = self.processed_key(hash, config)? else {
            return Ok(None);
        };
        let cache = self.cache.as_mut().unwrap();
        let Some(mut result) = cache.processed(&key)? else {
            return Ok(None);
        };
        if result.image_sha256 != hash
            || result.config != *config
            || !cache.artifacts_valid(&result)
        {
            return Ok(None);
        }
        ensure!(
            file_stamp(path)? == stamp,
            "Image changed during cache lookup"
        );
        self.sequence += 1;
        result.id = format!("{}-{}", &hash[..16], self.sequence);
        result.source_path = path.to_owned();
        result.preview_path = path.to_owned();
        result.elapsed_ms = 0;
        for (i, face) in result.faces.iter_mut().enumerate() {
            face.id = format!("{}:{}", result.id, i + 1);
            face.embedding_ready = false;
            face.excluded = cache.is_excluded(path, &aligned_key(hash, &face.landmarks))?;
        }
        cache.remember_location(path, stamp, hash)?;
        cache.counters.processed_hits += 1;
        Ok(Some(result))
    }

    fn detect_image(
        &mut self,
        image: &image::RgbImage,
        hash: &str,
        config: &FaceConfig,
        cancel: &SearchCancellation,
    ) -> Result<Vec<super::yunet::FaceDetection>> {
        let model = self
            .model_directory
            .join("face_detection_yunet_2026may.onnx");
        let fingerprint = match self.cache.as_mut() {
            Some(cache) => cache.fingerprint(&model)?,
            None => String::new(),
        };
        if self.detector_key != fingerprint {
            self.detector = None;
            self.detector_key = fingerprint.clone();
        }
        let mut scales = if config.multiscale {
            let mut values: Vec<u32> = [320, 640, 1280]
                .into_iter()
                .filter(|v| *v <= config.max_side)
                .collect();
            values.push(config.max_side);
            values
        } else {
            vec![config.max_side]
        };
        let max = image.width().max(image.height()).max(32);
        for scale in &mut scales {
            *scale = (*scale).min(max);
        }
        scales.sort_unstable();
        scales.dedup();
        let mut faces = Vec::new();
        for scale in scales {
            cancel.check()?;
            // Key includes actual resized dimensions (unpadding and mapping depend on these).
            let factor = (scale as f32 / image.width().max(image.height()) as f32).min(1.);
            let rw = ((image.width() as f32 * factor).round() as u32).max(1);
            let rh = ((image.height() as f32 * factor).round() as u32).max(1);
            let key = digest(format!(
                "{hash}:{fingerprint}:{DETECTION_VERSION}:{rw}:{rh}"
            ));
            let cached = match self.cache.as_mut() {
                Some(cache) => cache.candidates(&key, config.threshold)?,
                None => None,
            };
            let candidates = match cached {
                Some(faces) => faces,
                None => {
                    ensure!(
                        self.inference_allowed,
                        "Cache phát hiện chưa sẵn sàng; cập nhật thư viện"
                    );
                    if self.detector.is_none() {
                        self.detector = Some(YuNet::new(&model)?);
                    }
                    let base = if self.cache.is_some() {
                        config.threshold.min(0.30)
                    } else {
                        config.threshold
                    };
                    if let Some(cache) = &mut self.cache {
                        cache.counters.yunet_inferences += 1;
                    }
                    let faces = self
                        .detector
                        .as_mut()
                        .unwrap()
                        .candidates(image, base, scale)?;
                    if let Some(cache) = &self.cache {
                        cache.put_candidates(&key, base, &faces)?;
                    }
                    faces
                }
            };
            faces.extend(super::yunet::filter_candidates(
                candidates,
                config.threshold,
                config.local_nms,
            ));
        }
        if config.multiscale {
            faces = super::yunet::suppress(faces, config.global_nms);
        }
        Ok(faces)
    }

    pub(super) fn embedding_model_key(&mut self) -> Result<String> {
        let model = self
            .model_directory
            .join("face_recognition_sface_2021dec.onnx");
        let fingerprint = match self.cache.as_mut() {
            Some(cache) => cache.fingerprint(&model)?,
            None => String::new(),
        };
        Ok(format!("{fingerprint}:{SFACE_VERSION}"))
    }

    pub(super) fn embedding_for(&mut self, face: &ProcessedFace) -> Result<Vec<f32>> {
        let model = self
            .model_directory
            .join("face_recognition_sface_2021dec.onnx");
        let model_key = self.embedding_model_key()?;
        if self.recognizer_key != model_key {
            self.recognizer = None;
            self.embeddings.clear();
            self.recognizer_key = model_key.clone();
        }
        let path = face
            .aligned_path
            .as_ref()
            .context("Chưa có ảnh căn chỉnh")?;
        let alignment = path
            .file_stem()
            .and_then(|s| s.to_str())
            .context("Invalid alignment key")?;
        if let Some(cache) = &mut self.cache {
            if let Some(vector) = cache.vector(alignment, &model_key)? {
                return Ok(vector);
            }
        } else if let Some(vector) = self.embeddings.get(&face.id) {
            return Ok(vector.clone());
        }
        if self.recognizer.is_none() {
            ensure!(
                self.inference_allowed,
                "Cache embedding chưa sẵn sàng; cập nhật thư viện"
            );
            self.recognizer = Some(SFace::new(&model)?);
        }
        let image = image::open(path)?.into_rgb8();
        ensure!(
            self.inference_allowed,
            "Cache embedding chưa sẵn sàng; cập nhật thư viện"
        );
        if let Some(cache) = &mut self.cache {
            cache.counters.sface_inferences += 1;
        }
        let vector = self.recognizer.as_mut().unwrap().embed(&image)?;
        if let Some(cache) = &self.cache {
            cache.put_vector(alignment, &model_key, &vector)?;
        }
        Ok(vector)
    }

    pub fn process(
        &mut self,
        path: &Path,
        config: FaceConfig,
        cancel: &SearchCancellation,
        progress: impl Fn(&str),
    ) -> Result<FaceResult> {
        ensure!(
            self.results.len() < 24,
            "Phiên đã có 24 ảnh. Xóa kết quả không cần trong Thư viện phiên."
        );
        let result = self.process_image(path, config, cancel, progress)?;
        self.results.insert(result.id.clone(), result.clone());
        Ok(result)
    }

    /// Index one source without retaining its vectors or creating an all-pairs matrix.
    pub fn index_source(
        &mut self,
        path: &Path,
        config: FaceConfig,
    ) -> Result<(String, String, String)> {
        let result = self.process_image(path, config, &SearchCancellation::default(), |_| {})?;
        let mut detection_errors = Vec::new();
        let mut embedding_errors = Vec::new();
        for face in &result.faces {
            if let Some(error) = &face.error {
                detection_errors.push(error.clone());
                continue;
            }
            if !face.excluded {
                if let Err(error) = self.embedding_for(face) {
                    embedding_errors.push(error.to_string());
                }
            }
        }
        self.remove_folder(&result.id)?;
        Ok((
            result.image_sha256,
            detection_errors.join("; "),
            embedding_errors.join("; "),
        ))
    }

    /// Only face crops are generated; every full-image view reads the original source.
    pub(super) fn process_image(
        &mut self,
        path: &Path,
        config: FaceConfig,
        cancel: &SearchCancellation,
        progress: impl Fn(&str),
    ) -> Result<FaceResult> {
        config.validate()?;
        let start = Instant::now();
        cancel.check()?;
        progress("Đang đọc ảnh");
        let path = path.canonicalize().context("Không tìm thấy ảnh")?;
        let stamp = file_stamp(&path)?;
        if !self.strict_verification {
            let known = self
                .cache
                .as_ref()
                .map(|c| c.known_hash(&path, &stamp))
                .transpose()?
                .flatten();
            if let Some(hash) = known {
                if let Some(result) = self.restore_cached(&path, &hash, &config, &stamp)? {
                    return Ok(result);
                }
            }
        }
        let file = std::fs::File::open(&path)?;
        const MAX_BYTES: u64 = 128 * 1024 * 1024;
        ensure!(
            file.metadata()?.len() <= MAX_BYTES,
            "Ảnh vượt giới hạn 128 MB"
        );
        let mut bytes = Vec::new();
        file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
        ensure!(bytes.len() as u64 <= MAX_BYTES, "Ảnh vượt giới hạn 128 MB");
        let hash = format!("{:x}", Sha256::digest(&bytes));
        if let Some(result) = self.restore_cached(&path, &hash, &config, &stamp)? {
            return Ok(result);
        }
        let processed_key = self.processed_key(&hash, &config)?;
        let mut reader = ImageReader::new(Cursor::new(&bytes)).with_guessed_format()?;
        ensure!(
            matches!(
                reader.format(),
                Some(
                    image::ImageFormat::Jpeg
                        | image::ImageFormat::Png
                        | image::ImageFormat::WebP
                        | image::ImageFormat::Bmp
                        | image::ImageFormat::Tiff
                )
            ),
            "Chỉ hỗ trợ JPG, PNG, WebP, BMP và TIFF"
        );
        let mut limits = image::Limits::default();
        limits.max_alloc = Some(256 * 1024 * 1024);
        reader.limits(limits);
        let mut decoder = reader.into_decoder()?;
        let (w, h) = decoder.dimensions();
        ensure!(
            u64::from(w) * u64::from(h) <= 40_000_000,
            "Ảnh vượt giới hạn 40 megapixel"
        );
        let orientation = decoder.orientation()?;
        let mut decoded = image::DynamicImage::from_decoder(decoder)?;
        decoded.apply_orientation(orientation);
        let image = decoded.into_rgb8();
        drop(bytes);
        cancel.check()?;
        progress("Đang phát hiện khuôn mặt hoặc đọc cache");
        let detections = self.detect_image(&image, &hash, &config, cancel)?;
        cancel.check()?;
        ensure!(
            detections.len() <= 100,
            "Có hơn 100 khuôn mặt. Tăng ngưỡng hoặc chọn ảnh nhỏ hơn."
        );
        self.sequence += 1;
        // Each run is isolated, including identical images processed with different settings/models.
        let id = format!("{}-{}", &hash[..16], self.sequence);
        let folder = self.root.join(&id);
        let outcome = (|| -> Result<FaceResult> {
            std::fs::create_dir_all(folder.join("aligned"))?;
            std::fs::create_dir_all(folder.join("thumbnails"))?;
            let preview_path = path.clone();
            progress("Đang tạo ảnh căn chỉnh và ảnh xem trước");
            let mut faces = Vec::new();
            for (i, detection) in detections.into_iter().enumerate() {
                cancel.check()?;
                let mut face = ProcessedFace {
                    id: format!("{id}:{}", i + 1),
                    index: i + 1,
                    confidence: detection.confidence,
                    bbox: detection.bbox,
                    landmarks: detection.landmarks,
                    aligned_path: None,
                    thumbnail_path: None,
                    embedding_ready: false,
                    excluded: false,
                    error: None,
                };
                let generated = (|| -> Result<()> {
                    if let Some(cache) = &mut self.cache {
                        let thumb = cache
                            .artifact_path(&thumbnail_key(&hash, &detection.bbox), "thumbnails");
                        cache.write_artifact(&thumb, 256, || {
                            create_thumbnail(&image, &detection.bbox)
                        })?;
                        face.thumbnail_path = Some(thumb);
                        let key = aligned_key(&hash, &detection.landmarks);
                        let aligned = cache.artifact_path(&key, "aligned");
                        cache.write_artifact(&aligned, 112, || {
                            align_face(&image, &detection.landmarks)
                        })?;
                        face.aligned_path = Some(aligned);
                        face.excluded = cache.is_excluded(&path, &key)?;
                    } else {
                        let thumb = folder
                            .join("thumbnails")
                            .join(format!("face_{:03}.png", i + 1));
                        create_thumbnail(&image, &detection.bbox)?.save(&thumb)?;
                        face.thumbnail_path = Some(thumb);
                        let aligned = folder
                            .join("aligned")
                            .join(format!("face_{:03}.png", i + 1));
                        align_face(&image, &detection.landmarks)?.save(&aligned)?;
                        face.aligned_path = Some(aligned);
                    }
                    Ok(())
                })();
                if let Err(e) = generated {
                    face.error = Some(e.to_string());
                    face.excluded = true;
                }
                faces.push(face);
            }
            cancel.check()?;
            Ok(FaceResult {
                id: id.clone(),
                source_path: path,
                image_sha256: hash,
                preview_path,
                width: image.width(),
                height: image.height(),
                config,
                faces,
                elapsed_ms: start.elapsed().as_millis(),
            })
        })();
        if outcome.is_err() {
            self.remove_folder(&id)?;
        }
        if let Ok(result) = &outcome {
            ensure!(
                file_stamp(&result.source_path)? == stamp,
                "Image changed during processing"
            );
            if let Some(cache) = &self.cache {
                if let Some(key) = &processed_key {
                    cache.put_processed(key, result)?;
                }
                cache.remember_location(&result.source_path, &stamp, &result.image_sha256)?;
            }
        }
        outcome
    }

    pub(super) fn selected(&self, selection: &FaceSelection) -> Result<Vec<ProcessedFace>> {
        ensure!(
            !selection.face_ids.is_empty() && selection.face_ids.len() <= 100,
            "Chọn từ 1 đến 100 khuôn mặt"
        );
        let result = self
            .results
            .get(&selection.processing_id)
            .context("Kết quả đã hết hiệu lực, hãy phát hiện lại")?;
        let mut faces = Vec::new();
        for id in &selection.face_ids {
            ensure!(
                !faces.iter().any(|f: &ProcessedFace| &f.id == id),
                "Khuôn mặt bị chọn trùng"
            );
            let face = result
                .faces
                .iter()
                .find(|f| &f.id == id)
                .context("Khuôn mặt không thuộc kết quả")?;
            ensure!(
                !face.excluded && face.error.is_none(),
                "Khuôn mặt đã bị loại trừ hoặc không hợp lệ"
            );
            faces.push(face.clone());
        }
        Ok(faces)
    }

    pub fn compare(
        &mut self,
        a: FaceSelection,
        b: FaceSelection,
        cancel: &SearchCancellation,
        progress: impl Fn(&str),
    ) -> Result<Comparison> {
        let start = Instant::now();
        let a = self.selected(&a)?;
        let b = self.selected(&b)?;
        let expected_model = self.embedding_model_key()?;
        ensure!(
            a.len() * b.len() <= 2500,
            "Tối đa 2.500 cặp mỗi lượt; hãy chọn ít khuôn mặt hơn"
        );
        self.prepare_embeddings(&a, cancel)?;
        self.prepare_embeddings(&b, cancel)?;
        ensure!(
            self.recognizer_key == expected_model,
            "SFace changed during comparison; retry"
        );
        progress("Đang so sánh khuôn mặt");
        let mut pairs = Vec::new();
        for left in &a {
            cancel.check()?;
            for right in &b {
                pairs.push(FacePair {
                    a: left.id.clone(),
                    b: right.id.clone(),
                    score: cosine_similarity(
                        &self.embeddings[&left.id],
                        &self.embeddings[&right.id],
                    )?,
                });
            }
        }
        pairs.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| a.a.cmp(&b.a))
                .then_with(|| a.b.cmp(&b.b))
        });
        cancel.check()?;
        Ok(Comparison {
            pairs,
            elapsed_ms: start.elapsed().as_millis(),
        })
    }

    pub(super) fn prepare_embeddings(
        &mut self,
        faces: &[ProcessedFace],
        cancel: &SearchCancellation,
    ) -> Result<()> {
        cancel.check()?;
        let expected_model = if faces.is_empty() {
            String::new()
        } else {
            self.embedding_model_key()?
        };
        for face in faces {
            cancel.check()?;
            let vector = self.embedding_for(face)?;
            ensure!(
                self.recognizer_key == expected_model,
                "SFace changed during processing; retry"
            );
            self.embeddings.insert(face.id.clone(), vector);
            for result in self.results.values_mut() {
                if let Some(saved) = result.faces.iter_mut().find(|f| f.id == face.id) {
                    saved.embedding_ready = true;
                }
            }
        }
        cancel.check()?;
        Ok(())
    }
    pub fn exclude(&mut self, processing_id: &str, face_id: &str, excluded: bool) -> Result<()> {
        let result = self
            .results
            .get(processing_id)
            .context("Kết quả không tồn tại")?;
        if let Some(cache) = &self.cache {
            let face = result
                .faces
                .iter()
                .find(|f| f.id == face_id)
                .context("Khuôn mặt không tồn tại")?;
            ensure!(
                excluded || face.error.is_none(),
                "Không thể khôi phục khuôn mặt bị lỗi xử lý"
            );
            cache.set_excluded(
                &result.source_path,
                &aligned_key(&result.image_sha256, &face.landmarks),
                excluded,
            )?;
        }
        let face = self
            .results
            .get_mut(processing_id)
            .context("Kết quả không tồn tại")?
            .faces
            .iter_mut()
            .find(|f| f.id == face_id)
            .context("Khuôn mặt không tồn tại")?;
        ensure!(
            excluded || face.error.is_none(),
            "Không thể khôi phục khuôn mặt bị lỗi xử lý"
        );
        face.excluded = excluded;
        Ok(())
    }
    pub(super) fn remove_folder(&self, id: &str) -> Result<()> {
        let folder = self.root.join(id);
        if folder.exists() {
            let resolved = folder.canonicalize()?;
            ensure!(
                resolved.starts_with(&self.root) && resolved != self.root,
                "Đường dẫn kết quả không hợp lệ"
            );
            std::fs::remove_dir_all(resolved)?;
        }
        Ok(())
    }
    pub fn release(&mut self, id: &str) -> Result<()> {
        if let Some(result) = self.results.get(id) {
            self.remove_folder(id)?;
            for face in &result.faces {
                self.embeddings.remove(&face.id);
            }
            self.results.remove(id);
        }
        Ok(())
    }
}
impl Drop for FaceSession {
    fn drop(&mut self) {
        for folder in [&self.folder, &self.library].into_iter().flatten() {
            for id in &folder.processing_ids {
                let _ = self.remove_folder(id);
            }
        }
        for id in self.results.keys() {
            let _ = self.remove_folder(id);
        }
        let _ = std::fs::remove_dir(&self.root);
    }
}

#[cfg(test)]
mod persistent_tests {
    use super::super::yunet::FaceDetection;
    use super::*;

    fn config() -> FaceConfig {
        FaceConfig {
            threshold: 0.6,
            multiscale: false,
            max_side: 256,
            local_nms: 0.3,
            global_nms: 0.3,
        }
    }
    fn session(root: &Path) -> FaceSession {
        FaceSession::persistent(
            root.join("models"),
            root.join("sessions"),
            &root.join("cache.db"),
            &root.join("artifacts"),
        )
        .unwrap()
    }
    fn setup(root: &Path) -> PathBuf {
        std::fs::create_dir(root.join("models")).unwrap();
        for model in [
            "face_detection_yunet_2026may.onnx",
            "face_recognition_sface_2021dec.onnx",
        ] {
            // Deliberately invalid ONNX: a test cannot silently pass by executing inference.
            std::fs::write(
                root.join("models").join(model),
                b"fake model for cache-only test",
            )
            .unwrap();
        }
        let source = root.join("source.png");
        image::RgbImage::from_fn(256, 256, |x, y| image::Rgb([x as u8, y as u8, 128]))
            .save(&source)
            .unwrap();
        source
    }
    fn seed(session: &mut FaceSession, source: &Path, faces: usize) {
        let hash = crate::embedding_cache::sha256_file(source).unwrap();
        let model = session
            .model_directory
            .join("face_detection_yunet_2026may.onnx");
        let cache = session.cache.as_mut().unwrap();
        let fingerprint = cache.fingerprint(&model).unwrap();
        let key = digest(format!("{hash}:{fingerprint}:{DETECTION_VERSION}:256:256"));
        let candidates: Vec<_> = (0..faces)
            .map(|i| {
                let offset = 120. * i as f32;
                FaceDetection {
                    confidence: if i == 0 { 0.9 } else { 0.5 },
                    bbox: [20. + offset, 20., 70., 85.],
                    landmarks: [
                        [38. + offset, 52.],
                        [73. + offset, 52.],
                        [56. + offset, 72.],
                        [42. + offset, 92.],
                        [70. + offset, 92.],
                    ],
                }
            })
            .collect();
        cache.put_candidates(&key, 0.3, &candidates).unwrap();
        let sf = cache
            .fingerprint(
                &session
                    .model_directory
                    .join("face_recognition_sface_2021dec.onnx"),
            )
            .unwrap();
        for (i, face) in candidates.iter().enumerate() {
            let mut vector = vec![0.; 128];
            vector[i] = 1.;
            cache
                .put_vector(
                    &aligned_key(&hash, &face.landmarks),
                    &format!("{sf}:{SFACE_VERSION}"),
                    &vector,
                )
                .unwrap();
        }
    }

    #[test]
    fn restart_duplicate_rename_exclusions_and_artifact_repair_skip_models() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let source = setup(root);
        let cancel = SearchCancellation::default();
        let mut s = session(root);
        seed(&mut s, &source, 2);
        let first = s.process(&source, config(), &cancel, |_| {}).unwrap();
        assert_eq!(first.faces.len(), 1);
        assert_eq!(s.embedding_for(&first.faces[0]).unwrap()[0], 1.);
        let artifact = first.faces[0].aligned_path.clone().unwrap();
        s.exclude(&first.id, &first.faces[0].id, true).unwrap();
        s.release(&first.id).unwrap();
        drop(s);
        assert!(artifact.exists());
        let mut s = session(root);
        let warm = s.process(&source, config(), &cancel, |_| {}).unwrap();
        assert!(warm.faces[0].excluded);
        let duplicate = root.join("duplicate.png");
        std::fs::copy(&source, &duplicate).unwrap();
        let copied = s.process(&duplicate, config(), &cancel, |_| {}).unwrap();
        assert!(!copied.faces[0].excluded);
        assert_eq!(copied.source_path, duplicate.canonicalize().unwrap());
        assert_eq!(copied.faces[0].aligned_path, warm.faces[0].aligned_path);
        let renamed = root.join("renamed.png");
        std::fs::rename(&duplicate, &renamed).unwrap();
        assert!(s.process(&renamed, config(), &cancel, |_| {}).is_ok());
        std::fs::remove_file(&artifact).unwrap();
        let repaired = s.process(&source, config(), &cancel, |_| {}).unwrap();
        assert!(artifact.exists());
        assert_eq!(s.embedding_for(&repaired.faces[0]).unwrap()[0], 1.);
        let counters = &s.cache.as_ref().unwrap().counters;
        assert_eq!(counters.yunet_inferences, 0);
        assert_eq!(counters.sface_inferences, 0);
        assert!(counters.processed_hits >= 3);
        assert_eq!(counters.artifacts_written, 1);
    }

    #[test]
    fn threshold_change_reuses_candidates_and_correct_face_embeddings() {
        let tmp = tempfile::tempdir().unwrap();
        let source = setup(tmp.path());
        let mut s = session(tmp.path());
        seed(&mut s, &source, 2);
        let cancel = SearchCancellation::default();
        let first = s.process(&source, config(), &cancel, |_| {}).unwrap();
        let mut lower = config();
        lower.threshold = 0.4;
        lower.global_nms = 0.4;
        let next = s.process(&source, lower, &cancel, |_| {}).unwrap();
        assert_eq!(next.faces.len(), 2);
        assert_eq!(first.faces[0].aligned_path, next.faces[0].aligned_path);
        assert_eq!(s.embedding_for(&next.faces[0]).unwrap()[0], 1.);
        assert_eq!(s.embedding_for(&next.faces[1]).unwrap()[1], 1.);
        let stats = s.cache_status().unwrap().unwrap();
        assert_eq!(stats.counters.yunet_inferences, 0);
        assert_eq!(stats.counters.sface_inferences, 0);
        assert_eq!(stats.counters.candidate_hits, 2);
    }

    #[test]
    fn zero_face_strict_scan_and_changed_image_are_not_conflated() {
        let tmp = tempfile::tempdir().unwrap();
        let source = setup(tmp.path());
        let mut s = session(tmp.path());
        seed(&mut s, &source, 0);
        let cancel = SearchCancellation::default();
        assert!(
            s.process(&source, config(), &cancel, |_| {})
                .unwrap()
                .faces
                .is_empty()
        );
        drop(s);
        let mut s = session(tmp.path());
        s.set_strict_verification(true).unwrap();
        assert!(
            s.process(&source, config(), &cancel, |_| {})
                .unwrap()
                .faces
                .is_empty()
        );
        assert_eq!(
            s.cache_status().unwrap().unwrap().counters.processed_hits,
            1
        );
        image::RgbImage::new(128, 128).save(&source).unwrap();
        // New content must miss and try the intentionally invalid ONNX model.
        assert!(s.process(&source, config(), &cancel, |_| {}).is_err());
    }

    #[test]
    fn model_replacement_invalidates_only_dependent_cache() {
        let tmp = tempfile::tempdir().unwrap();
        let source = setup(tmp.path());
        let mut s = session(tmp.path());
        seed(&mut s, &source, 1);
        let cancel = SearchCancellation::default();
        let first = s.process(&source, config(), &cancel, |_| {}).unwrap();
        assert!(s.embedding_for(&first.faces[0]).is_ok());
        std::fs::write(
            s.model_directory
                .join("face_recognition_sface_2021dec.onnx"),
            b"changed SFace model with different length",
        )
        .unwrap();
        assert!(s.process(&source, config(), &cancel, |_| {}).is_ok());
        assert!(s.embedding_for(&first.faces[0]).is_err());
        std::fs::write(
            s.model_directory.join("face_detection_yunet_2026may.onnx"),
            b"changed YuNet model with different length",
        )
        .unwrap();
        assert!(s.process(&source, config(), &cancel, |_| {}).is_err());
    }

    #[test]
    fn library_rejects_mixed_sface_models_and_does_not_index_its_own_artifacts() {
        let tmp = tempfile::tempdir().unwrap();
        let source = setup(tmp.path());
        let mut s = session(tmp.path());
        seed(&mut s, &source, 1);
        let cancel = SearchCancellation::default();
        let reference = s.process(&source, config(), &cancel, |_| {}).unwrap();
        let grouped = s
            .scan_face_folder(tmp.path(), config(), 0.5, &cancel, |_| {})
            .unwrap();
        let library = s
            .scan_face_library(tmp.path(), config(), &cancel, |_| {})
            .unwrap();
        assert_eq!(library.total_images, 1);
        std::fs::write(
            s.model_directory
                .join("face_recognition_sface_2021dec.onnx"),
            b"new version of fake SFace for model-mixing test",
        )
        .unwrap();
        seed(&mut s, &source, 1);
        let error = s
            .search_face_library(
                &library.scan_id,
                FaceSelection {
                    processing_id: reference.id,
                    face_ids: vec![],
                },
                0.5,
                false,
                &cancel,
            )
            .err()
            .unwrap();
        assert!(error.to_string().contains("SFace"));
        assert!(
            s.regroup_face_folder(&grouped.scan_id, 0.5, vec![], &cancel)
                .is_err()
        );
    }
}

#[cfg(test)]
mod source_tests {
    use super::*;
    #[test]
    fn releasing_a_result_only_removes_generated_crops_never_the_source() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("original.png");
        std::fs::write(&source, b"original bytes").unwrap();
        let mut session =
            FaceSession::new(temp.path().join("models"), temp.path().join("generated")).unwrap();
        let output = session.root.join("result-1");
        std::fs::create_dir_all(output.join("thumbnails")).unwrap();
        std::fs::write(output.join("thumbnails/face.png"), b"crop").unwrap();
        session.results.insert(
            "result-1".into(),
            FaceResult {
                id: "result-1".into(),
                source_path: source.clone(),
                preview_path: source.clone(),
                image_sha256: String::new(),
                width: 1,
                height: 1,
                config: FaceConfig {
                    threshold: 0.6,
                    multiscale: true,
                    max_side: 1280,
                    local_nms: 0.3,
                    global_nms: 0.3,
                },
                faces: vec![],
                elapsed_ms: 0,
            },
        );
        session.release("result-1").unwrap();
        assert!(!output.exists());
        assert_eq!(std::fs::read(&source).unwrap(), b"original bytes");
        drop(session);
        assert_eq!(std::fs::read(source).unwrap(), b"original bytes");
    }
}
