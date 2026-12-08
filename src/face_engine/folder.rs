//! Folder face grouping. Original images are read-only; embeddings/scores live in this session.
use super::{
    processing::{FaceConfig, FaceSession},
    sface::FACE_EMBEDDING_SIZE,
};
use crate::search_control::SearchCancellation;
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    time::Instant,
};
use walkdir::WalkDir;

pub const MAX_FOLDER_IMAGES: usize = 500;
pub const MAX_FOLDER_FACES: usize = 2000;

#[derive(Clone, Serialize)]
pub struct FolderProgress {
    pub phase: String,
    pub processed: usize,
    pub total: usize,
    pub faces: usize,
    pub failed: usize,
    pub current_path: Option<PathBuf>,
}
#[derive(Clone, Serialize)]
pub struct FolderFace {
    pub id: String,
    pub source_path: PathBuf,
    pub image_sha256: String,
    pub preview_path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub face_index: usize,
    pub confidence: f32,
    pub bbox: [f32; 4],
    pub thumbnail_path: PathBuf,
    pub aligned_path: PathBuf,
}
#[derive(Clone, Serialize)]
pub struct FolderIssue {
    pub path: PathBuf,
    pub message: String,
}
#[derive(Clone, Serialize)]
pub struct FaceFolderGroup {
    pub id: usize,
    pub representative_id: String,
    pub face_ids: Vec<String>,
    pub source_images: usize,
    pub average_similarity: Option<f32>,
    pub minimum_similarity: Option<f32>,
}
#[derive(Clone, Serialize)]
pub struct FaceFolderResult {
    pub scan_id: String,
    pub directory: PathBuf,
    pub config: FaceConfig,
    pub threshold: f32,
    pub total_images: usize,
    pub processed_images: usize,
    pub failed_images: usize,
    pub failed_faces: usize,
    pub images_with_faces: usize,
    pub no_face_images: Vec<PathBuf>,
    pub faces: Vec<FolderFace>,
    pub groups: Vec<FaceFolderGroup>,
    pub excluded_ids: Vec<String>,
    pub issues: Vec<FolderIssue>,
    pub scan_elapsed_ms: u128,
    pub grouping_elapsed_ms: u128,
}
pub(super) struct FaceFolderSnapshot {
    pub(super) embedding_model_key: String,
    pub processing_ids: Vec<String>,
    pub(super) result: FaceFolderResult,
    pub(super) vectors: Vec<Vec<f32>>,
    // Symmetric cosine scores; 2,000 faces take at most 16 MB. No inference on regroup.
    scores: Vec<f32>,
}

fn validate_threshold(threshold: f32) -> Result<()> {
    ensure!(
        threshold.is_finite() && (0.0..=1.0).contains(&threshold),
        "Ngưỡng nhóm phải từ 0 đến 1"
    );
    Ok(())
}

fn discover(
    directory: &Path,
    excluded_root: &Path,
    persistent_root: Option<&Path>,
    cancel: &SearchCancellation,
    on_progress: &impl Fn(FolderProgress),
) -> Result<(Vec<PathBuf>, Vec<FolderIssue>)> {
    let mut paths = Vec::new();
    let mut issues = Vec::new();
    for entry in WalkDir::new(directory)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            !e.path().starts_with(excluded_root)
                && !persistent_root.is_some_and(|root| e.path().starts_with(root))
        })
    {
        cancel.check()?;
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                issues.push(FolderIssue {
                    path: e.path().unwrap_or(directory).into(),
                    message: e.to_string(),
                });
                continue;
            }
        };
        if !entry.file_type().is_file() {
            continue;
        }
        let extension = entry
            .path()
            .extension()
            .and_then(|v| v.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !["jpg", "jpeg", "png", "webp", "bmp", "tif", "tiff"].contains(&extension.as_str()) {
            continue;
        }
        paths.push(entry.into_path());
        ensure!(
            paths.len() <= MAX_FOLDER_IMAGES,
            "Thư mục có hơn {MAX_FOLDER_IMAGES} ảnh. Hãy chọn thư mục con; lượt này chưa phân tích ảnh nào."
        );
        on_progress(FolderProgress {
            phase: "discovering".into(),
            processed: 0,
            total: paths.len(),
            faces: 0,
            failed: 0,
            current_path: None,
        });
    }
    paths.sort();
    Ok((paths, issues))
}

