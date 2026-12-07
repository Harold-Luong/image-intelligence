//! Exact query-to-collection retrieval. Clustering membership does not restrict results.
use crate::{
    DinoV2, cosine_similarity,
    embedding_cache::{EmbeddingCache, sha256_file, valid_embedding},
    folder_scan::ScanSnapshot,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    time::{Instant, SystemTime},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FileStamp {
    size: u64,
    modified: SystemTime,
    created: Option<SystemTime>,
}
impl FileStamp {
    pub(crate) fn read(path: &Path) -> Result<Self> {
        let m = std::fs::symlink_metadata(path)?;
        ensure!(
            m.is_file() && !m.file_type().is_symlink(),
            "Not a regular image file"
        );
        Ok(Self {
            size: m.len(),
            modified: m.modified()?,
            created: m.created().ok(),
        })
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RetrievalOptions {
    /// None means Top-K only. Cosine thresholds may cover the full [-1, 1] range.
    pub threshold: Option<f32>,
    /// None means threshold-only, bounded by the existing 500-image collection limit.
    pub limit: Option<usize>,
    pub exclude_query: bool,
    pub exclude_exact_duplicates: bool,
}
impl Default for RetrievalOptions {
    fn default() -> Self {
        Self {
            threshold: Some(0.70),
            limit: Some(100),
            exclude_query: true,
            exclude_exact_duplicates: false,
        }
    }
}
impl RetrievalOptions {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.threshold.is_some() || self.limit.is_some(),
            "Select a threshold or result limit"
        );
        if let Some(t) = self.threshold {
            ensure!(
                t.is_finite() && (-1.0..=1.0).contains(&t),
                "Threshold must be between -1 and 1"
            );
        }
        if let Some(k) = self.limit {
            ensure!(
                (1..=500).contains(&k),
                "Result limit must be between 1 and 500"
            );
        }
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub struct RetrievalHit {
    pub rank: usize,
    pub image_path: String,
    pub file_name: String,
    pub similarity: f32,
    pub is_exact_duplicate: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub multiscale: Option<crate::multiscale_similarity::ScoreBreakdown>,
}
#[derive(Debug, Serialize)]
pub struct RetrievalResponse {
    pub query_image: String,
    pub query_width: u32,
    pub query_height: u32,
    pub directory: String,
    pub total_indexed: usize,
    /// Valid files actually scored, after exclusions; missing/changed files are skipped.
    pub total_candidates: usize,
    /// Matches before applying the result limit.
    pub total_matches: usize,
    pub returned_results: usize,
    pub threshold: Option<f32>,
    pub limit: Option<usize>,
    pub query_cache_hit: bool,
    pub elapsed_ms: u64,
    pub results: Vec<RetrievalHit>,
    pub warnings: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub multiscale: Option<crate::multiscale_retrieval::MultiScaleMetadata>,
}
#[derive(Debug, Serialize)]
pub struct CollectionInfo {
    pub directory: String,
    pub indexed_images: usize,
    pub total_images: usize,
    pub failed: usize,
    pub cache_hits: usize,
    pub inferred: usize,
    pub warnings: Vec<String>,
}
impl ScanSnapshot {
    pub fn collection_info(&self) -> CollectionInfo {
        CollectionInfo {
            directory: self.directory.to_string_lossy().into_owned(),
            indexed_images: self.features.len(),
            total_images: self.total,
            failed: self.failed,
            cache_hits: self.cache_hits,
            inferred: self.inferred,
            warnings: self.errors.clone(),
        }
    }
}

/// Borrowed candidate API for reusable exact ranking, without cloning embedding vectors.
pub struct RetrievalCandidate<'a> {
    pub path: &'a Path,
    pub embedding: &'a [f32],
    pub hash: &'a str,
}
pub struct QueryEmbedding<'a> {
    pub path: &'a Path,
    pub embedding: &'a [f32],
    pub hash: &'a str,
}

pub fn rank_candidates<'a>(
    query: QueryEmbedding<'_>,
    candidates: impl IntoIterator<Item = RetrievalCandidate<'a>>,
    options: &RetrievalOptions,
) -> Result<(usize, usize, Vec<RetrievalHit>)> {
    options.validate()?;
    ensure!(
        valid_embedding(query.embedding),
        "Query embedding must contain 384 finite, L2-normalized values"
    );
    let mut hits = Vec::new();
    let mut searched = 0;
    for candidate in candidates {
        ensure!(
            valid_embedding(candidate.embedding),
            "Invalid candidate embedding: {}",
            candidate.path.display()
        );
        let exact = candidate.hash == query.hash;
        if (options.exclude_query && candidate.path == query.path)
            || (options.exclude_exact_duplicates && exact)
        {
            continue;
        }
        searched += 1;
        let similarity = cosine_similarity(query.embedding, candidate.embedding).clamp(-1., 1.);
        if options.threshold.is_some_and(|t| similarity < t) {
            continue;
        }
        hits.push(RetrievalHit {
            rank: 0,
            image_path: candidate
                .path
                .to_str()
                .context("Non-Unicode image path")?
                .into(),
            file_name: candidate
                .path
                .file_name()
                .context("Image has no file name")?
                .to_string_lossy()
                .into_owned(),
            similarity,
            is_exact_duplicate: exact,
            multiscale: None,
        });
    }
    hits.sort_by(|a, b| {
        b.similarity
            .total_cmp(&a.similarity)
            .then_with(|| a.image_path.cmp(&b.image_path))
    });
    let total_matches = hits.len();
    if let Some(k) = options.limit {
        hits.truncate(k);
    }
    for (i, hit) in hits.iter_mut().enumerate() {
        hit.rank = i + 1;
    }
    Ok((searched, total_matches, hits))
}

