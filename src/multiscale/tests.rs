use super::*;
use crate::{
    embedding_cache::sha256_file,
    image_retrieval::{RetrievalHit, RetrievalOptions},
    multiscale_retrieval::finish_ranking,
    multiscale_similarity::*,
};
use std::cell::Cell;

fn vector(index: usize) -> Vec<f32> {
    let mut v = vec![0.; 384];
    v[index] = 1.;
    v
}
fn features(indices: [usize; 4]) -> MultiScaleFeatures {
    ImageView::ALL
        .into_iter()
        .zip(indices)
        .map(|(v, i)| (v, Arc::new(vector(i))))
        .collect()
}
#[test]
fn views_handle_aspect_ratios_and_tiny_images() {
    for (w, h) in [
        (400, 200),
        (200, 400),
        (224, 224),
        (1, 1),
        (1, 9),
        (9, 1),
        (3, 5),
    ] {
        let image = RgbImage::from_pixel(w, h, Rgb([230, 50, 20]));
        for view in ImageView::ALL {
            let rendered = render_view(&image, view).unwrap();
            assert_eq!(rendered.dimensions(), (224, 224));
            let tensor = preprocess::normalize(&rendered);
            assert_eq!(tensor.len(), 3 * 224 * 224);
            assert!(tensor.iter().all(|v| v.is_finite()));
            let g = view_geometry(w, h, view).unwrap();
            assert!(g.source_region[2] > 0 && g.source_region[3] > 0);
            assert!(g.source_region[1] + g.source_region[3] <= h);
            if view != ImageView::Global {
                assert_eq!(g.padding[0] + g.resized_size[0] + g.padding[2], 224);
                assert_eq!(g.padding[1] + g.resized_size[1] + g.padding[3], 224);
            }
        }
    }
    assert!(view_geometry(0, 1, ImageView::FullImage).is_err());
}
#[test]
fn full_view_preserves_edges_and_letterboxes() {
    let image = RgbImage::from_fn(400, 200, |x, _| {
        if x < 200 {
            Rgb([255, 0, 0])
        } else {
            Rgb([0, 0, 255])
        }
    });
    let g = view_geometry(400, 200, ImageView::FullImage).unwrap();
    assert_eq!(g.resized_size, [224, 112]);
    assert_eq!(g.padding, [0, 56, 0, 56]);
    let v = render_view(&image, ImageView::FullImage).unwrap();
    assert_eq!(v.get_pixel(0, 0), &Rgb([124, 116, 104]));
    assert_eq!(v.get_pixel(0, 100), &Rgb([255, 0, 0]));
    assert_eq!(v.get_pixel(223, 100), &Rgb([0, 0, 255]));
}
#[test]
fn upper_lower_use_overlapping_source_regions() {
    assert_eq!(
        view_geometry(100, 100, ImageView::UpperRegion)
            .unwrap()
            .source_region,
        [0, 0, 100, 65]
    );
    assert_eq!(
        view_geometry(100, 100, ImageView::LowerRegion)
            .unwrap()
            .source_region,
        [0, 35, 100, 65]
    );
    assert_eq!(
        view_geometry(1, 1, ImageView::LowerRegion)
            .unwrap()
            .source_region,
        [0, 0, 1, 1]
    );
    let image = RgbImage::from_fn(100, 100, |_, y| Rgb([y as u8, 0, 0]));
    let upper = render_view(&image, ImageView::UpperRegion).unwrap();
    let lower = render_view(&image, ImageView::LowerRegion).unwrap();
    assert!(upper.get_pixel(112, 112)[0] < lower.get_pixel(112, 112)[0]);
}
#[test]
fn global_pixels_and_tensor_match_legacy_pipeline() {
    for (w, h) in [(137, 263), (301, 111), (224, 224), (1, 1)] {
        let image = RgbImage::from_fn(w, h, |x, y| Rgb([(x % 256) as u8, (y % 256) as u8, 33]));
        let scale = 256.0 / w.min(h) as f64;
        let (nw, nh) = ((w as f64 * scale) as u32, (h as f64 * scale) as u32);
        let resized = imageops::resize(&image, nw, nh, FilterType::CatmullRom);
        let old = imageops::crop_imm(&resized, (nw - 224) / 2, (nh - 224) / 2, 224, 224).to_image();
        assert_eq!(render_view(&image, ImageView::Global).unwrap(), old);
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("image.png");
        image.save(&path).unwrap();
        assert_eq!(
            preprocess::preprocess(&path).unwrap(),
            preprocess::normalize(&old)
        );
    }
}
#[test]
fn same_view_weights_and_normalization() {
    let q = features([0, 0, 0, 0]);
    let c = features([0, 1, 0, 1]);
    let mut opts = MultiScaleOptions::default();
    let score = compare_features(&q, &c, &opts).unwrap();
    assert!((score.final_similarity - 0.55).abs() < 1e-6);
    assert_eq!(score.full_image_similarity, Some(0.));
    opts.weights = [30., 30., 25., 15.];
    assert!((compare_features(&q, &c, &opts).unwrap().final_similarity - 0.55).abs() < 1e-6);
    opts.full_image = false;
    assert!((compare_features(&q, &c, &opts).unwrap().final_similarity - 55. / 70.).abs() < 1e-6);
}
#[test]
fn cross_view_is_permitted_only_between_full_and_regions() {
    let q = features([3, 1, 0, 2]);
    let c = features([4, 0, 1, 5]);
    let mut opts = MultiScaleOptions {
        strategy: ScoringStrategy::MaximumSimilarity,
        ..Default::default()
    };
    let score = compare_features(&q, &c, &opts).unwrap();
    assert_eq!(score.final_similarity, 1.);
    assert_eq!(score.best_cross_view_similarity, Some(1.));
    assert_eq!(score.best_match.query_view, ImageView::FullImage);
    assert_eq!(score.best_match.candidate_view, ImageView::UpperRegion);
    assert_eq!(score.comparisons.len(), 8);
    opts.cross_view = false;
    assert_eq!(
        compare_features(&q, &c, &opts).unwrap().final_similarity,
        0.
    );
}
#[test]
fn balanced_limits_single_region_and_documents_formula() {
    let q = features([0, 0, 0, 0]);
    let c = features([1, 1, 0, 1]);
    let opts = MultiScaleOptions {
        strategy: ScoringStrategy::Balanced,
        ..Default::default()
    };
    assert!((compare_features(&q, &c, &opts).unwrap().final_similarity - 0.3).abs() < 1e-6);
}
#[test]
fn invalid_or_missing_views_are_flagged_not_zeroed() {
    let q = features([0, 0, 0, 0]);
    let mut c = features([0, 0, 0, 0]);
    c.remove(&ImageView::FullImage);
    c.insert(ImageView::UpperRegion, Arc::new(vec![f32::NAN; 384]));
    let score = compare_features(&q, &c, &MultiScaleOptions::default()).unwrap();
    assert!(score.degraded);
    assert_eq!(score.full_image_similarity, None);
    assert_eq!(score.upper_region_similarity, None);
    assert!((score.final_similarity - 1.).abs() < 1e-6);
    assert!((score.applied_weights[0] - 2. / 3.).abs() < 1e-6);
    assert_eq!(score.missing_candidate_views.len(), 2);
    assert!(
        compare_features(
            &MultiScaleFeatures::new(),
            &c,
            &MultiScaleOptions::default()
        )
        .is_err()
    );
}
#[test]
fn rejects_bad_weights_and_no_positive_available_weight() {
    for weights in [
        [f32::NAN, 1., 1., 1.],
        [-1., 1., 1., 1.],
        [0.; 4],
        [f32::INFINITY, 1., 1., 1.],
    ] {
        assert!(
            MultiScaleOptions {
                weights,
                ..Default::default()
            }
            .validate()
            .is_err()
        );
    }
    let q = features([0, 0, 0, 0]);
    let mut c = features([0, 0, 0, 0]);
    c.remove(&ImageView::FullImage);
    assert!(
        compare_features(
            &q,
            &c,
            &MultiScaleOptions {
                weights: [0., 1., 0., 0.],
                ..Default::default()
            }
        )
        .is_err()
    );
    let huge = MultiScaleOptions {
        weights: [f32::MAX; 4],
        ..Default::default()
    };
    assert_eq!(
        compare_features(&q, &q, &huge).unwrap().final_similarity,
        1.
    );
}
#[test]
fn global_only_and_negative_similarity_preserve_baseline() {
    let q = features([0, 0, 0, 0]);
    let mut c = features([0, 0, 0, 0]);
    let mut v = vector(0);
    v[0] = -1.;
    c.insert(ImageView::Global, Arc::new(v));
    let opts = MultiScaleOptions {
        strategy: ScoringStrategy::GlobalOnly,
        ..Default::default()
    };
    assert_eq!(
        compare_features(&q, &c, &opts).unwrap().final_similarity,
        -1.
    );
}
fn hit(path: &str, score: f32) -> RetrievalHit {
    RetrievalHit {
        rank: 0,
        image_path: path.into(),
        file_name: path.into(),
        similarity: score,
        is_exact_duplicate: false,
        multiscale: None,
    }
}
#[test]
fn ranking_is_deterministic_inclusive_and_topk_after_threshold() {
    let opts = RetrievalOptions {
        threshold: Some(0.5),
        limit: Some(1),
        ..Default::default()
    };
    let (n, hits) =
        finish_ranking(vec![hit("z", 0.5), hit("b", 0.49), hit("a", 0.5)], &opts).unwrap();
    assert_eq!(n, 2);
    assert_eq!(hits[0].image_path, "a");
    assert_eq!(hits[0].rank, 1);
}

