//! cargo run --release --example evaluate_multiscale -- COLLECTION LABELS.tsv [K] [THRESHOLD]
//! TSV: query_path<TAB>candidate_path<TAB>0|1 (paths relative to the TSV directory).
use anyhow::{Context, Result, ensure};
use dinov2_engine::{
    folder_scan::index_folder,
    image_retrieval::{RetrievalOptions, retrieve_similar_images},
    multiscale::FeatureMemory,
    multiscale_retrieval::retrieve_multiscale,
    multiscale_similarity::{MultiScaleOptions, ScoringStrategy},
    retrieval_evaluation::evaluate,
};
use std::{collections::BTreeMap, path::PathBuf};
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().collect();
    ensure!(
        args.len() >= 3,
        "Usage: evaluate_multiscale COLLECTION LABELS.tsv [K=10] [THRESHOLD=0.7]"
    );
    let labels_path = PathBuf::from(&args[2]).canonicalize()?;
    let base = labels_path.parent().context("Missing label directory")?;
    let k = args.get(3).map(|v| v.parse()).transpose()?.unwrap_or(10);
    let threshold = args.get(4).map(|v| v.parse()).transpose()?.unwrap_or(0.7);
    let mut queries: BTreeMap<PathBuf, BTreeMap<String, bool>> = BTreeMap::new();
    for (i, line) in std::fs::read_to_string(&labels_path)?.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let cells: Vec<_> = line.split('\t').collect();
        ensure!(
            cells.len() == 3,
            "Line {}: expected three tab-separated columns",
            i + 1
        );
        let query = base.join(cells[0]).canonicalize()?;
        let candidate = base.join(cells[1]).canonicalize()?;
        let relevant = match cells[2] {
            "1" => true,
            "0" => false,
            _ => anyhow::bail!("Line {}: label must be 0 or 1", i + 1),
        };
        ensure!(
            queries
                .entry(query)
                .or_default()
                .insert(
                    candidate.to_str().context("Non-Unicode path")?.into(),
                    relevant
                )
                .is_none(),
            "Duplicate label at line {}",
            i + 1
        );
    }
    ensure!(!queries.is_empty(), "Empty label file");
    let model = std::env::var_os("DINO_MODEL")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("models/dinov2-small.onnx")
        });
    // Separate persistent evaluation database; never replace the desktop cache.
    let cache = labels_path.with_extension("embeddings.db");
    let snapshot = index_folder(&PathBuf::from(&args[1]), &model, &cache, |_| {})?;
    let options = RetrievalOptions {
        threshold: None,
        limit: Some(500),
        exclude_query: false,
        exclude_exact_duplicates: false,
    };
    let mut memory = FeatureMemory::default();
    let modes = ["global", "full_only", "weighted", "maximum", "balanced"];
    let mut map = [0.; 5];
    println!(
        "query\tmode\tprecision@{k}\trecall@{k}\tAP\tFPR@{threshold}\tFNR@{threshold}\ttotal_ms\tfeature_ms\tsimilarity_ms\tcache_hit_rate\tnew_embeddings"
    );
    for (query, labels) in &queries {
        for (i, mode) in modes.iter().enumerate() {
            let mut config = MultiScaleOptions::default();
            if *mode == "full_only" {
                config.weights = [0., 1., 0., 0.];
                config.upper_region = false;
                config.lower_region = false;
                config.cross_view = false;
            }
            if *mode == "maximum" {
                config.strategy = ScoringStrategy::MaximumSimilarity;
            }
            if *mode == "balanced" {
                config.strategy = ScoringStrategy::Balanced;
            }
            let result = if *mode == "global" {
                retrieve_similar_images(&snapshot, query, &model, &cache, &options)?
            } else {
                retrieve_multiscale(
                    &snapshot,
                    query,
                    &model,
                    &cache,
                    &options,
                    &config,
                    &mut memory,
                    |_| {},
                )?
            };
            ensure!(
                result.warnings.is_empty(),
                "Evaluation has warnings: {:?}",
                result.warnings
            );
            let m = evaluate(&result.results, labels, k, threshold)?;
            map[i] += m.average_precision;
            let (feature, similarity, hit_rate, new) = if let Some(meta) = &result.multiscale {
                let s = &meta.cache;
                let hits = s.global_cache_hits + s.multiscale_cache_hits;
                let new = s.new_global_embeddings + s.new_multiscale_embeddings;
                (
                    meta.feature_extraction_ms.to_string(),
                    meta.similarity_ms.to_string(),
                    format!(
                        "{:.4}",
                        hits as f64 / (hits + new + s.identical_views_reused).max(1) as f64
                    ),
                    new.to_string(),
                )
            } else {
                (
                    "NA".into(),
                    "NA".into(),
                    "NA".into(),
                    usize::from(!result.query_cache_hit).to_string(),
                )
            };
            println!(
                "{}\t{}\t{:.4}\t{:.4}\t{:.4}\t{}\t{:.4}\t{}\t{}\t{}\t{}\t{}",
                query.display(),
                mode,
                m.precision_at_k,
                m.recall_at_k,
                m.average_precision,
                m.false_positive_rate
                    .map(|v| format!("{v:.4}"))
                    .unwrap_or("NA".into()),
                m.false_negative_rate,
                result.elapsed_ms,
                feature,
                similarity,
                hit_rate,
                new
            );
        }
    }
    for (mode, total) in modes.iter().zip(map) {
        eprintln!(
            "{mode}: mAP={:.4} over {} queries",
            total / queries.len() as f64,
            queries.len()
        );
    }
    Ok(())
}