fn pair_scores(
    vectors: &[Vec<f32>],
    cancel: &SearchCancellation,
    progress: impl Fn(usize),
) -> Result<Vec<f32>> {
    ensure!(vectors.len() <= MAX_FOLDER_FACES, "Quá nhiều khuôn mặt");
    let mut normalized = Vec::with_capacity(vectors.len());
    for vector in vectors {
        cancel.check()?;
        ensure!(
            vector.len() == FACE_EMBEDDING_SIZE && vector.iter().all(|v| v.is_finite()),
            "Embedding khuôn mặt không hợp lệ"
        );
        let norm = vector.iter().map(|v| v * v).sum::<f32>().sqrt();
        ensure!(
            norm.is_finite() && norm > 0.0,
            "Embedding có norm không hợp lệ"
        );
        normalized.push(vector.iter().map(|v| v / norm).collect::<Vec<_>>());
    }
    let n = normalized.len();
    let mut scores = vec![0.0; n * n];
    for i in 0..n {
        cancel.check()?;
        scores[i * n + i] = 1.0;
        for j in 0..i {
            let score = normalized[i]
                .iter()
                .zip(&normalized[j])
                .map(|(a, b)| a * b)
                .sum::<f32>()
                .clamp(-1.0, 1.0);
            scores[i * n + j] = score;
            scores[j * n + i] = score;
        }
        if i % 20 == 0 || i + 1 == n {
            progress(i + 1);
        }
    }
    Ok(scores)
}

/// Deterministic greedy complete-link grouping: every pair in a group reaches the threshold.
/// This deliberately avoids A-B-C connected-component chaining and makes no identity assignment.
fn group_faces(
    faces: &[FolderFace],
    scores: &[f32],
    threshold: f32,
    excluded: &[String],
    cancel: &SearchCancellation,
) -> Result<Vec<FaceFolderGroup>> {
    validate_threshold(threshold)?;
    let n = faces.len();
    ensure!(scores.len() == n * n, "Dữ liệu so sánh không đầy đủ");
    let excluded: HashSet<&str> = excluded.iter().map(String::as_str).collect();
    ensure!(
        excluded.iter().all(|id| faces.iter().any(|f| f.id == *id)),
        "Khuôn mặt loại trừ không thuộc lần quét hiện tại"
    );
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for i in 0..n {
        cancel.check()?;
        if excluded.contains(faces[i].id.as_str()) {
            continue;
        }
        let mut best: Option<(usize, f32)> = None;
        for (g, members) in groups.iter().enumerate() {
            let minimum = members
                .iter()
                .map(|j| scores[i * n + j])
                .fold(1.0_f32, f32::min);
            if minimum >= threshold && best.is_none_or(|(_, score)| minimum > score) {
                best = Some((g, minimum));
            }
        }
        if let Some((g, _)) = best {
            groups[g].push(i);
        } else {
            groups.push(vec![i]);
        }
    }
    let mut result = Vec::new();
    for members in groups {
        cancel.check()?;
        let mut sum = 0.0_f64;
        let mut minimum = 1.0_f32;
        let mut totals = vec![0.0_f64; members.len()];
        for (a, &i) in members.iter().enumerate() {
            cancel.check()?;
            for (b, &j) in members[..a].iter().enumerate() {
                let score = scores[i * n + j];
                sum += f64::from(score);
                minimum = minimum.min(score);
                totals[a] += f64::from(score);
                totals[b] += f64::from(score);
            }
        }
        let count = members.len() * members.len().saturating_sub(1) / 2;
        let representative = (0..members.len())
            .max_by(|a, b| totals[*a].total_cmp(&totals[*b]).then_with(|| b.cmp(a)))
            .unwrap();
        let sources: HashSet<_> = members.iter().map(|i| &faces[*i].source_path).collect();
        result.push(FaceFolderGroup {
            id: 0,
            representative_id: faces[members[representative]].id.clone(),
            face_ids: members.iter().map(|i| faces[*i].id.clone()).collect(),
            source_images: sources.len(),
            average_similarity: (count > 0).then(|| (sum / count as f64) as f32),
            minimum_similarity: (count > 0).then_some(minimum),
        });
    }
    result.sort_by(|a, b| {
        b.source_images
            .cmp(&a.source_images)
            .then_with(|| b.face_ids.len().cmp(&a.face_ids.len()))
            .then_with(|| a.face_ids[0].cmp(&b.face_ids[0]))
    });
    for (i, group) in result.iter_mut().enumerate() {
        group.id = i + 1;
    }
    Ok(result)
}

