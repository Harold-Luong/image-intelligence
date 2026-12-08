//! Search every library face against selected reference faces (OR semantics).
use super::{
    folder::FolderFace,
    processing::{FaceResult, FaceSelection, FaceSession},
    sface::cosine_similarity,
};
use crate::search_control::SearchCancellation;
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use std::{collections::BTreeMap, path::PathBuf, time::Instant};

#[derive(Clone, Serialize)]
pub struct FaceSearchHit {
    pub face: FolderFace,
    pub query_face_id: String,
    pub score: f32,
}

#[derive(Serialize)]
pub struct FaceSearchImage {
    pub source_path: PathBuf,
    pub preview_path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub score: f32,
    pub hits: Vec<FaceSearchHit>,
}

#[derive(Serialize)]
pub struct FaceSearchResult {
    pub scan_id: String,
    pub query_id: String,
    pub query_face_ids: Vec<String>,
    pub threshold: f32,
    pub exclude_query_image: bool,
    pub images: Vec<FaceSearchImage>,
    pub compared_faces: usize,
    pub elapsed_ms: u128,
}

fn reference_selection(result: &FaceResult, ids: Vec<String>) -> FaceSelection {
    FaceSelection {
        processing_id: result.id.clone(),
        face_ids: if ids.is_empty() {
            result
                .faces
                .iter()
                .filter(|f| !f.excluded && f.error.is_none())
                .map(|f| f.id.clone())
                .collect()
        } else {
            ids
        },
    }
}

fn rank_images(
    faces: &[FolderFace],
    vectors: &[Vec<f32>],
    queries: &[(String, Vec<f32>)],
    threshold: f32,
    excluded_hash: Option<&str>,
    cancel: &SearchCancellation,
) -> Result<(Vec<FaceSearchImage>, usize)> {
    ensure!(
        threshold.is_finite() && (0.0..=1.0).contains(&threshold),
        "Mức giống nhau phải từ 0 đến 1"
    );
    ensure!(
        !queries.is_empty() && queries.len() <= 100,
        "Ảnh mẫu cần có từ 1 đến 100 mặt hợp lệ"
    );
    ensure!(
        faces.len() == vectors.len(),
        "Dữ liệu thư viện không đầy đủ; hãy quét lại"
    );
    // Validate query vectors even for an empty library.
    for (_, vector) in queries {
        cosine_similarity(vector, vector)?;
    }
    let mut images: BTreeMap<PathBuf, FaceSearchImage> = BTreeMap::new();
    let mut compared = 0;
    for (face, vector) in faces.iter().zip(vectors) {
        cancel.check()?;
        if excluded_hash == Some(face.image_sha256.as_str()) {
            continue;
        }
        compared += 1;
        let mut best: Option<(&str, f32)> = None;
        for (id, query) in queries {
            let score = cosine_similarity(query, vector)?;
            if best.is_none_or(|(_, value)| score > value) {
                best = Some((id, score));
            }
        }
        let (query_face_id, score) = best.unwrap();
        if score < threshold {
            continue;
        }
        let image = images
            .entry(face.source_path.clone())
            .or_insert_with(|| FaceSearchImage {
                source_path: face.source_path.clone(),
                preview_path: face.preview_path.clone(),
                width: face.width,
                height: face.height,
                score,
                hits: Vec::new(),
            });
        image.score = image.score.max(score);
        image.hits.push(FaceSearchHit {
            face: face.clone(),
            query_face_id: query_face_id.into(),
            score,
        });
    }
    let mut images: Vec<_> = images.into_values().collect();
    for image in &mut images {
        image.hits.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| a.face.id.cmp(&b.face.id))
        });
    }
    images.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.source_path.cmp(&b.source_path))
    });
    cancel.check()?;
    Ok((images, compared))
}

