use super::*;
use crate::{
    folder_scan::index_folder, image_retrieval::retrieve_similar_images,
    multiscale_retrieval::retrieve_multiscale,
};
use image::{Rgb, RgbImage};

fn vector(angle: f32) -> Vec<f32> {
    let mut v = vec![0.; 384];
    v[0] = angle.cos();
    v[1] = angle.sin();
    v
}
struct Fixture {
    _temp: tempfile::TempDir,
    model: PathBuf,
    cache: PathBuf,
    refs: Vec<PathBuf>,
    snapshot: ScanSnapshot,
}
impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let model = temp.path().join("model.onnx");
        std::fs::write(&model, b"fake-model-no-inference-allowed").unwrap();
        let cache = temp.path().join("cache.db");
        let folder = temp.path().join("images");
        std::fs::create_dir(&folder).unwrap();
        let db = EmbeddingCache::new(&cache, &model).unwrap();
        let mut refs = Vec::new();
        for (i, angle) in [0., 1.2].iter().enumerate() {
            let path = temp.path().join(format!("reference{i}.png"));
            RgbImage::from_pixel(12, 10, Rgb([i as u8 * 70 + 10, 20, 30]))
                .save(&path)
                .unwrap();
            let hash = sha256_file(&path).unwrap();
            for view in ImageView::ALL {
                db.put_view(&hash, view, &vector(*angle)).unwrap();
            }
            refs.push(path);
        }
        std::fs::copy(&refs[0], folder.join("copy.png")).unwrap();
        for (i, angle) in [0.3, 0.6, 0.6, 2.8].iter().enumerate() {
            let path = folder.join(format!("candidate{i}.png"));
            RgbImage::from_pixel(12, 10, Rgb([100 + i as u8 * 30, 60, 80]))
                .save(&path)
                .unwrap();
            let hash = sha256_file(&path).unwrap();
            for view in ImageView::ALL {
                db.put_view(&hash, view, &vector(*angle)).unwrap();
            }
        }
        let snapshot = index_folder(&folder, &model, &cache, |_| {}).unwrap();
        Self {
            _temp: temp,
            model,
            cache,
            refs,
            snapshot,
        }
    }
    fn search(
        &self,
        paths: &[PathBuf],
        config: &MultiReferenceOptions,
        options: &RetrievalOptions,
        memory: &mut FeatureMemory,
    ) -> Result<MultiReferenceResponse> {
        retrieve_multireference(
            &self.snapshot,
            paths,
            &self.model,
            &self.cache,
            options,
            config,
            memory,
            &Default::default(),
            |_| {},
        )
    }
}
fn options() -> RetrievalOptions {
    RetrievalOptions {
        threshold: None,
        limit: Some(500),
        exclude_query: false,
        exclude_exact_duplicates: false,
    }
}
fn ranking(response: &RetrievalResponse) -> Vec<(&str, f32)> {
    response
        .results
        .iter()
        .map(|h| (h.image_path.as_str(), h.similarity))
        .collect()
}

#[test]
fn single_reference_exactly_preserves_standard_and_all_multiscale_strategies() {
    let f = Fixture::new();
    // Make regional scores differ from Global: catches the 0.8*multiscale+0.2*Global regression.
    let db = EmbeddingCache::new(&f.cache, &f.model).unwrap();
    db.put_view(
        &sha256_file(&f.refs[0]).unwrap(),
        ImageView::UpperRegion,
        &vector(2.),
    )
    .unwrap();
    let baseline =
        retrieve_similar_images(&f.snapshot, &f.refs[0], &f.model, &f.cache, &options()).unwrap();
    for mode in [
        FusionMode::Max,
        FusionMode::Average,
        FusionMode::Centroid,
        FusionMode::Hybrid,
    ] {
        let config = MultiReferenceOptions {
            mode,
            ..Default::default()
        };
        let result = f
            .search(&f.refs[..1], &config, &options(), &mut Default::default())
            .unwrap();
        assert_eq!(ranking(&baseline), ranking(&result.retrieval));
        assert!(result.multi_reference.single_reference_compatibility);
        assert!(result.multi_reference.applied_weights.is_none());
        for strategy in [
            ScoringStrategy::GlobalOnly,
            ScoringStrategy::WeightedAverage,
            ScoringStrategy::MaximumSimilarity,
            ScoringStrategy::Balanced,
        ] {
            let ms = MultiScaleOptions {
                strategy,
                ..Default::default()
            };
            let old = retrieve_multiscale(
                &f.snapshot,
                &f.refs[0],
                &f.model,
                &f.cache,
                &options(),
                &ms,
                &mut Default::default(),
                |_| {},
            )
            .unwrap();
            let new = f
                .search(
                    &f.refs[..1],
                    &MultiReferenceOptions {
                        multiscale: Some(ms),
                        ..config.clone()
                    },
                    &options(),
                    &mut Default::default(),
                )
                .unwrap();
            assert_eq!(ranking(&old), ranking(&new.retrieval));
        }
    }
}

