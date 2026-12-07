//! Multiple references share one collection traversal, one extraction session and existing caches.
use crate::{
    cosine_similarity,
    embedding_cache::{EmbeddingCache, sha256_file},
    folder_scan::{ScanProgress, ScanSnapshot},
    image_retrieval::{
        FileStamp, RetrievalHit, RetrievalOptions, RetrievalResponse,
        retrieve_similar_images_cancellable,
    },
    multiscale::{CacheStats, FeatureMemory, ImageView, MultiScaleFeatures},
    multiscale_retrieval::{
        Extraction, checked_candidate, finish_ranking, retrieve_multiscale_cancellable,
    },
    multiscale_similarity::{MultiScaleOptions, ScoringStrategy, compare_features},
    reference_fusion::{
        FusionMode, HybridFusionConfig, SimilarityBreakdown, applied_weights, centroid, fuse,
    },
    search_control::SearchCancellation,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
    time::Instant,
};

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MultiReferenceOptions {
    pub mode: FusionMode,
    pub weights: HybridFusionConfig,
    /// None preserves Standard Global retrieval; Some uses existing multi-scale semantics.
    pub multiscale: Option<MultiScaleOptions>,
}
impl MultiReferenceOptions {
    pub fn validate(&self) -> Result<()> {
        self.weights.normalized()?;
        if let Some(config) = &self.multiscale {
            config.validate()?;
        }
        Ok(())
    }
    fn feature_config(&self) -> MultiScaleOptions {
        self.multiscale.clone().unwrap_or(MultiScaleOptions {
            full_image: false,
            upper_region: false,
            lower_region: false,
            cross_view: false,
            strategy: ScoringStrategy::GlobalOnly,
            weights: [1., 0., 0., 0.],
        })
    }
}

#[derive(Debug, Serialize)]
pub struct ReferenceInfo {
    /// Content hash is stable across path aliases and input reordering.
    pub id: String,
    pub image_path: String,
    pub width: u32,
    pub height: u32,
    pub degraded: bool,
    pub cache_hit: bool,
}
#[derive(Debug, Serialize)]
pub struct RejectedReference {
    pub image_path: String,
    pub reason: String,
}
#[derive(Debug, Serialize)]
pub struct MultiReferenceMetadata {
    pub references: Vec<ReferenceInfo>,
    pub rejected_references: Vec<RejectedReference>,
    pub configuration: MultiReferenceOptions,
    pub applied_weights: Option<[f32; 3]>,
    pub single_reference_compatibility: bool,
    pub centroid_available: bool,
    pub cache: CacheStats,
    pub feature_extraction_ms: u64,
    pub similarity_ms: u64,
    pub sort_ms: u64,
}
#[derive(Debug, Serialize)]
pub struct MultiReferenceResponse {
    #[serde(flatten)]
    pub retrieval: RetrievalResponse,
    pub multi_reference: MultiReferenceMetadata,
    /// Only returned hits carry diagnostics. Keys are canonical result paths.
    pub fusion_details: BTreeMap<String, SimilarityBreakdown>,
}
struct Reference {
    info: ReferenceInfo,
    path: PathBuf,
    stamp: FileStamp,
    features: MultiScaleFeatures,
}
pub fn inspect_reference(input: &Path) -> Result<(PathBuf, u32, u32)> {
    let path = input.canonicalize().context("Không tìm thấy ảnh mẫu")?;
    FileStamp::read(&path)?;
    let extension = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    ensure!(
        matches!(
            extension.as_str(),
            "jpg" | "jpeg" | "png" | "webp" | "bmp" | "tif" | "tiff"
        ),
        "Định dạng ảnh không được hỗ trợ"
    );
    let (width, height) = image::image_dimensions(&path)?;
    Ok((path, width, height))
}
fn check_reference(reference: &Reference) -> Result<()> {
    ensure!(
        reference.stamp == FileStamp::read(&reference.path)?
            && sha256_file(&reference.path)? == reference.info.id,
        "Ảnh mẫu đã thay đổi trong khi tìm: {}. Hãy tìm lại.",
        reference.path.display()
    );
    Ok(())
}
fn progress(
    callback: &mut impl FnMut(ScanProgress),
    phase: &str,
    processed: usize,
    total: usize,
    failed: usize,
) {
    callback(ScanProgress {
        phase: phase.into(),
        processed,
        total,
        failed,
    });
}