impl FaceSession {
    pub fn scan_face_folder(
        &mut self,
        directory: &Path,
        config: FaceConfig,
        threshold: f32,
        cancel: &SearchCancellation,
        on_progress: impl Fn(FolderProgress),
    ) -> Result<FaceFolderResult> {
        self.scan_faces(
            directory,
            None,
            config,
            threshold,
            false,
            cancel,
            on_progress,
        )
    }

    /// A separate snapshot for reference searches; no all-pairs grouping cost.
    pub fn scan_face_library(
        &mut self,
        directory: &Path,
        config: FaceConfig,
        cancel: &SearchCancellation,
        on_progress: impl Fn(FolderProgress),
    ) -> Result<FaceFolderResult> {
        self.scan_faces(directory, None, config, 0.5, true, cancel, on_progress)
    }

    /// Use durable membership instead of walking the folder again. Startup can forbid inference.
    pub fn scan_indexed_paths(
        &mut self,
        directory: &Path,
        paths: Vec<PathBuf>,
        config: FaceConfig,
        grouping_threshold: Option<f32>,
        cache_only: bool,
        cancel: &SearchCancellation,
        on_progress: impl Fn(FolderProgress),
    ) -> Result<FaceFolderResult> {
        let previous = self.inference_allowed;
        self.inference_allowed = !cache_only;
        let outcome = self.scan_faces(
            directory,
            Some(paths),
            config,
            grouping_threshold.unwrap_or(0.5),
            grouping_threshold.is_none(),
            cancel,
            on_progress,
        );
        self.inference_allowed = previous;
        outcome
    }