#[test]
fn fusion_ranking_threshold_ties_and_cache_reuse_across_modes() {
    let f = Fixture::new();
    let mut memory = FeatureMemory::default();
    for mode in [
        FusionMode::Max,
        FusionMode::Average,
        FusionMode::Centroid,
        FusionMode::Hybrid,
    ] {
        let config = MultiReferenceOptions {
            mode,
            multiscale: Some(Default::default()),
            ..Default::default()
        };
        let response = f.search(&f.refs, &config, &options(), &mut memory).unwrap();
        assert_eq!(response.retrieval.total_candidates, 5);
        assert_eq!(response.multi_reference.cache.new_global_embeddings, 0);
        assert_eq!(response.multi_reference.cache.new_multiscale_embeddings, 0);
        let c = centroid(&[&vector(0.), &vector(1.2)]).unwrap().unwrap();
        for h in &response.retrieval.results {
            let feature = f
                .snapshot
                .features
                .iter()
                .find(|e| e.path.to_str() == Some(h.image_path.as_str()))
                .unwrap();
            let s = [
                cosine_similarity(&feature.embedding, &vector(0.)),
                cosine_similarity(&feature.embedding, &vector(1.2)),
            ];
            let expected = fuse(
                &s,
                Some(cosine_similarity(&feature.embedding, &c).clamp(-1., 1.)),
                applied_weights(mode, &config.weights, true).unwrap(),
            )
            .unwrap()
            .2;
            assert!((h.similarity - expected).abs() < 1e-6);
            assert_eq!(
                response.fusion_details[&h.image_path]
                    .reference_scores
                    .len(),
                2
            );
        }
        let a = response
            .retrieval
            .results
            .iter()
            .position(|h| h.file_name == "candidate1.png")
            .unwrap();
        let b = response
            .retrieval
            .results
            .iter()
            .position(|h| h.file_name == "candidate2.png")
            .unwrap();
        assert!(a < b);
        let cutoff = response.retrieval.results[1].similarity;
        let filtered = f
            .search(
                &f.refs,
                &config,
                &RetrievalOptions {
                    threshold: Some(cutoff),
                    limit: Some(1),
                    ..options()
                },
                &mut memory,
            )
            .unwrap();
        assert_eq!(filtered.retrieval.returned_results, 1);
        assert!(filtered.retrieval.total_matches >= 2);
        assert_eq!(filtered.fusion_details.len(), 1);
        assert_eq!(
            filtered.retrieval.results[0].image_path,
            response.retrieval.results[0].image_path
        );
    }
    assert!(
        f.search(&f.refs, &Default::default(), &options(), &mut memory)
            .unwrap()
            .multi_reference
            .cache
            .memory_hits
            > 0
    );
}

#[test]
fn duplicate_invalid_and_missing_references_do_not_reweight_queries() {
    let f = Fixture::new();
    let copy = f._temp.path().join("alias.png");
    std::fs::copy(&f.refs[0], &copy).unwrap();
    let broken = f._temp.path().join("broken.png");
    std::fs::write(&broken, b"not-an-image").unwrap();
    let paths = vec![
        f.refs[0].clone(),
        f.refs[0].clone(),
        copy,
        broken,
        f._temp.path().join("missing.png"),
        f.refs[1].clone(),
    ];
    let result = f
        .search(
            &paths,
            &Default::default(),
            &options(),
            &mut Default::default(),
        )
        .unwrap();
    assert_eq!(result.multi_reference.references.len(), 2);
    assert_eq!(result.multi_reference.rejected_references.len(), 4);
    let expected = f
        .search(
            &f.refs,
            &Default::default(),
            &options(),
            &mut Default::default(),
        )
        .unwrap();
    assert_eq!(ranking(&result.retrieval), ranking(&expected.retrieval));
    assert!(
        f.search(
            &[],
            &Default::default(),
            &options(),
            &mut Default::default()
        )
        .is_err()
    );
    assert!(
        f.search(
            &vec![f.refs[0].clone(); 21],
            &Default::default(),
            &options(),
            &mut Default::default()
        )
        .is_err()
    );
    assert!(
        f.search(
            &[f._temp.path().join("missing.png")],
            &Default::default(),
            &options(),
            &mut Default::default()
        )
        .is_err()
    );
    let reduced = f
        .search(
            &paths[..5],
            &Default::default(),
            &options(),
            &mut Default::default(),
        )
        .unwrap();
    assert!(reduced.multi_reference.single_reference_compatibility);
}