impl FaceSession {
    pub fn search_face_library(
        &mut self,
        scan_id: &str,
        query: FaceSelection,
        threshold: f32,
        exclude_query_image: bool,
        cancel: &SearchCancellation,
    ) -> Result<FaceSearchResult> {
        let start = Instant::now();
        cancel.check()?;
        ensure!(
            threshold.is_finite() && (0.0..=1.0).contains(&threshold),
            "Mức giống nhau phải từ 0 đến 1"
        );
        let library = self
            .library
            .as_ref()
            .context("Chưa quét thư viện khuôn mặt")?;
        ensure!(
            library.result.scan_id == scan_id,
            "Thư viện đã thay đổi; hãy tải lại kết quả quét"
        );
        let reference = self
            .results
            .get(&query.processing_id)
            .context("Ảnh mẫu đã hết hiệu lực; hãy tìm mặt lại")?;
        let query_hash = reference.image_sha256.clone();
        let selection = reference_selection(reference, query.face_ids);
        let selected = self.selected(&selection)?;
        self.prepare_embeddings(&selected, cancel)?;
        let queries: Vec<_> = selected
            .iter()
            .map(|f| (f.id.clone(), self.embeddings[&f.id].clone()))
            .collect();
        let library = self.library.as_ref().unwrap();
        ensure!(
            library.vectors.is_empty() || library.embedding_model_key == self.recognizer_key,
            "Mô hình SFace đã thay đổi; hãy cập nhật thư viện"
        );
        let (images, compared_faces) = rank_images(
            &library.result.faces,
            &library.vectors,
            &queries,
            threshold,
            exclude_query_image.then_some(query_hash.as_str()),
            cancel,
        )?;
        Ok(FaceSearchResult {
            scan_id: scan_id.into(),
            query_id: selection.processing_id,
            query_face_ids: selection.face_ids,
            threshold,
            exclude_query_image,
            images,
            compared_faces,
            elapsed_ms: start.elapsed().as_millis(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::processing::{FaceConfig, ProcessedFace};
    use super::*;
    fn vector(x: f32, y: f32) -> Vec<f32> {
        let mut v = vec![0.; 128];
        v[0] = x;
        v[1] = y;
        v
    }
    fn face(id: &str, path: &str) -> FolderFace {
        FolderFace {
            id: id.into(),
            source_path: path.into(),
            image_sha256: path.into(),
            preview_path: PathBuf::new(),
            width: 100,
            height: 100,
            face_index: 1,
            confidence: 0.9,
            bbox: [0., 0., 10., 10.],
            thumbnail_path: PathBuf::new(),
            aligned_path: PathBuf::new(),
        }
    }
    #[test]
    fn any_reference_matches_and_each_image_appears_once_ranked_by_best_face() {
        let faces = vec![
            face("a", "both.png"),
            face("b", "both.png"),
            face("c", "b.png"),
            face("d", "weak.png"),
        ];
        let vectors = vec![
            vector(1., 0.),
            vector(0., 1.),
            vector(0., 1.),
            vector(0.8, 0.6),
        ];
        let queries = vec![("X".into(), vector(1., 0.)), ("Y".into(), vector(0., 1.))];
        let (all, n) = rank_images(
            &faces,
            &vectors,
            &queries,
            0.8,
            None,
            &SearchCancellation::default(),
        )
        .unwrap();
        assert_eq!(n, 4);
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].source_path, PathBuf::from("b.png"));
        assert_eq!(all[1].hits.len(), 2);
        assert_eq!(all[2].score, 0.8);
        assert_eq!(all[0].hits[0].query_face_id, "Y");
        let (one, _) = rank_images(
            &faces,
            &vectors,
            &queries[..1],
            0.81,
            None,
            &SearchCancellation::default(),
        )
        .unwrap();
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].hits.len(), 1);
    }
    #[test]
    fn threshold_is_inclusive_and_query_copies_can_be_excluded() {
        let faces = vec![face("a", "copy.png")];
        let vectors = vec![vector(0.8, 0.6)];
        let queries = vec![("X".into(), vector(1., 0.))];
        assert_eq!(
            rank_images(
                &faces,
                &vectors,
                &queries,
                0.8,
                None,
                &SearchCancellation::default()
            )
            .unwrap()
            .0
            .len(),
            1
        );
        assert!(
            rank_images(
                &faces,
                &vectors,
                &queries,
                0.81,
                None,
                &SearchCancellation::default()
            )
            .unwrap()
            .0
            .is_empty()
        );
        let (images, n) = rank_images(
            &faces,
            &vectors,
            &queries,
            0.,
            Some("copy.png"),
            &SearchCancellation::default(),
        )
        .unwrap();
        assert!(images.is_empty());
        assert_eq!(n, 0);
    }
    #[test]
    fn invalid_input_and_cancellation_are_errors() {
        let queries = vec![("X".into(), vector(1., 0.))];
        let cancel = SearchCancellation::default();
        assert!(rank_images(&[], &[], &queries, f32::NAN, None, &cancel).is_err());
        assert!(rank_images(&[], &[], &[], 0., None, &cancel).is_err());
        assert!(rank_images(&[face("a", "a")], &[], &queries, 0., None, &cancel).is_err());
        assert!(
            rank_images(
                &[],
                &[],
                &[("bad".into(), vec![0.; 128])],
                0.,
                None,
                &cancel
            )
            .is_err()
        );
        cancel.cancel();
        assert!(rank_images(&[], &[], &queries, 0., None, &cancel).is_err());
    }
    #[test]
    fn empty_selection_uses_all_eligible_faces_explicit_selection_is_preserved() {
        let mut result = FaceResult {
            id: "query".into(),
            source_path: PathBuf::new(),
            image_sha256: String::new(),
            preview_path: PathBuf::new(),
            width: 100,
            height: 100,
            config: FaceConfig {
                threshold: 0.6,
                multiscale: true,
                max_side: 1280,
                local_nms: 0.3,
                global_nms: 0.3,
            },
            faces: vec![],
            elapsed_ms: 0,
        };
        for i in 0..4 {
            result.faces.push(ProcessedFace {
                id: format!("q{i}"),
                index: i,
                confidence: 0.9,
                bbox: [0.; 4],
                landmarks: [[0.; 2]; 5],
                aligned_path: None,
                thumbnail_path: None,
                embedding_ready: false,
                excluded: i == 2,
                error: (i == 3).then(|| "bad crop".into()),
            });
        }
        assert_eq!(
            reference_selection(&result, vec![]).face_ids,
            vec!["q0", "q1"]
        );
        assert_eq!(
            reference_selection(&result, vec!["q1".into()]).face_ids,
            vec!["q1"]
        );
        // Explicit invalid IDs remain explicit, so FaceSession::selected rejects them instead of broadening scope.
        assert_eq!(
            reference_selection(&result, vec!["unknown".into()]).face_ids,
            vec!["unknown"]
        );
    }
}
