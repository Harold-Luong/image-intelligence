
use crate::{DinoV2, cosine_similarity};

use crate::embedding_cache::{
    EmbeddingCache,
    sha256_file,
};

use anyhow::{Result, ensure};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::Instant;
use walkdir::WalkDir;

// ==================================================
// DATA STRUCTURES
// ==================================================

#[derive(Clone, Serialize)]
pub struct ScanProgress {
    pub phase: String,
    pub processed: usize,
    pub total: usize,
    pub failed: usize,
}

#[derive(Serialize)]
pub struct ImageResult {
    pub path: String,
    pub similarity: f32,
}

#[derive(Serialize)]
pub struct ImageGroup {
    pub id: usize,
    pub representative: String,
    pub average_similarity: Option<f32>,
    pub minimum_similarity: Option<f32>,
    pub similarity_matrix: Option<Vec<Vec<f32>>>,
    pub images: Vec<ImageResult>,
}

#[derive(Serialize)]
pub struct ScanResult {
    pub total: usize,
    pub processed: usize,
    pub failed: usize,

    pub cache_hits: usize,
    pub inferred: usize,

    pub elapsed_ms: u64,
    pub threshold: f32,

    pub groups: Vec<ImageGroup>,
    pub errors: Vec<String>,
}

struct ImageFeature {
    path: PathBuf,
    embedding: Vec<f32>,
}

// ==================================================
// IN-MEMORY EMBEDDING SNAPSHOT
// ==================================================

pub struct ScanSnapshot {
    features: Vec<ImageFeature>,
    total: usize,
    failed: usize,
    errors: Vec<String>,
    cache_hits: usize,
    inferred: usize,
}

// ==================================================
// FOLDER SCANNER
// ==================================================

pub fn scan_folder(
    directory: &Path,
    model_path: &Path,
    cache_path: &Path,
    threshold: f32,
    mut on_progress: impl FnMut(ScanProgress),
) -> Result<(ScanResult, ScanSnapshot)> {

    ensure!(
        directory.is_dir(),
        "Invalid image directory"
    );

    ensure!(
        (0.0..=1.0).contains(&threshold),
        "Threshold must be between 0 and 1"
    );

    let start = Instant::now();

    let mut paths = Vec::new();
    let mut errors = Vec::new();

    // ==============================================
    // STEP 1: DISCOVER IMAGES
    // ==============================================

    for entry in WalkDir::new(directory)
        .follow_links(false)
    {
        let entry = match entry {
            Ok(entry) => entry,

            Err(error) => {
                errors.push(error.to_string());
                continue;
            }
        };

        if !entry.file_type().is_file() {
            continue;
        }

        let extension = entry
            .path()
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("")
            .to_lowercase();

        if matches!(
            extension.as_str(),
            "jpg"
                | "jpeg"
                | "png"
                | "webp"
                | "bmp"
                | "tiff"
                | "tif"
        ) {
            paths.push(entry.into_path());
        }

        // Temporary limit before HNSW integration.
        ensure!(
            paths.len() <= 500,
            "Initial UI version supports up to 500 images"
        );
    }

    paths.sort();

    ensure!(
        !paths.is_empty(),
        "No images found"
    );

    let total = paths.len();

    // ==============================================
    // STEP 2: INITIALIZE CACHE
    // ==============================================

    on_progress(ScanProgress {
        phase: "loading_cache".into(),
        processed: 0,
        total,
        failed: 0,
    });

    let cache = EmbeddingCache::new(
        cache_path,
        model_path,
    )?;

    // Only initialize DINOv2 on a cache miss.
    let mut model: Option<DinoV2> = None;

    let mut features = Vec::new();

    let mut failed = 0;
    let mut cache_hits = 0;
    let mut inferred = 0;

    // ==============================================
    // STEP 3: EXTRACT OR REUSE EMBEDDINGS
    // ==============================================

    for (index, path) in paths.iter().enumerate() {

        let outcome = match sha256_file(path) {

            Err(error) => Err(error),

            Ok(hash) => {

                match cache.get(&hash)? {

                    // CACHE HIT
                    Some(embedding) => {
                        Ok((embedding, true))
                    }

                    // CACHE MISS
                    None => {

                        if model.is_none() {

                            on_progress(ScanProgress {
                                phase: "loading_model".into(),
                                processed: index,
                                total,
                                failed,
                            });

                            model = Some(
                                DinoV2::new(model_path)?
                            );
                        }

                        let active_model = model
                            .as_mut()
                            .ok_or_else(|| {
                                anyhow::anyhow!(
                                    "Model not initialized"
                                )
                            })?;

                        active_model
                            .embed(path)
                            .and_then(|embedding| {

                                // Verify that the file did
                                // not change during inference.
                                ensure!(
                                    sha256_file(path)? == hash,
                                    "Image changed during inference"
                                );

                                cache.put(
                                    &hash,
                                    &embedding,
                                )?;

                                Ok((embedding, false))
                            })
                    }
                }
            }
        };

        match outcome {

            Ok((embedding, cached)) => {

                if cached {
                    cache_hits += 1;
                } else {
                    inferred += 1;
                }

                features.push(ImageFeature {
                    path: path.clone(),
                    embedding,
                });
            }

            Err(error) => {

                failed += 1;

                errors.push(format!(
                    "{}: {}",
                    path.display(),
                    error
                ));
            }
        }

        on_progress(ScanProgress {
            phase: "inference".into(),
            processed: index + 1,
            total,
            failed,
        });
    }

    ensure!(
        !features.is_empty(),
        "No valid images could be processed"
    );

    // ==============================================
    // STEP 4: CREATE SNAPSHOT
    // ==============================================

    on_progress(ScanProgress {
        phase: "clustering".into(),
        processed: total,
        total,
        failed,
    });

    let snapshot = ScanSnapshot {
        features,
        total,
        failed,
        errors,
        cache_hits,
        inferred,
    };

    // ==============================================
    // STEP 5: INITIAL CLUSTERING
    // ==============================================

    let mut result =
        snapshot.recluster(threshold)?;

    result.elapsed_ms =
        start.elapsed().as_millis() as u64;

    Ok((result, snapshot))
}

