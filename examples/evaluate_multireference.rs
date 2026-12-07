//! Group-labeled evaluation. References TSV: group<TAB>reference_path.
//! Labels TSV: group<TAB>candidate_path<TAB>0|1. Paths relative to their TSV.
//! cargo run --release --example evaluate_multireference -- COLLECTION REFERENCES.tsv LABELS.tsv [K=10] [THRESHOLD=0.7] [global|multiscale]
use anyhow::{Context, Result, ensure};
use dinov2_engine::{
    folder_scan::index_folder,
    image_retrieval::RetrievalOptions,
    multireference_retrieval::{MultiReferenceOptions, retrieve_multireference},
    multiscale::FeatureMemory,
    reference_fusion::FusionMode,
    retrieval_evaluation::evaluate,
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
fn rows(path: &Path) -> Result<Vec<Vec<String>>> {
    Ok(std::fs::read_to_string(path)?
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
        .map(|s| s.split('\t').map(str::to_owned).collect())
        .collect())
}
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().collect();
    ensure!(
        args.len() >= 4,
        "Usage: evaluate_multireference COLLECTION REFERENCES.tsv LABELS.tsv [K] [THRESHOLD] [global|multiscale]"
    );
    let ref_file = PathBuf::from(&args[2]).canonicalize()?;
    let label_file = PathBuf::from(&args[3]).canonicalize()?;
    let k = args.get(4).map(|s| s.parse()).transpose()?.unwrap_or(10);
    let threshold = args.get(5).map(|s| s.parse()).transpose()?.unwrap_or(0.7);
    let feature_mode = args.get(6).map(String::as_str).unwrap_or("multiscale");
    ensure!(
        matches!(feature_mode, "global" | "multiscale"),
        "Feature mode must be global or multiscale"
    );
    let mut groups: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
    let mut labels: BTreeMap<String, BTreeMap<String, bool>> = BTreeMap::new();
    for row in rows(&ref_file)? {
        ensure!(row.len() == 2, "Reference rows require group and path");
        let path = ref_file
            .parent()
            .context("No reference directory")?
            .join(&row[1])
            .canonicalize()?;
        let group = groups.entry(row[0].clone()).or_default();
        ensure!(
            !group.contains(&path),
            "Duplicate reference path in group {}",
            row[0]
        );
        group.push(path);
    }
    for row in rows(&label_file)? {
        ensure!(row.len() == 3, "Label rows require group, path and 0|1");
        let path = label_file
            .parent()
            .context("No labels directory")?
            .join(&row[1])
            .canonicalize()?;
        let relevant = match row[2].as_str() {
            "0" => false,
            "1" => true,
            _ => anyhow::bail!("Labels must be 0 or 1"),
        };
        ensure!(
            labels
                .entry(row[0].clone())
                .or_default()
                .insert(path.to_str().context("Non-Unicode path")?.into(), relevant)
                .is_none(),
            "Duplicate candidate label"
        );
    }
    ensure!(
        !groups.is_empty() && groups.keys().eq(labels.keys()),
        "References and labels must contain the same non-empty groups"
    );
    let model = std::env::var_os("DINO_MODEL")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("models/dinov2-small.onnx")
        });
    let cache = label_file.with_extension("multireference.db");
    let snapshot = index_folder(&PathBuf::from(&args[1]), &model, &cache, |_| {})?;
    let options = RetrievalOptions {
        threshold: None,
        limit: Some(500),
        exclude_query: false,
        exclude_exact_duplicates: false,
    };
    let mut memory = FeatureMemory::default();
    let mut maps = [0.; 5];
    println!(
        "group\tmode\tfeatures\treferences\tprecision@{k}\trecall@{k}\tAP\tFPR\tFNR\ttotal_ms\tnew_embeddings"
    );
    for (group, refs) in &groups {
        for (i, (name, mode)) in [
            ("single", FusionMode::Hybrid),
            ("max", FusionMode::Max),
            ("average", FusionMode::Average),
            ("centroid", FusionMode::Centroid),
            ("hybrid", FusionMode::Hybrid),
        ]
        .into_iter()
        .enumerate()
        {
            let config = MultiReferenceOptions {
                mode,
                multiscale: (feature_mode == "multiscale").then(Default::default),
                ..Default::default()
            };
            let chosen = if name == "single" {
                &refs[..1]
            } else {
                refs.as_slice()
            };
            let result = retrieve_multireference(
                &snapshot,
                chosen,
                &model,
                &cache,
                &options,
                &config,
                &mut memory,
                &Default::default(),
                |_| {},
            )?;
            ensure!(
                result.retrieval.warnings.is_empty(),
                "Evaluation cannot skip images or use degraded views: {:?}",
                result.retrieval.warnings
            );
            ensure!(
                result.multi_reference.rejected_references.is_empty()
                    && result.fusion_details.values().all(|d| !d.degraded),
                "Incomplete evaluation data"
            );
            let m = evaluate(&result.retrieval.results, &labels[group], k, threshold)?;
            maps[i] += m.average_precision;
            println!(
                "{group}\t{name}\t{feature_mode}\t{}\t{:.6}\t{:.6}\t{:.6}\t{}\t{:.6}\t{}\t{}",
                chosen.len(),
                m.precision_at_k,
                m.recall_at_k,
                m.average_precision,
                m.false_positive_rate
                    .map(|v| format!("{v:.6}"))
                    .unwrap_or_else(|| "NA".into()),
                m.false_negative_rate,
                result.retrieval.elapsed_ms,
                result.multi_reference.cache.new_global_embeddings
                    + result.multi_reference.cache.new_multiscale_embeddings
            );
        }
    }
    for (name, map) in ["single", "max", "average", "centroid", "hybrid"]
        .into_iter()
        .zip(maps)
    {
        eprintln!("mAP {name}: {:.6}", map / groups.len() as f64);
    }
    Ok(())
}