pub fn retrieve_similar_images(
    snapshot: &ScanSnapshot,
    query_path: &Path,
    model_path: &Path,
    cache_path: &Path,
    options: &RetrievalOptions,
) -> Result<RetrievalResponse> {
    retrieve_similar_images_cancellable(
        snapshot,
        query_path,
        model_path,
        cache_path,
        options,
        &Default::default(),
    )
}

pub fn retrieve_similar_images_cancellable(
    snapshot: &ScanSnapshot,
    query_path: &Path,
    model_path: &Path,
    cache_path: &Path,
    options: &RetrievalOptions,
    cancellation: &crate::search_control::SearchCancellation,
) -> Result<RetrievalResponse> {
    retrieve_with_cancellable(
        snapshot,
        query_path,
        model_path,
        cache_path,
        options,
        |path| DinoV2::new(model_path)?.embed(path),
        cancellation,
    )
}

#[cfg(test)]
fn retrieve_with(
    snapshot: &ScanSnapshot,
    query_path: &Path,
    model_path: &Path,
    cache_path: &Path,
    options: &RetrievalOptions,
    infer: impl FnOnce(&Path) -> Result<Vec<f32>>,
) -> Result<RetrievalResponse> {
    retrieve_with_cancellable(
        snapshot,
        query_path,
        model_path,
        cache_path,
        options,
        infer,
        &Default::default(),
    )
}

fn retrieve_with_cancellable(
    snapshot: &ScanSnapshot,
    query_path: &Path,
    model_path: &Path,
    cache_path: &Path,
    options: &RetrievalOptions,
    infer: impl FnOnce(&Path) -> Result<Vec<f32>>,
    cancellation: &crate::search_control::SearchCancellation,
) -> Result<RetrievalResponse> {
    cancellation.check()?;
    let start = Instant::now();
    options.validate()?;
    ensure!(
        !snapshot.features.is_empty(),
        "No indexed image collection; index a folder first"
    );
    let query_path: PathBuf = query_path
        .canonicalize()
        .context("Query image is missing or inaccessible")?;
    let before = FileStamp::read(&query_path)?;
    let (width, height) =
        image::image_dimensions(&query_path).context("Invalid or unsupported query image")?;
    ensure!(width > 0 && height > 0, "Invalid query dimensions");
    let hash = sha256_file(&query_path)?;
    let cache = EmbeddingCache::new(cache_path, model_path)?;
    ensure!(
        snapshot.model_key == cache.model_key(),
        "Model or preprocessing version changed; re-index the collection"
    );
    let cached = cache.get(&hash)?;
    let query_cache_hit = cached.is_some();
    let vector = match cached {
        Some(v) => v,
        None => infer(&query_path)?,
    };
    ensure!(valid_embedding(&vector), "Invalid query embedding");
    cancellation.check()?;
    ensure!(
        before == FileStamp::read(&query_path)? && sha256_file(&query_path)? == hash,
        "Query image changed during search; retry"
    );
    if !query_cache_hit {
        cache.put(&hash, &vector)?;
    }

    let mut warnings = Vec::new();
    let mut candidates = Vec::with_capacity(snapshot.features.len());
    for feature in &snapshot.features {
        cancellation.check()?;
        let checked = (|| -> Result<()> {
            ensure!(
                feature.path.canonicalize()? == feature.path
                    && feature.path.starts_with(&snapshot.directory),
                "Image path changed"
            );
            ensure!(
                feature.stamp == FileStamp::read(&feature.path)?,
                "Image changed since indexing"
            );
            ensure!(
                valid_embedding(&feature.embedding),
                "Invalid indexed embedding"
            );
            // Verify exact-copy claims against current bytes, rather than rounded cosine scores.
            if feature.hash == hash {
                ensure!(
                    sha256_file(&feature.path)? == hash
                        && feature.stamp == FileStamp::read(&feature.path)?,
                    "Image content changed since indexing"
                );
            }
            Ok(())
        })();
        match checked {
            Ok(()) => candidates.push(RetrievalCandidate {
                path: &feature.path,
                embedding: &feature.embedding,
                hash: &feature.hash,
            }),
            Err(e) => warnings.push(format!(
                "{}: {e}. Re-index the collection.",
                feature.path.display()
            )),
        }
    }
    let (total_candidates, total_matches, results) = rank_candidates(
        QueryEmbedding {
            path: &query_path,
            embedding: &vector,
            hash: &hash,
        },
        candidates,
        options,
    )?;
    cancellation.check()?;
    ensure!(
        before == FileStamp::read(&query_path)?,
        "Query image changed during search; retry"
    );
    Ok(RetrievalResponse {
        query_image: query_path
            .to_str()
            .context("Non-Unicode query path")?
            .into(),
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
        multiscale: None,
    })
}

#[cfg(test)]
mod tests;