// ==================================================
// RE-CLUSTERING ENGINE
// ==================================================

impl ScanSnapshot {

    pub fn recluster(
        &self,
        threshold: f32,
    ) -> Result<ScanResult> {

        ensure!(
            (0.0..=1.0).contains(&threshold),
            "Invalid threshold"
        );

        let start = Instant::now();

        let features = &self.features;

        // ==========================================
        // STEP 1: GROUP SIMILAR IMAGES
        // ==========================================

        let mut clusters: Vec<Vec<usize>> =
            Vec::new();

        for i in 0..features.len() {

            let mut best_group: Option<usize> =
                None;

            let mut best_score = -1.0_f32;

            for (group_id, members) in
                clusters.iter().enumerate()
            {

                // Every new image must satisfy the
                // threshold against all group members.

                let minimum_score = members
                    .iter()
                    .map(|&j| {

                        cosine_similarity(
                            &features[i].embedding,
                            &features[j].embedding,
                        )
                        .clamp(-1.0, 1.0)

                    })
                    .fold(1.0_f32, f32::min);

                if minimum_score >= threshold
                    && minimum_score > best_score
                {
                    best_group = Some(group_id);

                    best_score = minimum_score;
                }
            }

            match best_group {

                Some(group_id) => {
                    clusters[group_id].push(i);
                }

                None => {
                    clusters.push(vec![i]);
                }
            }
        }

        // ==========================================
        // STEP 2: BUILD GROUP RESULTS
        // ==========================================

        let mut groups = Vec::new();

        for members in &clusters {

            let representative = members[0];

            let size = members.len();

            let mut images = Vec::new();

            let mut total_score = 0.0_f64;
            let mut minimum_score = 1.0_f32;
            let mut pair_count = 0_usize;

            // Avoid large similarity matrices.
            let mut matrix = if size <= 30 {
                Some(
                    vec![
                        vec![1.0_f32; size];
                        size
                    ]
                )
            } else {
                None
            };

            // ======================================
            // STEP 3: PAIRWISE GROUP SIMILARITY
            // ======================================

            for i in 0..size {

                for j in (i + 1)..size {

                    let score = cosine_similarity(
                        &features[members[i]].embedding,
                        &features[members[j]].embedding,
                    )
                    .clamp(-1.0, 1.0);

                    total_score += score as f64;

                    minimum_score =
                        minimum_score.min(score);

                    pair_count += 1;

                    if let Some(ref mut values) =
                        matrix
                    {
                        values[i][j] = score;
                        values[j][i] = score;
                    }
                }
            }

            // ======================================
            // STEP 4: REPRESENTATIVE SIMILARITY
            // ======================================

            for &image_id in members {

                let similarity =
                    if image_id == representative {

                        1.0

                    } else {

                        cosine_similarity(
                            &features[representative]
                                .embedding,

                            &features[image_id]
                                .embedding,
                        )
                        .clamp(-1.0, 1.0)
                    };

                images.push(ImageResult {

                    path: features[image_id]
                        .path
                        .to_string_lossy()
                        .into_owned(),

                    similarity,
                });
            }

            // ======================================
            // STEP 5: GROUP STATISTICS
            // ======================================

            let average_similarity =
                if pair_count > 0 {

                    Some(
                        (
                            total_score
                            / pair_count as f64
                        ) as f32
                    )

                } else {

                    None
                };

            let minimum_similarity =
                if pair_count > 0 {

                    Some(minimum_score)

                } else {

                    None
                };

            // ======================================
            // STEP 6: CREATE IMAGE GROUP
            // ======================================

            groups.push(ImageGroup {

                id: groups.len() + 1,

                representative:
                    features[representative]
                        .path
                        .to_string_lossy()
                        .into_owned(),

                average_similarity,

                minimum_similarity,

                similarity_matrix: matrix,

                images,
            });
        }

        // ==========================================
        // STEP 7: SORT GROUPS
        // ==========================================

        groups.sort_by(|a, b| {
            b.images.len().cmp(
                &a.images.len()
            )
        });

        // ==========================================
        // STEP 8: RETURN RESULTS
        // ==========================================

        Ok(ScanResult {

            total: self.total,

            processed: features.len(),

            failed: self.failed,

            cache_hits: self.cache_hits,

            inferred: self.inferred,

            elapsed_ms: start
                .elapsed()
                .as_millis() as u64,

            threshold,

            groups,

            errors: self.errors.clone(),
        })
    }
}
