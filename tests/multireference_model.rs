use dinov2_engine::{
    folder_scan::index_folder,
    image_retrieval::{RetrievalOptions, retrieve_similar_images},
    multireference_retrieval::{MultiReferenceOptions, retrieve_multireference},
    multiscale::FeatureMemory,
    multiscale_retrieval::retrieve_multiscale,
    reference_fusion::FusionMode,
    search_control::{SearchCancellation, SearchCancelled},
};
use image::{Rgb, RgbImage, imageops};
use std::path::PathBuf;

#[test]
#[ignore = "requires local DINOv2 ONNX model; run release with --ignored --nocapture"]
fn real_model_multireference_parity_cache_modes_and_cancellation() -> anyhow::Result<()> {
    let model = std::env::var_os("DINO_MODEL")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("models/dinov2-small.onnx")
        });
    let temp = tempfile::tempdir()?;
    let directory = temp.path().join("images");
    std::fs::create_dir(&directory)?;
    let original = RgbImage::from_fn(200, 320, |x, y| {
        if (60..140).contains(&x) {
            Rgb([230, (y / 2) as u8, 50])
        } else {
            Rgb([30, (x / 2) as u8, (y / 2) as u8])
        }
    });
    let query = temp.path().join("query.png");
    original.save(&query)?;
    let crop = temp.path().join("crop.png");
    imageops::crop_imm(&original, 0, 0, 200, 208)
        .to_image()
        .save(&crop)?;
    std::fs::copy(&query, directory.join("copy.png"))?;
    imageops::resize(&original, 100, 160, imageops::FilterType::CatmullRom)
        .save(directory.join("resized.png"))?;
    RgbImage::from_fn(200, 320, |x, y| {
        if (x / 16 + y / 16) % 2 == 0 {
            Rgb([255, 255, 255])
        } else {
            Rgb([0, 0, 0])
        }
    })
    .save(directory.join("other.png"))?;
    let cache = temp.path().join("cache.db");
    let snapshot = index_folder(&directory, &model, &cache, |_| {})?;
    let options = RetrievalOptions {
        threshold: None,
        limit: Some(500),
        ..Default::default()
    };
    let paths = vec![query.clone(), crop];
    let config = MultiReferenceOptions {
        multiscale: Some(Default::default()),
        ..Default::default()
    };
    let mut memory = FeatureMemory::default();
    let cold = retrieve_multireference(
        &snapshot,
        &paths,
        &model,
        &cache,
        &options,
        &config,
        &mut memory,
        &Default::default(),
        |_| {},
    )?;
    assert!(
        cold.retrieval.warnings.is_empty(),
        "{:?}",
        cold.retrieval.warnings
    );
    assert_eq!(cold.multi_reference.references.len(), 2);
    assert!(cold.multi_reference.cache.new_multiscale_embeddings > 0);
    println!(
        "Cold multi-reference: {} ms, {:?}",
        cold.retrieval.elapsed_ms, cold.multi_reference.cache
    );
    for mode in [
        FusionMode::Max,
        FusionMode::Average,
        FusionMode::Centroid,
        FusionMode::Hybrid,
    ] {
        let mut changed = config.clone();
        changed.mode = mode;
        changed.weights.max_weight = 7.;
        let warm = retrieve_multireference(
            &snapshot,
            &paths,
            &model,
            &cache,
            &options,
            &changed,
            &mut memory,
            &Default::default(),
            |_| {},
        )?;
        assert_eq!(
            warm.multi_reference.cache.new_global_embeddings
                + warm.multi_reference.cache.new_multiscale_embeddings,
            0
        );
        assert_eq!(warm.retrieval.results.len(), 3);
        println!(
            "Warm {mode:?}: {} ms, {:?}",
            warm.retrieval.elapsed_ms, warm.multi_reference.cache
        );
    }
    let sqlite = retrieve_multireference(
        &snapshot,
        &paths,
        &model,
        &cache,
        &options,
        &config,
        &mut Default::default(),
        &Default::default(),
        |_| {},
    )?;
    assert_eq!(
        sqlite.multi_reference.cache.new_multiscale_embeddings
            + sqlite.multi_reference.cache.new_global_embeddings,
        0
    );
    let standard = retrieve_similar_images(&snapshot, &query, &model, &cache, &options)?;
    let single = retrieve_multireference(
        &snapshot,
        &paths[..1],
        &model,
        &cache,
        &options,
        &Default::default(),
        &mut memory,
        &Default::default(),
        |_| {},
    )?;
    assert_eq!(
        standard
            .results
            .iter()
            .map(|h| (&h.image_path, h.similarity))
            .collect::<Vec<_>>(),
        single
            .retrieval
            .results
            .iter()
            .map(|h| (&h.image_path, h.similarity))
            .collect::<Vec<_>>()
    );
    let old = retrieve_multiscale(
        &snapshot,
        &query,
        &model,
        &cache,
        &options,
        config.multiscale.as_ref().unwrap(),
        &mut memory,
        |_| {},
    )?;
    let single_ms = retrieve_multireference(
        &snapshot,
        &paths[..1],
        &model,
        &cache,
        &options,
        &config,
        &mut memory,
        &Default::default(),
        |_| {},
    )?;
    assert_eq!(
        old.results
            .iter()
            .map(|h| (&h.image_path, h.similarity))
            .collect::<Vec<_>>(),
        single_ms
            .retrieval
            .results
            .iter()
            .map(|h| (&h.image_path, h.similarity))
            .collect::<Vec<_>>()
    );
    let excluded = retrieve_multireference(
        &snapshot,
        &paths,
        &model,
        &cache,
        &RetrievalOptions {
            exclude_exact_duplicates: true,
            ..options.clone()
        },
        &config,
        &mut memory,
        &Default::default(),
        |_| {},
    )?;
    assert_eq!(excluded.retrieval.total_candidates, 2);
    let token = SearchCancellation::default();
    let signal = token.clone();
    let cancelled = retrieve_multireference(
        &snapshot,
        &paths,
        &model,
        &cache,
        &options,
        &config,
        &mut memory,
        &token,
        |p| {
            if p.phase == "similarity" {
                signal.cancel();
            }
        },
    );
    assert!(
        cancelled
            .unwrap_err()
            .downcast_ref::<SearchCancelled>()
            .is_some()
    );
    // Recover after cancellation; valid cached work is preserved.
    let recovered = retrieve_multireference(
        &snapshot,
        &paths,
        &model,
        &cache,
        &options,
        &config,
        &mut memory,
        &Default::default(),
        |_| {},
    )?;
    assert_eq!(recovered.multi_reference.cache.new_multiscale_embeddings, 0);
    Ok(())
}