#[allow(clippy::too_many_arguments)] // Mirrors the existing retrieval pipeline dependencies.
pub fn retrieve_multireference(
    snapshot: &ScanSnapshot,
    query_paths: &[PathBuf],
    model_path: &Path,
    cache_path: &Path,
    options: &RetrievalOptions,
    config: &MultiReferenceOptions,
    memory: &mut FeatureMemory,
    cancellation: &SearchCancellation,
    mut on_progress: impl FnMut(ScanProgress),
) -> Result<MultiReferenceResponse> {
    let started = Instant::now();
    cancellation.check()?;
    options.validate()?;
    config.validate()?;
    ensure!(
        (1..=20).contains(&query_paths.len()),
        "Chọn từ 1 đến 20 ảnh tham chiếu"
    );
    let feature_config = config.feature_config();
    let mut extraction = Extraction::new(snapshot, model_path, cache_path, memory)?;
    extraction.set_cancellation(cancellation);
    let mut references = Vec::new();
    let mut rejected = Vec::new();
    let mut warnings = Vec::new();
    let mut hashes = HashSet::new();
    let mut paths = HashSet::new();
    let mut reference_paths = HashSet::new();
    let total = query_paths.len() + snapshot.features.len();
    for (i, path) in query_paths.iter().enumerate() {
        cancellation.check()?;
        let outcome = (|| -> Result<Reference> {
            let (path, width, height) = inspect_reference(path)?;
            ensure!(paths.insert(path.clone()), "Trùng đường dẫn ảnh mẫu");
            let stamp = FileStamp::read(&path)?;
            let hash = sha256_file(&path)?;
            // Aliases contribute once to fusion, but every selected valid path is excluded.
            if hashes.contains(&hash) {
                ensure!(
                    stamp == FileStamp::read(&path)?,
                    "Ảnh mẫu đã thay đổi khi kiểm tra"
                );
                reference_paths.insert(path.clone());
            }
            ensure!(
                !hashes.contains(&hash),
                "Trùng nội dung SHA-256 với ảnh mẫu đã chọn"
            );
            let new_before =
                extraction.stats.new_global_embeddings + extraction.stats.new_multiscale_embeddings;
            let features = extraction.load(
                &path,
                &hash,
                &feature_config,
                |phase| progress(&mut on_progress, phase, i, total, rejected.len()),
                &mut warnings,
            )?;
            ensure!(
                features.contains_key(&ImageView::Global),
                "Không tạo được Global embedding cho ảnh mẫu"
            );
            let reference = Reference {
                info: ReferenceInfo {
                    id: hash,
                    image_path: path
                        .to_str()
                        .context("Đường dẫn không phải Unicode")?
                        .into(),
                    width,
                    height,
                    degraded: features.len() != feature_config.views().len(),
                    cache_hit: new_before
                        == extraction.stats.new_global_embeddings
                            + extraction.stats.new_multiscale_embeddings,
                },
                path,
                stamp,
                features,
            };
            check_reference(&reference)?;
            Ok(reference)
        })();
        cancellation.check()?;
        match outcome {
            Ok(reference) => {
                hashes.insert(reference.info.id.clone());
                reference_paths.insert(reference.path.clone());
                references.push(reference);
            }
            Err(e) => {
                warnings.push(format!("Bỏ ảnh mẫu {}: {e:#}", path.display()));
                rejected.push(RejectedReference {
                    image_path: path.to_string_lossy().into_owned(),
                    reason: format!("{e:#}"),
                });
            }
        }
        progress(&mut on_progress, "references", i + 1, total, rejected.len());
    }
    ensure!(
        !references.is_empty(),
        "Không còn ảnh mẫu hợp lệ. {}",
        warnings.join("; ")
    );
    let mut feature_ms = started.elapsed().as_millis() as u64;

    // Invoke the original algorithms, including their ranking and exclusion semantics.
    if references.len() == 1 {
        let mut stats = std::mem::take(&mut extraction.stats);
        drop(extraction);
        cancellation.check()?;
        let reference = &references[0];
        let filter_aliases = options.exclude_query && reference_paths.len() > 1;
        let legacy_options = if filter_aliases {
            RetrievalOptions {
                threshold: None,
                limit: Some(500),
                ..options.clone()
            }
        } else {
            options.clone()
        };
        let mut retrieval = if let Some(ms) = &config.multiscale {
            retrieve_multiscale_cancellable(
                snapshot,
                &reference.path,
                model_path,
                cache_path,
                &legacy_options,
                ms,
                memory,
                &mut on_progress,
                cancellation,
            )?
        } else {
            progress(
                &mut on_progress,
                "similarity",
                query_paths.len(),
                total,
                rejected.len(),
            );
            retrieve_similar_images_cancellable(
                snapshot,
                &reference.path,
                model_path,
                cache_path,
                &legacy_options,
                cancellation,
            )?
        };
        if filter_aliases {
            let before = retrieval.results.len();
            retrieval
                .results
                .retain(|h| !reference_paths.contains(Path::new(&h.image_path)));
            retrieval.total_candidates -= before - retrieval.results.len();
            let (matches, hits) = finish_ranking(retrieval.results, options)?;
            retrieval.total_matches = matches;
            retrieval.returned_results = hits.len();
            retrieval.threshold = options.threshold;
            retrieval.limit = options.limit;
            retrieval.results = hits;
        }
        if let Some(ms) = &retrieval.multiscale {
            stats.global_cache_hits += ms.cache.global_cache_hits;
            stats.multiscale_cache_hits += ms.cache.multiscale_cache_hits;
            stats.memory_hits += ms.cache.memory_hits;
            stats.new_global_embeddings += ms.cache.new_global_embeddings;
            stats.new_multiscale_embeddings += ms.cache.new_multiscale_embeddings;
            stats.identical_views_reused += ms.cache.identical_views_reused;
            stats.inference_ms += ms.cache.inference_ms;
        }
        check_reference(reference)?;
        ensure!(
            EmbeddingCache::new(cache_path, model_path)?.model_key() == snapshot.model_key,
            "Model đã thay đổi; hãy lập chỉ mục lại"
        );
        cancellation.check()?;
        let details = retrieval
            .results
            .iter()
            .map(|h| {
                (
                    h.image_path.clone(),
                    SimilarityBreakdown {
                        max_similarity: h.similarity,
                        average_similarity: h.similarity,
                        centroid_similarity: h
                            .multiscale
                            .as_ref()
                            .map_or(Some(h.similarity), |m| m.global_similarity),
                        final_similarity: h.similarity,
                        reference_scores: vec![h.similarity],
                        best_reference_id: reference.info.id.clone(),
                        degraded: h.multiscale.as_ref().is_some_and(|m| m.degraded),
                    },
                )
            })
            .collect();
        retrieval.warnings.extend(warnings);
        retrieval.query_cache_hit = reference.info.cache_hit;
        retrieval.elapsed_ms = started.elapsed().as_millis() as u64;
        let similarity_ms = retrieval.multiscale.as_ref().map_or(0, |m| m.similarity_ms);
        let sort_ms = retrieval.multiscale.as_ref().map_or(0, |m| m.sort_ms);
        feature_ms += retrieval
            .multiscale
            .as_ref()
            .map_or(0, |m| m.feature_extraction_ms);
        progress(&mut on_progress, "complete", total, total, rejected.len());
        return Ok(MultiReferenceResponse {
            retrieval,
            fusion_details: details,
            multi_reference: MultiReferenceMetadata {
                references: references.into_iter().map(|r| r.info).collect(),
                rejected_references: rejected,
                configuration: config.clone(),
                applied_weights: None,
                single_reference_compatibility: true,
                centroid_available: true,
                cache: stats,
                feature_extraction_ms: feature_ms,
                similarity_ms,
                sort_ms,
            },
        });
    }

    let global_vectors: Vec<&[f32]> = references
        .iter()
        .map(|r| r.features[&ImageView::Global].as_slice())
        .collect();
    let centroid_vector = centroid(&global_vectors)?;
    let weights = applied_weights(config.mode, &config.weights, centroid_vector.is_some())?;
    if centroid_vector.is_none() {
        warnings.push("Centroid gần bằng 0; không có điểm centroid. HYBRID chỉ dùng các thành phần còn lại với trọng số được chuẩn hóa lại.".into());
    }
    let mut hits = Vec::new();
    let mut details = BTreeMap::new();
    let mut similarity_us = 0;
    let mut failed = 0;
    for (i, candidate) in snapshot.features.iter().enumerate() {
        cancellation.check()?;
        if options.exclude_query && reference_paths.contains(&candidate.path) {
            continue;
        }
        let outcome = (|| -> Result<Option<(RetrievalHit, SimilarityBreakdown)>> {
            let extraction_start = Instant::now();
            checked_candidate(snapshot, candidate)?;
            let exact = hashes.contains(&candidate.hash);
            if options.exclude_exact_duplicates && exact {
                return Ok(None);
            }
            let features = extraction.load(
                &candidate.path,
                &candidate.hash,
                &feature_config,
                |phase| {
                    progress(
                        &mut on_progress,
                        phase,
                        query_paths.len() + i,
                        total,
                        failed + rejected.len(),
                    )
                },
                &mut warnings,
            )?;
            checked_candidate(snapshot, candidate)?;
            ensure!(
                features.contains_key(&ImageView::Global),
                "Thiếu Global embedding ứng viên"
            );
            feature_ms += extraction_start.elapsed().as_millis() as u64;
            let scoring_start = Instant::now();
            let mut scores = Vec::with_capacity(references.len());
            let mut best = None;
            let mut best_index = 0;
            let mut degraded = false;
            for (j, reference) in references.iter().enumerate() {
                cancellation.check()?;
                let detail = compare_features(&reference.features, &features, &feature_config)?;
                degraded |= detail.degraded;
                scores.push(detail.final_similarity);
                if best
                    .as_ref()
                    .is_none_or(|b: &crate::multiscale_similarity::ScoreBreakdown| {
                        detail.final_similarity > b.final_similarity
                    })
                {
                    best = Some(detail);
                    best_index = j;
                }
            }
            let centroid_score = centroid_vector
                .as_ref()
                .map(|c| cosine_similarity(&features[&ImageView::Global], c).clamp(-1., 1.));
            let (max, avg, final_score) = fuse(&scores, centroid_score, weights)?;
            similarity_us += scoring_start.elapsed().as_micros();
            let hit = RetrievalHit {
                rank: 0,
                image_path: candidate.path.to_str().context("Non-Unicode path")?.into(),
                file_name: candidate
                    .path
                    .file_name()
                    .context("Missing filename")?
                    .to_string_lossy()
                    .into_owned(),
                similarity: final_score,
                is_exact_duplicate: exact,
                multiscale: if config.multiscale.is_some() {
                    best
                } else {
                    None
                },
            };
            Ok(Some((
                hit,
                SimilarityBreakdown {
                    max_similarity: max,
                    average_similarity: avg,
                    centroid_similarity: centroid_score,
                    final_similarity: final_score,
                    reference_scores: scores,
                    best_reference_id: references[best_index].info.id.clone(),
                    degraded,
                },
            )))
        })();
        cancellation.check()?;
        match outcome {
            Ok(Some((hit, detail))) => {
                details.insert(hit.image_path.clone(), detail);
                hits.push(hit);
            }
            Ok(None) => {}
            Err(e) => {
                failed += 1;
                warnings.push(format!(
                    "{}: {e:#}. Hãy lập chỉ mục lại nếu tệp đã đổi.",
                    candidate.path.display()
                ));
            }
        }
        progress(
            &mut on_progress,
            "similarity",
            query_paths.len() + i + 1,
            total,
            failed + rejected.len(),
        );
    }
    let total_candidates = hits.len();
    let sorting = Instant::now();
    progress(
        &mut on_progress,
        "sorting",
        total,
        total,
        failed + rejected.len(),
    );
    let (total_matches, results) = finish_ranking(hits, options)?;
    let sort_ms = sorting.elapsed().as_millis() as u64;
    let returned: HashSet<_> = results.iter().map(|h| h.image_path.as_str()).collect();
    details.retain(|path, _| returned.contains(path.as_str()));
    for reference in &references {
        cancellation.check()?;
        check_reference(reference)?;
    }
    ensure!(
        EmbeddingCache::new(cache_path, model_path)?.model_key() == snapshot.model_key,
        "Model đã thay đổi; hãy lập chỉ mục lại"
    );
    cancellation.check()?;
    let retrieval = RetrievalResponse {
        query_image: references[0].info.image_path.clone(),
        query_width: references[0].info.width,
        query_height: references[0].info.height,
        directory: snapshot.directory.to_string_lossy().into_owned(),
        total_indexed: snapshot.features.len(),
        total_candidates,
        total_matches,
        returned_results: results.len(),
        threshold: options.threshold,
        limit: options.limit,
        query_cache_hit: references.iter().all(|r| r.info.cache_hit),
        elapsed_ms: started.elapsed().as_millis() as u64,
        results,
        warnings,
        multiscale: None,
    };
    progress(
        &mut on_progress,
        "complete",
        total,
        total,
        failed + rejected.len(),
    );
    Ok(MultiReferenceResponse {
        retrieval,
        fusion_details: details,
        multi_reference: MultiReferenceMetadata {
            references: references.into_iter().map(|r| r.info).collect(),
            rejected_references: rejected,
            configuration: config.clone(),
            applied_weights: Some(weights),
            single_reference_compatibility: false,
            centroid_available: centroid_vector.is_some(),
            cache: extraction.stats,
            feature_extraction_ms: feature_ms,
            similarity_ms: (similarity_us / 1000) as u64,
            sort_ms,
        },
    })
}

#[cfg(test)]
mod tests;