    fn scan_faces(
        &mut self,
        directory: &Path,
        indexed_paths: Option<Vec<PathBuf>>,
        config: FaceConfig,
        threshold: f32,
        library: bool,
        cancel: &SearchCancellation,
        on_progress: impl Fn(FolderProgress),
    ) -> Result<FaceFolderResult> {
        let start = Instant::now();
        config.validate()?;
        validate_threshold(threshold)?;
        cancel.check()?;
        let directory = directory
            .canonicalize()
            .context("Không tìm thấy thư mục ảnh")?;
        ensure!(directory.is_dir(), "Đường dẫn phải là thư mục");
        let (paths, issues) = if let Some(paths) = indexed_paths {
            ensure!(
                paths.len() <= MAX_FOLDER_IMAGES,
                "Tính năng này chỉ hỗ trợ 500 ảnh"
            );
            ensure!(
                paths.iter().all(|p| p.starts_with(&directory)),
                "Ảnh nằm ngoài thư viện"
            );
            (paths, Vec::new())
        } else {
            discover(
                &directory,
                &self.root,
                self.cache.as_ref().map(|c| c.root.as_path()),
                cancel,
                &on_progress,
            )?
        };
        self.sequence += 1;
        let mut result = FaceFolderResult {
            scan_id: format!("folder-{}", self.sequence),
            directory,
            config: config.clone(),
            threshold,
            total_images: paths.len(),
            processed_images: 0,
            failed_images: 0,
            failed_faces: 0,
            images_with_faces: 0,
            no_face_images: Vec::new(),
            faces: Vec::new(),
            groups: Vec::new(),
            excluded_ids: Vec::new(),
            issues,
            scan_elapsed_ms: 0,
            grouping_elapsed_ms: 0,
        };
        let mut processing_ids = Vec::new();
        let mut embedding_model_key = String::new();
        let outcome = (|| -> Result<(Vec<f32>, Vec<Vec<f32>>)> {
            let mut vectors = Vec::new();
            for (index, path) in paths.iter().enumerate() {
                cancel.check()?;
                on_progress(FolderProgress {
                    phase: "processing".into(),
                    processed: index,
                    total: paths.len(),
                    faces: result.faces.len(),
                    failed: result.failed_images,
                    current_path: Some(path.clone()),
                });
                let image_result = match self.process_image(path, config.clone(), cancel, |_| {}) {
                    Ok(image) => image,
                    Err(e) => {
                        cancel.check()?;
                        result.failed_images += 1;
                        result.issues.push(FolderIssue {
                            path: path.clone(),
                            message: format!("{e:#}"),
                        });
                        continue;
                    }
                };
                processing_ids.push(image_result.id.clone());
                result.processed_images += 1;
                if image_result.faces.is_empty() {
                    result.no_face_images.push(path.clone());
                } else {
                    result.images_with_faces += 1;
                }
                for face in image_result.faces {
                    cancel.check()?;
                    if face.excluded && face.error.is_none() {
                        continue;
                    }
                    let embedded = (|| -> Result<(PathBuf, PathBuf, Vec<f32>)> {
                        ensure!(
                            face.error.is_none(),
                            "{}",
                            face.error.as_deref().unwrap_or("Lỗi căn chỉnh")
                        );
                        let aligned = face.aligned_path.as_ref().context("Thiếu ảnh căn chỉnh")?;
                        let thumbnail = face.thumbnail_path.as_ref().context("Thiếu thumbnail")?;
                        let vector = self.embedding_for(&face)?;
                        if embedding_model_key.is_empty() {
                            embedding_model_key = self.recognizer_key.clone();
                        }
                        ensure!(
                            embedding_model_key == self.recognizer_key,
                            "SFace changed during scan; retry"
                        );
                        Ok((aligned.clone(), thumbnail.clone(), vector))
                    })();
                    match embedded {
                        Ok((aligned_path, thumbnail_path, vector)) => {
                            ensure!(
                                result.faces.len() < MAX_FOLDER_FACES,
                                "Có hơn {MAX_FOLDER_FACES} khuôn mặt. Hãy chọn thư mục con hoặc tăng ngưỡng phát hiện."
                            );
                            result.faces.push(FolderFace {
                                id: face.id,
                                source_path: image_result.source_path.clone(),
                                image_sha256: image_result.image_sha256.clone(),
                                preview_path: image_result.preview_path.clone(),
                                width: image_result.width,
                                height: image_result.height,
                                face_index: face.index,
                                confidence: face.confidence,
                                bbox: face.bbox,
                                thumbnail_path,
                                aligned_path,
                            });
                            vectors.push(vector);
                        }
                        Err(e) => {
                            result.failed_faces += 1;
                            result.issues.push(FolderIssue {
                                path: path.clone(),
                                message: format!("Khuôn mặt #{}: {e:#}", face.index),
                            });
                        }
                    }
                }
            }
            let n = vectors.len();
            if n > 0 {
                ensure!(
                    self.embedding_model_key()? == embedding_model_key,
                    "SFace changed during scan; retry"
                );
            }
            if library {
                cancel.check()?;
                result.scan_elapsed_ms = start.elapsed().as_millis();
                return Ok((Vec::new(), vectors));
            }
            on_progress(FolderProgress {
                phase: "similarity".into(),
                processed: 0,
                total: n,
                faces: n,
                failed: result.failed_images,
                current_path: None,
            });
            let scores = pair_scores(&vectors, cancel, |processed| {
                on_progress(FolderProgress {
                    phase: "similarity".into(),
                    processed,
                    total: n,
                    faces: n,
                    failed: result.failed_images,
                    current_path: None,
                })
            })?;
            // Scores are enough to regroup; don't retain decoded source images or embedding arrays.
            drop(vectors);
            on_progress(FolderProgress {
                phase: "grouping".into(),
                processed: n,
                total: n,
                faces: n,
                failed: result.failed_images,
                current_path: None,
            });
            let grouping_start = Instant::now();
            result.groups = group_faces(&result.faces, &scores, threshold, &[], cancel)?;
            result.grouping_elapsed_ms = grouping_start.elapsed().as_millis();
            result.scan_elapsed_ms = start.elapsed().as_millis();
            cancel.check()?;
            Ok((scores, Vec::new()))
        })();
        let (scores, vectors) = match outcome {
            Ok(scores) => scores,
            Err(error) => {
                for id in &processing_ids {
                    let _ = self.remove_folder(id);
                }
                return Err(error);
            }
        };
        // Only replace the last successful snapshot after the complete scan and grouping succeeds.
        let previous = if library {
            self.library.take()
        } else {
            self.folder.take()
        };
        if let Some(previous) = previous {
            for id in previous.processing_ids {
                if let Err(e) = self.remove_folder(&id) {
                    result.issues.push(FolderIssue {
                        path: self.root.clone(),
                        message: format!("Chưa dọn được ảnh xem trước cũ: {e}"),
                    });
                }
            }
        }
        let snapshot = Some(FaceFolderSnapshot {
            embedding_model_key,
            processing_ids,
            result: result.clone(),
            scores,
            vectors,
        });
        if library {
            self.library = snapshot;
        } else {
            self.folder = snapshot;
        }
        Ok(result)
    }

