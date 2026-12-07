//! Synthetic performance only, not an accuracy benchmark.
//! cargo run --release --example benchmark_multireference -- [candidate_count=50]
use anyhow::{Result, ensure};
use dinov2_engine::{
    folder_scan::index_folder,
    image_retrieval::RetrievalOptions,
    multireference_retrieval::{MultiReferenceOptions, retrieve_multireference},
    multiscale::FeatureMemory,
};
use image::{Rgb, RgbImage};
use std::{path::PathBuf, time::Instant};
fn main() -> Result<()> {
    let count = std::env::args()
        .nth(1)
        .map(|n| n.parse())
        .transpose()?
        .unwrap_or(50usize);
    ensure!(
        (1..=500).contains(&count),
        "Candidate count must be 1..=500"
    );
    let temp = tempfile::tempdir()?;
    let collection = temp.path().join("images");
    std::fs::create_dir(&collection)?;
    let model = std::env::var_os("DINO_MODEL")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("models/dinov2-small.onnx")
        });
    let make_image = |seed: usize| {
        RgbImage::from_fn(160, 240, |x, y| {
            if ((x as usize + seed * 7) / 21 + y as usize / 29).is_multiple_of(3) {
                Rgb([
                    ((seed * 13 + 47) % 256) as u8,
                    (y % 256) as u8,
                    (x % 256) as u8,
                ])
            } else {
                Rgb([
                    (x % 256) as u8,
                    ((seed * 17 + 91) % 256) as u8,
                    (y % 256) as u8,
                ])
            }
        })
    };
    for i in 0..count {
        make_image(i).save(collection.join(format!("candidate{i:04}.png")))?;
    }
    let mut refs = Vec::new();
    for i in 0..20 {
        let path = temp.path().join(format!("reference{i}.png"));
        make_image(count + i).save(&path)?;
        refs.push(path);
    }
    let config = MultiReferenceOptions {
        multiscale: Some(Default::default()),
        ..Default::default()
    };
    let options = RetrievalOptions {
        threshold: None,
        limit: Some(20),
        ..Default::default()
    };
    println!(
        "references,candidates,state,index_ms,total_ms,feature_ms,inference_including_lazy_load_ms,score_ms,sort_ms,new_embeddings,cache_hits,ram_hits,hit_rate,raw_vector_bytes_upper_bound"
    );
    for n in [1, 3, 5, 10, 20] {
        // Independent DB per reference count: candidate Global is indexed, regional views are cold.
        let cache = temp.path().join(format!("bench{n}.db"));
        let start = Instant::now();
        let snapshot = index_folder(&collection, &model, &cache, |_| {})?;
        let index_ms = start.elapsed().as_millis();
        let mut memory = FeatureMemory::default();
        for state in ["cold_regions", "sqlite", "ram"] {
            if state == "sqlite" {
                memory = FeatureMemory::default();
            }
            let result = retrieve_multireference(
                &snapshot,
                &refs[..n],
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
                "{:?}",
                result.retrieval.warnings
            );
            let meta = &result.multi_reference;
            let stats = &meta.cache;
            let new = stats.new_global_embeddings + stats.new_multiscale_embeddings;
            let hits = stats.global_cache_hits + stats.multiscale_cache_hits;
            if state != "cold_regions" {
                ensure!(new == 0, "Warm search unexpectedly inferred");
            }
            println!(
                "{n},{count},{state},{index_ms},{},{},{},{},{},{new},{hits},{},{:.5},{}",
                result.retrieval.elapsed_ms,
                meta.feature_extraction_ms,
                stats.inference_ms,
                meta.similarity_ms,
                meta.sort_ms,
                stats.memory_hits,
                hits as f64 / (hits + new + stats.identical_views_reused).max(1) as f64,
                (count * 384 + (count + n) * 4 * 384) * 4
            );
        }
    }
    Ok(())
}
