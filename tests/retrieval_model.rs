//! Optional end-to-end test using the installed ONNX model, never downloaded by the test.
use dinov2_engine::{
    folder_scan::index_folder,
    image_retrieval::{RetrievalOptions, retrieve_similar_images},
};
use image::{Rgb, RgbImage, imageops};
use std::{path::PathBuf, time::Instant};

#[test]
#[ignore = "requires models/dinov2-small.onnx; run explicitly with --ignored --nocapture"]
fn real_model_retrieval_and_persistent_cache() -> anyhow::Result<()> {
    let model = std::env::var_os("DINO_MODEL")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("models/dinov2-small.onnx")
        });
    anyhow::ensure!(
        model.is_file(),
        "Install the ONNX model before running this test"
    );
    let temp = tempfile::tempdir()?;
    let collection = temp.path().join("collection");
    std::fs::create_dir(&collection)?;
    let cache = temp.path().join("embeddings.db");
    let base = RgbImage::from_fn(320, 256, |x, y| {
        if (90..230).contains(&x) && (40..220).contains(&y) {
            Rgb([220, (y / 2) as u8, 40])
        } else {
            Rgb([(x / 2) as u8, 90, (y / 2 + 80) as u8])
        }
    });
    let query = collection.join("original.png");
    base.save(&query)?;
    std::fs::copy(&query, collection.join("copy.png"))?;
    imageops::resize(&base, 160, 128, imageops::FilterType::CatmullRom)
        .save(collection.join("resized.png"))?;
    imageops::resize(&base, 640, 512, imageops::FilterType::CatmullRom)
        .save(collection.join("upscaled.png"))?;
    imageops::crop_imm(&base, 40, 25, 240, 205)
        .to_image()
        .save(collection.join("cropped.png"))?;
    imageops::brighten(&base, 25).save(collection.join("color.png"))?;
    RgbImage::from_fn(320, 256, |x, y| {
        if (x / 16 + y / 16) % 2 == 0 {
            Rgb([250, 250, 250])
        } else {
            Rgb([20, 20, 20])
        }
    })
    .save(collection.join("unrelated.png"))?;

    let start = Instant::now();
    let snapshot = index_folder(&collection, &model, &cache, |_| {})?;
    println!("Cold index: {} ms", start.elapsed().as_millis());
    let info = snapshot.collection_info();
    assert_eq!(
        (
            info.indexed_images,
            info.inferred,
            info.cache_hits,
            info.failed
        ),
        (7, 6, 1, 0)
    );
    let options = RetrievalOptions {
        threshold: None,
        limit: Some(500),
        ..Default::default()
    };
    let response = retrieve_similar_images(&snapshot, &query, &model, &cache, &options)?;
    assert!(response.query_cache_hit);
    assert_eq!(response.total_candidates, 6);
    assert_eq!(response.returned_results, 6);
    assert!(
        response
            .results
            .windows(2)
            .all(|p| p[0].similarity >= p[1].similarity)
    );
    for hit in &response.results {
        println!(
            "{}: {:.6} (exact={})",
            hit.file_name, hit.similarity, hit.is_exact_duplicate
        );
        assert_eq!(hit.is_exact_duplicate, hit.file_name == "copy.png");
    }
    let copy = response
        .results
        .iter()
        .find(|r| r.is_exact_duplicate)
        .unwrap();
    assert!((copy.similarity - 1.).abs() < 0.0001);

    let external = temp.path().join("external.png");
    imageops::flip_horizontal(&base).save(&external)?;
    let first = retrieve_similar_images(&snapshot, &external, &model, &cache, &options)?;
    assert!(!first.query_cache_hit);
    let mut changed = options.clone();
    changed.threshold = Some(0.70);
    changed.limit = Some(2);
    let repeat = retrieve_similar_images(&snapshot, &external, &model, &cache, &changed)?;
    assert!(repeat.query_cache_hit);
    assert!(repeat.returned_results <= 2);
    println!(
        "External query: {} ms cold / {} ms cached",
        first.elapsed_ms, repeat.elapsed_ms
    );

    // A fresh snapshot/cache connection models restarting the application.
    let start = Instant::now();
    let reopened = index_folder(&collection, &model, &cache, |_| {})?;
    println!("Warm index: {} ms", start.elapsed().as_millis());
    assert_eq!(reopened.collection_info().inferred, 0);
    assert_eq!(reopened.collection_info().cache_hits, 7);
    let start = Instant::now();
    for _ in 0..5 {
        assert!(
            retrieve_similar_images(&reopened, &external, &model, &cache, &options)?
                .query_cache_hit
        );
    }
    println!(
        "Five warm searches: {} ms total",
        start.elapsed().as_millis()
    );
    Ok(())
}
