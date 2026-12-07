use dinov2_engine::{
    folder_scan::index_folder,
    image_retrieval::{RetrievalOptions, retrieve_similar_images},
    multiscale::FeatureMemory,
    multiscale_retrieval::{prepare_multiscale, retrieve_multiscale},
    multiscale_similarity::{MultiScaleOptions, ScoringStrategy},
};
use image::{Rgb, RgbImage, imageops};
use std::path::PathBuf;

#[test]
#[ignore = "requires installed DINOv2 model; run with --ignored --nocapture"]
fn real_model_multiscale_cache_baseline_and_freshness() -> anyhow::Result<()> {
    let model = std::env::var_os("DINO_MODEL")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("models/dinov2-small.onnx")
        });
    let temp = tempfile::tempdir()?;
    let collection = temp.path().join("images");
    std::fs::create_dir(&collection)?;
    let original = RgbImage::from_fn(200, 320, |x, y| {
        if (60..140).contains(&x) {
            Rgb([230, (y / 2) as u8, 50])
        } else {
            Rgb([30, (x / 2) as u8, (y / 2) as u8])
        }
    });
    let query = temp.path().join("query.png");
    original.save(&query)?;
    std::fs::copy(&query, collection.join("copy.png"))?;
    imageops::crop_imm(&original, 0, 0, 200, 208)
        .to_image()
        .save(collection.join("upper.png"))?;
    imageops::resize(&original, 100, 160, imageops::FilterType::CatmullRom)
        .save(collection.join("resized.png"))?;
    RgbImage::from_fn(200, 320, |x, y| {
        if (x / 16 + y / 16) % 2 == 0 {
            Rgb([255, 255, 255])
        } else {
            Rgb([0, 0, 0])
        }
    })
    .save(collection.join("unrelated.png"))?;
    let cache = temp.path().join("cache.db");
    let snapshot = index_folder(&collection, &model, &cache, |_| {})?;
    let options = RetrievalOptions {
        threshold: None,
        limit: Some(500),
        ..Default::default()
    };
    let standard = retrieve_similar_images(&snapshot, &query, &model, &cache, &options)?;
    let mut memory = FeatureMemory::default();
    let mut config = MultiScaleOptions::default();
    let cold = retrieve_multiscale(
        &snapshot,
        &query,
        &model,
        &cache,
        &options,
        &config,
        &mut memory,
        |_| {},
    )?;
    assert!(cold.warnings.is_empty(), "{:?}", cold.warnings);
    assert_eq!(cold.total_candidates, 4);
    assert!(
        cold.multiscale
            .as_ref()
            .unwrap()
            .cache
            .new_multiscale_embeddings
            > 0
    );
    println!(
        "Cold multi-scale: {} ms; cache {:?}",
        cold.elapsed_ms,
        cold.multiscale.as_ref().unwrap().cache
    );
    for hit in &cold.results {
        println!(
            "{}: global={:.6} weighted={:.6}",
            hit.file_name,
            hit.multiscale.as_ref().unwrap().global_similarity.unwrap(),
            hit.similarity
        );
    }
    let labels = standard
        .results
        .iter()
        .map(|h| (h.image_path.clone(), h.file_name != "unrelated.png"))
        .collect();
    for (name, response) in [("Global", &standard), ("Weighted", &cold)] {
        let metrics =
            dinov2_engine::retrieval_evaluation::evaluate(&response.results, &labels, 3, 0.7)?;
        println!("Synthetic evaluation {name} (K=3, threshold=0.7): {metrics:?}");
    }
    config.strategy = ScoringStrategy::GlobalOnly;
    let baseline = retrieve_multiscale(
        &snapshot,
        &query,
        &model,
        &cache,
        &options,
        &config,
        &mut memory,
        |_| {},
    )?;
    assert_eq!(
        baseline
            .multiscale
            .as_ref()
            .unwrap()
            .cache
            .new_multiscale_embeddings,
        0
    );
    for (a, b) in standard.results.iter().zip(&baseline.results) {
        assert_eq!(a.image_path, b.image_path);
        assert_eq!(a.similarity, b.similarity);
    }
    config.strategy = ScoringStrategy::Balanced;
    config.weights = [1., 2., 3., 4.];
    let warm = retrieve_multiscale(
        &snapshot,
        &query,
        &model,
        &cache,
        &options,
        &config,
        &mut memory,
        |_| {},
    )?;
    assert_eq!(
        warm.multiscale
            .as_ref()
            .unwrap()
            .cache
            .new_multiscale_embeddings,
        0
    );
    println!(
        "Warm balanced: {} ms; cache {:?}",
        warm.elapsed_ms,
        warm.multiscale.as_ref().unwrap().cache
    );
    let prepared = prepare_multiscale(
        &snapshot,
        &model,
        &cache,
        &config,
        &mut FeatureMemory::default(),
        |_| {},
    )?;
    assert_eq!(prepared.processed, 4);
    assert_eq!(prepared.failed, 0);
    assert_eq!(prepared.cache.new_multiscale_embeddings, 0);
    let excluded = RetrievalOptions {
        exclude_exact_duplicates: true,
        limit: Some(2),
        ..options.clone()
    };
    let filtered = retrieve_multiscale(
        &snapshot,
        &query,
        &model,
        &cache,
        &excluded,
        &config,
        &mut memory,
        |_| {},
    )?;
    assert_eq!(filtered.total_candidates, 3);
    assert_eq!(filtered.results.len(), 2);
    assert!(filtered.results.iter().all(|h| !h.is_exact_duplicate));
    std::fs::remove_file(collection.join("upper.png"))?;
    RgbImage::from_pixel(100, 160, Rgb([42, 50, 90])).save(collection.join("resized.png"))?;
    let changed = retrieve_multiscale(
        &snapshot,
        &query,
        &model,
        &cache,
        &options,
        &config,
        &mut memory,
        |_| {},
    )?;
    assert_eq!(changed.total_candidates, 2);
    assert_eq!(changed.warnings.len(), 2);
    Ok(())
}