    pub fn regroup_face_folder(
        &mut self,
        scan_id: &str,
        threshold: f32,
        excluded_ids: Vec<String>,
        cancel: &SearchCancellation,
    ) -> Result<FaceFolderResult> {
        if self
            .folder
            .as_ref()
            .is_some_and(|s| !s.result.faces.is_empty())
        {
            let current = self.embedding_model_key()?;
            ensure!(
                self.folder.as_ref().unwrap().embedding_model_key == current,
                "Mô hình SFace đã thay đổi; hãy cập nhật thư viện"
            );
        }
        let snapshot = self
            .folder
            .as_mut()
            .context("Chưa có dữ liệu khuôn mặt của thư mục")?;
        ensure!(
            snapshot.result.scan_id == scan_id,
            "Lần quét đã thay đổi. Hãy tải lại kết quả."
        );
        let start = Instant::now();
        let groups = group_faces(
            &snapshot.result.faces,
            &snapshot.scores,
            threshold,
            &excluded_ids,
            cancel,
        )?;
        cancel.check()?;
        snapshot.result.groups = groups;
        snapshot.result.threshold = threshold;
        snapshot.result.excluded_ids = excluded_ids;
        snapshot.result.grouping_elapsed_ms = start.elapsed().as_millis();
        Ok(snapshot.result.clone())
    }

    pub fn face_folder_snapshot(&self) -> Option<FaceFolderResult> {
        self.folder.as_ref().map(|v| v.result.clone())
    }