#[test]
fn all_reference_exclusions_and_degenerate_centroid() {
    let f = Fixture::new();
    let alias_paths = vec![f.refs[0].clone(), f.snapshot.directory.join("copy.png")];
    let alias_result = f
        .search(
            &alias_paths,
            &Default::default(),
            &RetrievalOptions {
                exclude_query: true,
                limit: Some(1),
                ..options()
            },
            &mut Default::default(),
        )
        .unwrap();
    assert!(alias_result.multi_reference.single_reference_compatibility);
    assert_eq!(alias_result.retrieval.total_candidates, 4);
    assert_eq!(alias_result.retrieval.total_matches, 4);
    assert_eq!(alias_result.retrieval.results.len(), 1);
    assert_ne!(alias_result.retrieval.results[0].file_name, "copy.png");
    let paths = vec![
        f.snapshot.directory.join("copy.png"),
        f.snapshot.directory.join("candidate0.png"),
    ];
    let result = f
        .search(
            &paths,
            &Default::default(),
            &RetrievalOptions {
                exclude_query: true,
                ..options()
            },
            &mut Default::default(),
        )
        .unwrap();
    assert_eq!(result.retrieval.total_candidates, 3);
    let result = f
        .search(
            &f.refs,
            &Default::default(),
            &RetrievalOptions {
                exclude_exact_duplicates: true,
                ..options()
            },
            &mut Default::default(),
        )
        .unwrap();
    assert_eq!(result.retrieval.total_candidates, 4);
    assert!(
        result
            .retrieval
            .results
            .iter()
            .all(|h| !h.is_exact_duplicate)
    );
    let db = EmbeddingCache::new(&f.cache, &f.model).unwrap();
    db.put(
        &sha256_file(&f.refs[1]).unwrap(),
        &vector(std::f32::consts::PI),
    )
    .unwrap();
    let result = f
        .search(
            &f.refs,
            &Default::default(),
            &options(),
            &mut Default::default(),
        )
        .unwrap();
    assert!(!result.multi_reference.centroid_available);
    assert!(
        result
            .fusion_details
            .values()
            .all(|d| d.centroid_similarity.is_none())
    );
    assert!((result.multi_reference.applied_weights.unwrap()[0] - 0.625).abs() < 1e-6);
    assert!(
        f.search(
            &f.refs,
            &MultiReferenceOptions {
                mode: FusionMode::Centroid,
                ..Default::default()
            },
            &options(),
            &mut Default::default()
        )
        .is_err()
    );
}

#[test]
fn cancellation_and_changed_files_never_publish_successful_partial_results() {
    let f = Fixture::new();
    for phase in ["references", "similarity"] {
        let token = SearchCancellation::default();
        let signal = token.clone();
        let result = retrieve_multireference(
            &f.snapshot,
            &f.refs,
            &f.model,
            &f.cache,
            &options(),
            &Default::default(),
            &mut Default::default(),
            &token,
            |p| {
                if p.phase == phase {
                    signal.cancel();
                }
            },
        );
        assert!(
            result
                .unwrap_err()
                .downcast_ref::<crate::search_control::SearchCancelled>()
                .is_some()
        );
    }
    let changed = f.refs[0].clone();
    let mut replaced = false;
    let result = retrieve_multireference(
        &f.snapshot,
        &f.refs,
        &f.model,
        &f.cache,
        &options(),
        &Default::default(),
        &mut Default::default(),
        &Default::default(),
        |p| {
            if p.phase == "similarity" && !replaced {
                std::fs::write(&changed, b"changed").unwrap();
                replaced = true;
            }
        },
    );
    assert!(result.is_err());
    std::fs::remove_file(f.snapshot.directory.join("candidate0.png")).unwrap();
    let result = f
        .search(
            &f.refs[1..],
            &Default::default(),
            &options(),
            &mut Default::default(),
        )
        .unwrap();
    assert_eq!(result.retrieval.total_candidates, 4);
    assert!(!result.retrieval.warnings.is_empty());
}
