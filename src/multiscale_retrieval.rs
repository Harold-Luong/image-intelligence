//! Multi-scale operations share the indexed collection, exclusions and ordering of retrieval.
use crate::{
    DinoV2,
    embedding_cache::{EmbeddingCache, sha256_file},
    folder_scan::{ScanProgress, ScanSnapshot},
    image_retrieval::{FileStamp, RetrievalHit, RetrievalOptions, RetrievalResponse},
    multiscale::{CacheStats, FeatureMemory, MultiScaleFeatures, load_features_cancellable},
    multiscale_similarity::{MultiScaleOptions, compare_features},
};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use std::{path::Path, time::Instant};

#[derive(Debug, Serialize)]
pub struct MultiScaleMetadata {
    pub search_mode: &'static str,
    pub configuration: MultiScaleOptions,
    pub cache: CacheStats,
    pub feature_extraction_ms: u64,
    pub similarity_ms: u64,
    pub sort_ms: u64,
}
#[derive(Serialize)]
pub struct PreparationResponse {
    pub processed: usize,
    pub failed: usize,
    pub elapsed_ms: u64,
    pub cache: CacheStats,
    pub warnings: Vec<String>,
}

pub(crate) fn checked_candidate(
    snapshot: &ScanSnapshot,
    feature: &crate::folder_scan::ImageFeature,
) -> Result<()> {
    ensure!(
        feature.path.canonicalize()? == feature.path
            && feature.path.starts_with(&snapshot.directory),
        "Image path changed"
    );
    ensure!(
        FileStamp::read(&feature.path)? == feature.stamp,
        "Image changed since indexing"
    );
    // Hash all candidates: no stale regional views, including metadata-preserving edits.
    ensure!(
        sha256_file(&feature.path)? == feature.hash,
        "Image content changed since indexing"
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

pub(crate) struct Extraction<'a> {
    cache: EmbeddingCache,
    memory: &'a mut FeatureMemory,
    model: Option<DinoV2>,
    model_path: &'a Path,
    pub(crate) stats: CacheStats,
    cancellation: crate::search_control::SearchCancellation,
}
impl<'a> Extraction<'a> {
    pub(crate) fn new(
        snapshot: &ScanSnapshot,
        model_path: &'a Path,
        cache_path: &Path,
        memory: &'a mut FeatureMemory,
    ) -> Result<Self> {
        ensure!(!snapshot.features.is_empty(), "No indexed collection");
        let cache = EmbeddingCache::new(cache_path, model_path)?;
        ensure!(
            snapshot.model_key == cache.model_key(),
            "Model or preprocessing changed; re-index the collection"
        );
        Ok(Self {
            cache,
            memory,
            model: None,
            model_path,
            stats: CacheStats::default(),
            cancellation: Default::default(),
        })
    }
    pub(crate) fn set_cancellation(
        &mut self,
        cancellation: &crate::search_control::SearchCancellation,
    ) {
        self.cancellation = cancellation.clone();
    }
    pub(crate) fn load(
        &mut self,
        path: &Path,
        hash: &str,
        config: &MultiScaleOptions,
        phase: impl FnMut(&str),
        warnings: &mut Vec<String>,
    ) -> Result<MultiScaleFeatures> {
        let model = &mut self.model;
        let model_path = self.model_path;
        let expected_key = self.cache.model_key();
        load_features_cancellable(
            path,
            hash,
            &config.views(),
            &self.cache,
            self.memory,
            &mut self.stats,
            |data| {
                if model.is_none() {
                    let check_model = || -> Result<()> {
                        ensure!(
                            expected_key.ends_with(&format!(":{}", sha256_file(model_path)?)),
                            "Model changed before loading; re-index"
                        );
                        Ok(())
                    };
                    check_model()?;
                    let session = DinoV2::new(model_path)?;
                    check_model()?;
                    *model = Some(session);
                }
                model
                    .as_mut()
                    .context("Model unavailable")?
                    .embed_tensor(data)
            },
            phase,
            warnings,
            &self.cancellation,
        )
    }
}

/// Common rank finalization, also used by synthetic tests and evaluation.
pub fn finish_ranking(
    mut hits: Vec<RetrievalHit>,
    options: &RetrievalOptions,
) -> Result<(usize, Vec<RetrievalHit>)> {
    options.validate()?;
    hits.retain(|h| options.threshold.is_none_or(|t| h.similarity >= t));
    hits.sort_by(|a, b| {
        b.similarity
            .total_cmp(&a.similarity)
            .then_with(|| a.image_path.cmp(&b.image_path))
    });
    let matched = hits.len();
    if let Some(k) = options.limit {
        hits.truncate(k);
    }
    for (i, h) in hits.iter_mut().enumerate() {
        h.rank = i + 1;
    }
    Ok((matched, hits))
}

pub fn retrieve_multiscale(
    snapshot: &ScanSnapshot,
    query_path: &Path,
    model_path: &Path,
    cache_path: &Path,
    options: &RetrievalOptions,
    config: &MultiScaleOptions,
    memory: &mut FeatureMemory,
    on_progress: impl FnMut(ScanProgress),
) -> Result<RetrievalResponse> {
    retrieve_multiscale_cancellable(
        snapshot,
        query_path,
        model_path,
        cache_path,
        options,
        config,
        memory,
        on_progress,
        &Default::default(),
    )
}

#[allow(clippy::too_many_arguments)] // Preserve the existing retrieval API and add cancellation.
pub fn retrieve_multiscale_cancellable(
    snapshot: &ScanSnapshot,
    query_path: &Path,
    model_path: &Path,
    cache_path: &Path,
    options: &RetrievalOptions,
    config: &MultiScaleOptions,
    memory: &mut FeatureMemory,
    mut on_progress: impl FnMut(ScanProgress),
    cancellation: &crate::search_control::SearchCancellation,
) -> Result<RetrievalResponse> {
    cancellation.check()?;
    let start = Instant::now();
    options.validate()?;
    config.validate()?;
    let mut extraction = Extraction::new(snapshot, model_path, cache_path, memory)?;
    extraction.set_cancellation(cancellation);
    let query_path = query_path
        .canonicalize()
        .context("Query image unavailable")?;
    let before = FileStamp::read(&query_path)?;
    let (width, height) = image::image_dimensions(&query_path)?;
    let hash = sha256_file(&query_path)?;
    let mut warnings = Vec::new();
    let total = snapshot.features.len() + 1;
    let feature_start = Instant::now();
    let query = extraction.load(
        &query_path,
        &hash,
        config,
        |phase| progress(&mut on_progress, phase, 0, total, 0),
        &mut warnings,
    )?;
    let query_cache_hit = extraction.stats.global_cache_hits > 0;
    ensure!(
        before == FileStamp::read(&query_path)? && hash == sha256_file(&query_path)?,
        "Query changed during extraction; retry"
    );
    let mut feature_ms = feature_start.elapsed().as_millis() as u64;
    let mut similarity_us = 0u128;
    let mut hits = Vec::new();
    let mut failed = 0;
    for (i, feature) in snapshot.features.iter().enumerate() {
        cancellation.check()?;
        if options.exclude_query && feature.path == query_path {
            continue;
        }
        let result = (|| -> Result<Option<RetrievalHit>> {
            let feature_start = Instant::now();
            checked_candidate(snapshot, feature)?;
            let exact = feature.hash == hash;
            if options.exclude_exact_duplicates && exact {
                return Ok(None);
            }
            let candidate = extraction.load(
                &feature.path,
                &feature.hash,
                config,
                |phase| progress(&mut on_progress, phase, i + 1, total, failed),
                &mut warnings,
            )?;
            ensure!(
                feature.stamp == FileStamp::read(&feature.path)?
                    && sha256_file(&feature.path)? == feature.hash,
                "Image changed during extraction"
            );
            feature_ms += feature_start.elapsed().as_millis() as u64;
            progress(&mut on_progress, "similarity", i + 1, total, failed);
            let scoring = Instant::now();
            let detail = compare_features(&query, &candidate, config)?;
            similarity_us += scoring.elapsed().as_micros();
            if detail.degraded {
                warnings.push(format!(
                    "{}: incomplete views; score is degraded",
                    feature.path.display()
                ));
            }
            Ok(Some(RetrievalHit {
                rank: 0,
                image_path: feature.path.to_str().context("Non-Unicode path")?.into(),
                file_name: feature
                    .path
                    .file_name()
                    .context("Missing filename")?
                    .to_string_lossy()
                    .into_owned(),
                similarity: detail.final_similarity,
                is_exact_duplicate: exact,
                multiscale: Some(detail),
            }))
        })();
        cancellation.check()?;
        match result {
            Ok(Some(hit)) => hits.push(hit),
            Ok(None) => {}
            Err(e) => {
                failed += 1;
                warnings.push(format!(
                    "{}: {e:#}. Re-index if changed.",
                    feature.path.display()
                ));
            }
        }
    }
    let total_candidates = hits.len();
    cancellation.check()?;
    progress(&mut on_progress, "sorting", total, total, failed);
    let sorting = Instant::now();
    let (total_matches, results) = finish_ranking(hits, options)?;
    let sort_ms = sorting.elapsed().as_millis() as u64;
    ensure!(
        before == FileStamp::read(&query_path)? && hash == sha256_file(&query_path)?,
        "Query changed during search; retry"
    );
    // Validate model stability across a long cold extraction before exposing results.
    ensure!(
        EmbeddingCache::new(cache_path, model_path)?.model_key() == extraction.cache.model_key(),
        "Model changed during search; re-index"
    );
    Ok(RetrievalResponse {
        query_image: query_path.to_str().context("Non-Unicode query")?.into(),
        query_width: width,
        query_height: height,
        directory: snapshot.directory.to_string_lossy().into_owned(),
        total_indexed: snapshot.features.len(),
        total_candidates,
        total_matches,
        returned_results: results.len(),
        threshold: options.threshold,
        limit: options.limit,
        query_cache_hit,
        elapsed_ms: start.elapsed().as_millis() as u64,
        results,
        warnings,
        multiscale: Some(MultiScaleMetadata {
            search_mode: "multi_scale",
            configuration: config.clone(),
            cache: extraction.stats,
            feature_extraction_ms: feature_ms,
            similarity_ms: (similarity_us / 1000) as u64,
            sort_ms,
        }),
    })
}

pub fn prepare_multiscale(
    snapshot: &ScanSnapshot,
    model_path: &Path,
    cache_path: &Path,
    config: &MultiScaleOptions,
    memory: &mut FeatureMemory,
    mut on_progress: impl FnMut(ScanProgress),
) -> Result<PreparationResponse> {
    let start = Instant::now();
    config.validate()?;
    let mut extraction = Extraction::new(snapshot, model_path, cache_path, memory)?;
    let mut warnings = Vec::new();
    let mut processed = 0;
    let mut failed = 0;
    for (i, feature) in snapshot.features.iter().enumerate() {
        let outcome = (|| -> Result<()> {
            checked_candidate(snapshot, feature)?;
            let features = extraction.load(
                &feature.path,
                &feature.hash,
                config,
                |phase| progress(&mut on_progress, phase, i, snapshot.features.len(), failed),
                &mut warnings,
            )?;
            checked_candidate(snapshot, feature)?;
            ensure!(features.len() == config.views().len(), "Incomplete views");
            Ok(())
        })();
        match outcome {
            Ok(()) => processed += 1,
            Err(e) => {
                failed += 1;
                warnings.push(format!("{}: {e:#}", feature.path.display()));
            }
        }
        progress(
            &mut on_progress,
            "loading_cache",
            i + 1,
            snapshot.features.len(),
            failed,
        );
    }
    ensure!(
        EmbeddingCache::new(cache_path, model_path)?.model_key() == extraction.cache.model_key(),
        "Model changed during preparation; re-index"
    );
    Ok(PreparationResponse {
        processed,
        failed,
        elapsed_ms: start.elapsed().as_millis() as u64,
        cache: extraction.stats,
        warnings,
    })
}