#[test]
fn legacy_database_partial_hits_rename_and_memory_reuse() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let model = temp.path().join("model");
    std::fs::write(&model, b"fake model")?;
    let db = temp.path().join("cache.db");
    let path = temp.path().join("image.png");
    RgbImage::from_fn(100, 200, |x, y| Rgb([x as u8, y as u8, 33])).save(&path)?;
    let hash = sha256_file(&path)?;
    // Existing schema and global row, opened by the new implementation with no rewrite.
    let legacy = rusqlite::Connection::open(&db)?;
    legacy.execute_batch("CREATE TABLE embeddings (image_hash TEXT NOT NULL, model_key TEXT NOT NULL, dimensions INTEGER NOT NULL, vector BLOB NOT NULL, PRIMARY KEY(image_hash,model_key));")?;
    let legacy_key = format!("dinov2-small-cls-preprocess-v1:{}", sha256_file(&model)?);
    let bytes: Vec<u8> = vector(0).iter().flat_map(|v| v.to_le_bytes()).collect();
    legacy.execute(
        "INSERT INTO embeddings VALUES (?1,?2,384,?3)",
        rusqlite::params![hash, legacy_key, bytes],
    )?;
    drop(legacy);
    let cache = EmbeddingCache::new(&db, &model)?;
    assert_eq!(cache.model_key(), legacy_key);
    assert_eq!(cache.get(&hash)?, Some(vector(0)));
    cache.put_view(&hash, ImageView::FullImage, &vector(1))?;
    let calls = Cell::new(0);
    let mut memory = FeatureMemory::default();
    let mut stats = CacheStats::default();
    let mut warnings = vec![];
    let f = load_features(
        &path,
        &hash,
        &ImageView::ALL,
        &cache,
        &mut memory,
        &mut stats,
        |_| {
            calls.set(calls.get() + 1);
            Ok(vector(2))
        },
        |_| {},
        &mut warnings,
    )?;
    assert_eq!(f.len(), 4);
    assert_eq!(calls.get(), 2);
    assert_eq!(stats.global_cache_hits, 1);
    assert_eq!(stats.multiscale_cache_hits, 1);
    assert_eq!(cache.get(&hash)?, Some(vector(0)));
    assert!(warnings.is_empty());
    let renamed = temp.path().join("renamed.png");
    std::fs::rename(&path, &renamed)?;
    let mut stats = CacheStats::default();
    load_features(
        &renamed,
        &hash,
        &ImageView::ALL,
        &cache,
        &mut memory,
        &mut stats,
        |_| panic!("warm search must not infer"),
        |_| {},
        &mut warnings,
    )?;
    assert_eq!(stats.memory_hits, 4);
    let mut stats = CacheStats::default();
    memory.clear();
    load_features(
        &renamed,
        &hash,
        &ImageView::ALL,
        &cache,
        &mut memory,
        &mut stats,
        |_| panic!("persistent cache miss"),
        |_| {},
        &mut warnings,
    )?;
    assert_eq!(stats.multiscale_cache_hits, 3);
    assert_eq!(stats.memory_hits, 0);
    Ok(())
}
#[test]
fn identical_preprocessed_views_only_infer_once() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let model = temp.path().join("model");
    std::fs::write(&model, b"model")?;
    let path = temp.path().join("tiny.png");
    RgbImage::from_pixel(1, 1, Rgb([30, 40, 50])).save(&path)?;
    let hash = sha256_file(&path)?;
    let cache = EmbeddingCache::new(&temp.path().join("db"), &model)?;
    let mut stats = CacheStats::default();
    let mut warnings = vec![];
    let f = load_features(
        &path,
        &hash,
        &ImageView::ALL,
        &cache,
        &mut FeatureMemory::default(),
        &mut stats,
        |_| Ok(vector(0)),
        |_| {},
        &mut warnings,
    )?;
    assert_eq!(f.len(), 4);
    assert_eq!(
        stats.new_global_embeddings + stats.new_multiscale_embeddings,
        1
    );
    assert_eq!(stats.identical_views_reused, 3);
    Ok(())
}
#[test]
fn invalid_cached_view_is_rebuilt_and_inference_failure_is_explicit() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let model = temp.path().join("model");
    std::fs::write(&model, b"model")?;
    let path = temp.path().join("image.png");
    RgbImage::from_pixel(80, 100, Rgb([30, 40, 50])).save(&path)?;
    let hash = sha256_file(&path)?;
    let db = temp.path().join("db");
    let cache = EmbeddingCache::new(&db, &model)?;
    cache.put(&hash, &vector(0))?;
    cache.put_view(&hash, ImageView::FullImage, &vector(0))?;
    rusqlite::Connection::open(&db)?.execute(
        "UPDATE embeddings SET vector=x'00' WHERE model_key=?1",
        [ImageView::FullImage.cache_key(cache.model_key())],
    )?;
    let mut warnings = vec![];
    let mut stats = CacheStats::default();
    let f = load_features(
        &path,
        &hash,
        &[ImageView::Global, ImageView::FullImage],
        &cache,
        &mut FeatureMemory::default(),
        &mut stats,
        |_| Ok(vec![0.; 384]),
        |_| {},
        &mut warnings,
    )?;
    assert_eq!(f.len(), 1);
    assert_eq!(warnings.len(), 1);
    assert_eq!(cache.get(&hash)?, Some(vector(0)));
    let f = load_features(
        &path,
        &hash,
        &[ImageView::Global, ImageView::FullImage],
        &cache,
        &mut FeatureMemory::default(),
        &mut stats,
        |_| Ok(vector(1)),
        |_| {},
        &mut warnings,
    )?;
    assert_eq!(f.len(), 2);
    assert_eq!(
        cache.get_view(&hash, ImageView::FullImage)?,
        Some(vector(1))
    );
    Ok(())
}
#[test]
fn changed_content_and_model_cannot_reuse_old_views() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let model = temp.path().join("model");
    std::fs::write(&model, b"model")?;
    let path = temp.path().join("image.png");
    RgbImage::from_pixel(20, 30, Rgb([1, 2, 3])).save(&path)?;
    let hash = sha256_file(&path)?;
    let db = temp.path().join("db");
    let cache = EmbeddingCache::new(&db, &model)?;
    let mut memory = FeatureMemory::default();
    let mut stats = CacheStats::default();
    let mut warnings = vec![];
    load_features(
        &path,
        &hash,
        &ImageView::ALL,
        &cache,
        &mut memory,
        &mut stats,
        |_| Ok(vector(0)),
        |_| {},
        &mut warnings,
    )?;
    std::fs::write(&model, b"new model")?;
    let changed = EmbeddingCache::new(&db, &model)?;
    let calls = Cell::new(0);
    load_features(
        &path,
        &hash,
        &ImageView::ALL,
        &changed,
        &mut memory,
        &mut stats,
        |_| {
            calls.set(calls.get() + 1);
            Ok(vector(1))
        },
        |_| {},
        &mut warnings,
    )?;
    assert!(calls.get() > 0);
    assert_ne!(cache.model_key(), changed.model_key());
    RgbImage::from_pixel(20, 30, Rgb([99, 2, 3])).save(&path)?;
    assert_ne!(hash, sha256_file(&path)?);
    assert!(
        load_features(
            &path,
            &hash,
            &ImageView::ALL,
            &changed,
            &mut FeatureMemory::default(),
            &mut stats,
            |_| panic!(),
            |_| {},
            &mut warnings
        )
        .is_ok(),
        "Fully cached loader does no IO; retrieval validates hashes separately"
    );
    let fresh = sha256_file(&path)?;
    assert!(changed.get_view(&fresh, ImageView::FullImage)?.is_none());
    Ok(())
}