    pub fn face_library_snapshot(&self) -> Option<FaceFolderResult> {
        self.library.as_ref().map(|v| v.result.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_library_and_grouping_snapshots_are_independent_and_failures_preserve_them() {
        let temp = tempfile::tempdir().unwrap();
        let directory = temp.path().join("images");
        std::fs::create_dir(&directory).unwrap();
        let mut session = FaceSession::new(
            temp.path().join("no-models-needed"),
            temp.path().join("generated"),
        )
        .unwrap();
        let config = FaceConfig {
            threshold: 0.6,
            multiscale: true,
            max_side: 1280,
            local_nms: 0.3,
            global_nms: 0.3,
        };
        let cancel = SearchCancellation::default();
        let grouped = session
            .scan_face_folder(&directory, config.clone(), 0.5, &cancel, |_| {})
            .unwrap();
        let indexed = session
            .scan_face_library(&directory, config.clone(), &cancel, |_| {})
            .unwrap();
        assert_ne!(grouped.scan_id, indexed.scan_id);
        assert_eq!(
            session.face_folder_snapshot().unwrap().scan_id,
            grouped.scan_id
        );
        assert!(
            session
                .scan_face_library(
                    &temp.path().join("missing"),
                    config.clone(),
                    &cancel,
                    |_| {}
                )
                .is_err()
        );
        cancel.cancel();
        assert!(
            session
                .scan_face_library(&directory, config, &cancel, |_| {})
                .is_err()
        );
        assert_eq!(
            session.face_library_snapshot().unwrap().scan_id,
            indexed.scan_id
        );
        assert_eq!(
            session.face_folder_snapshot().unwrap().scan_id,
            grouped.scan_id
        );
    }
    fn faces(n: usize) -> Vec<FolderFace> {
        (0..n)
            .map(|i| FolderFace {
                id: format!("face-{i}"),
                source_path: format!("image-{i}.png").into(),
                image_sha256: String::new(),
                preview_path: PathBuf::new(),
                width: 100,
                height: 100,
                face_index: 1,
                confidence: 0.9,
                bbox: [0., 0., 10., 10.],
                thumbnail_path: PathBuf::new(),
                aligned_path: PathBuf::new(),
            })
            .collect()
    }
    #[test]
    fn does_not_chain_similar_faces_through_an_intermediate_face() {
        let input = faces(3);
        let scores = [1., 0.8, 0.4, 0.8, 1., 0.8, 0.4, 0.8, 1.];
        let groups =
            group_faces(&input, &scores, 0.7, &[], &SearchCancellation::default()).unwrap();
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].face_ids, vec!["face-0", "face-1"]);
        assert_eq!(groups[0].minimum_similarity, Some(0.8));
        assert_eq!(groups[1].average_similarity, None);
    }
    #[test]
    fn threshold_is_inclusive_and_regrouping_reuses_scores() {
        let input = faces(2);
        let scores = [1., 0.7, 0.7, 1.];
        assert_eq!(
            group_faces(&input, &scores, 0.7, &[], &SearchCancellation::default())
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            group_faces(&input, &scores, 0.71, &[], &SearchCancellation::default())
                .unwrap()
                .len(),
            2
        );
    }
    #[test]
    fn exclusion_and_restore_do_not_change_original_faces() {
        let input = faces(2);
        let scores = [1., 0.9, 0.9, 1.];
        let result = group_faces(
            &input,
            &scores,
            0.5,
            &["face-0".into()],
            &SearchCancellation::default(),
        )
        .unwrap();
        assert_eq!(result[0].face_ids, vec!["face-1"]);
        assert_eq!(
            group_faces(&input, &scores, 0.5, &[], &SearchCancellation::default()).unwrap()[0]
                .face_ids
                .len(),
            2
        );
        assert!(
            group_faces(
                &input,
                &scores,
                0.5,
                &["unknown".into()],
                &SearchCancellation::default()
            )
            .is_err()
        );
    }
    #[test]
    fn repeated_faces_in_one_image_count_as_one_source() {
        let mut input = faces(2);
        input[1].source_path = input[0].source_path.clone();
        let groups = group_faces(
            &input,
            &[1., 1., 1., 1.],
            0.9,
            &[],
            &SearchCancellation::default(),
        )
        .unwrap();
        assert_eq!(groups[0].source_images, 1);
    }
    #[test]
    fn medoid_is_most_similar_to_the_other_group_members() {
        let groups = group_faces(
            &faces(3),
            &[1., 0.8, 0.6, 0.8, 1., 0.9, 0.6, 0.9, 1.],
            0.5,
            &[],
            &SearchCancellation::default(),
        )
        .unwrap();
        assert_eq!(groups[0].representative_id, "face-1");
        assert_eq!(groups[0].minimum_similarity, Some(0.6));
    }
    #[test]
    fn invalid_vectors_thresholds_and_cancellation_are_rejected() {
        let token = SearchCancellation::default();
        assert!(pair_scores(&[vec![0.; 128]], &token, |_| {}).is_err());
        assert!(group_faces(&faces(1), &[1.], f32::NAN, &[], &token).is_err());
        token.cancel();
        assert!(group_faces(&faces(1), &[1.], 0.5, &[], &token).is_err());
        assert!(pair_scores(&[vec![1.; 128]], &token, |_| {}).is_err());
    }
    #[test]
    fn cosine_scores_keep_negative_values_and_normalize_vectors() {
        let mut a = vec![0.; 128];
        a[0] = 2.;
        let mut b = vec![0.; 128];
        b[0] = -3.;
        assert_eq!(
            pair_scores(&[a, b], &SearchCancellation::default(), |_| {}).unwrap(),
            vec![1., -1., -1., 1.]
        );
    }
    #[test]
    fn folder_discovery_includes_subfolders_but_not_non_images() {
        let temp = tempfile::tempdir().unwrap();
        let nested = temp.path().join("nested");
        std::fs::create_dir(&nested).unwrap();
        std::fs::write(nested.join("face.JPG"), b"fixture").unwrap();
        std::fs::write(temp.path().join("ignore.txt"), b"fixture").unwrap();
        let (paths, issues) = discover(
            temp.path(),
            &temp.path().join("generated"),
            None,
            &SearchCancellation::default(),
            &|_| {},
        )
        .unwrap();
        assert_eq!(paths, vec![nested.join("face.JPG")]);
        assert!(issues.is_empty());
    }
}
