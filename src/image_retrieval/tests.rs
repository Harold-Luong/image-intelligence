use super::*;
use crate::folder_scan::index_folder;
use std::cell::Cell;

fn vector(angle: f32) -> Vec<f32> {
    let mut v = vec![0.; 384];
    v[0] = angle.to_radians().cos();
    v[1] = angle.to_radians().sin();
    v
}
fn options(threshold: Option<f32>, limit: Option<usize>) -> RetrievalOptions {
    RetrievalOptions {
        threshold,
        limit,
        exclude_query: false,
        exclude_exact_duplicates: false,
    }
}
fn rank(
    values: &[(&str, Vec<f32>, &str)],
    opts: RetrievalOptions,
) -> (usize, usize, Vec<RetrievalHit>) {
    rank_candidates(
        QueryEmbedding {
            path: Path::new("query.png"),
            embedding: &vector(0.),
            hash: "query",
        },
        values.iter().map(|(p, v, h)| RetrievalCandidate {
            path: Path::new(p),
            embedding: v,
            hash: h,
        }),
        &opts,
    )
    .unwrap()
}

#[test]
fn identical_normalized_vectors() {
    let r = rank(&[("a.png", vector(0.), "same")], options(Some(1.), None));
    assert_eq!(r.2[0].similarity, 1.);
    assert!(
        !r.2[0].is_exact_duplicate,
        "cosine one does not imply byte equality"
    );
}
#[test]
fn orthogonal_vectors() {
    let mut v = vec![0.; 384];
    v[1] = 1.;
    let r = rank(&[("a.png", v, "x")], options(Some(0.), None));
    assert_eq!(r.2[0].similarity, 0.);
}
#[test]
fn descending_similarity_ordering() {
    let r = rank(
        &[
            ("a.png", vector(60.), "a"),
            ("b.png", vector(0.), "b"),
            ("c.png", vector(30.), "c"),
        ],
        options(None, Some(10)),
    );
    assert_eq!(
        r.2.iter()
            .map(|h| h.image_path.as_str())
            .collect::<Vec<_>>(),
        ["b.png", "c.png", "a.png"]
    );
    assert_eq!(r.2.iter().map(|h| h.rank).collect::<Vec<_>>(), [1, 2, 3]);
}
#[test]
fn threshold_filtering_includes_boundary() {
    let r = rank(
        &[("a.png", vector(0.), "a"), ("b.png", vector(60.), "b")],
        options(Some(1.), None),
    );
    assert_eq!((r.0, r.1, r.2.len()), (2, 1, 1));
}
#[test]
fn top_k_filtering_preserves_total_matches() {
    let r = rank(
        &[("a.png", vector(0.), "a"), ("b.png", vector(180.), "b")],
        options(None, Some(1)),
    );
    assert_eq!((r.0, r.1, r.2.len()), (2, 2, 1));
}
#[test]
fn combined_threshold_and_top_k() {
    let r = rank(
        &[
            ("a.png", vector(0.), "a"),
            ("b.png", vector(30.), "b"),
            ("c.png", vector(90.), "c"),
        ],
        options(Some(0.7), Some(1)),
    );
    assert_eq!((r.0, r.1, r.2.len()), (3, 2, 1));
}
#[test]
fn equal_scores_use_path_order_independent_of_input() {
    let mut data = vec![("z.png", vector(0.), "z"), ("a.png", vector(0.), "a")];
    let a = rank(&data, options(None, Some(1)));
    data.reverse();
    let b = rank(&data, options(None, Some(1)));
    assert_eq!(a.2[0].image_path, "a.png");
    assert_eq!(a.2[0].image_path, b.2[0].image_path);
}
#[test]
fn empty_candidates() {
    let r = rank(&[], options(None, Some(10)));
    assert_eq!((r.0, r.1, r.2.len()), (0, 0, 0));
}
#[test]
fn invalid_query_embeddings_are_errors() {
    for bad in [
        vec![],
        vec![1.; 2],
        vec![0.; 384],
        vec![f32::NAN; 384],
        vec![1.; 384],
        vec![f32::INFINITY; 384],
    ] {
        assert!(
            rank_candidates(
                QueryEmbedding {
                    path: Path::new("q"),
                    embedding: &bad,
                    hash: "q"
                },
                [],
                &RetrievalOptions::default()
            )
            .is_err()
        );
    }
}
#[test]
fn invalid_candidate_dimensions_are_errors() {
    assert!(
        rank_candidates(
            QueryEmbedding {
                path: Path::new("q"),
                embedding: &vector(0.),
                hash: "q"
            },
            [RetrievalCandidate {
                path: Path::new("a"),
                embedding: &[1.],
                hash: "a"
            }],
            &RetrievalOptions::default()
        )
        .is_err()
    );
}
#[test]
fn invalid_thresholds_and_modes() {
    for t in [-1.1, 1.1, f32::NAN, f32::INFINITY] {
        assert!(options(Some(t), None).validate().is_err());
    }
    assert!(options(None, None).validate().is_err());
}
#[test]
fn invalid_or_zero_limit() {
    for k in [0, 501, usize::MAX] {
        assert!(options(None, Some(k)).validate().is_err());
    }
}
#[test]
fn exclude_query_path_without_excluding_its_copies() {
    let mut opts = options(None, Some(10));
    opts.exclude_query = true;
    let r = rank(
        &[
            ("query.png", vector(0.), "query"),
            ("copy.png", vector(0.), "query"),
        ],
        opts,
    );
    assert_eq!(r.2.len(), 1);
    assert_eq!(r.2[0].image_path, "copy.png");
    assert!(r.2[0].is_exact_duplicate);
}
#[test]
fn exclude_sha_duplicates_without_excluding_visual_matches() {
    let mut opts = options(None, Some(10));
    opts.exclude_exact_duplicates = true;
    let r = rank(
        &[
            ("copy.png", vector(0.), "query"),
            ("similar.png", vector(0.), "other"),
        ],
        opts,
    );
    assert_eq!(r.2.len(), 1);
    assert_eq!(r.2[0].image_path, "similar.png");
}
#[test]
fn returns_both_matches_even_when_they_are_not_mutually_similar() {
    let a = vector(0.9f32.acos().to_degrees());
    let mut c = vec![0.; 384];
    c[0] = 0.85;
    c[1] = (0.6 - 0.9 * 0.85) / a[1];
    c[2] = (1. - c[0] * c[0] - c[1] * c[1]).sqrt();
    assert!((cosine_similarity(&a, &c) - 0.6).abs() < 1e-6);
    let r = rank(
        &[("a.png", a, "a"), ("c.png", c, "c")],
        options(Some(0.8), None),
    );
    assert_eq!(r.2.len(), 2);
}

struct Fixture {
    dir: tempfile::TempDir,
    model: PathBuf,
    cache: PathBuf,
    root: PathBuf,
    snapshot: ScanSnapshot,
}
fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let model = dir.path().join("model.onnx");
    std::fs::write(&model, b"fake model: inference must not run").unwrap();
    let root = dir.path().join("collection");
    std::fs::create_dir(&root).unwrap();
    let cache = dir.path().join("embeddings.db");
    let db = EmbeddingCache::new(&cache, &model).unwrap();
    for (i, angle) in [0., 30., 90.].into_iter().enumerate() {
        let path = root.join(format!("{i}.png"));
        image::RgbImage::from_pixel(10, 10, image::Rgb([i as u8, 20, 30]))
            .save(&path)
            .unwrap();
        db.put(&sha256_file(&path).unwrap(), &vector(angle))
            .unwrap();
    }
    std::fs::copy(root.join("0.png"), root.join("copy.png")).unwrap();
    let snapshot = index_folder(&root, &model, &cache, |_| {}).unwrap();
    assert_eq!(snapshot.collection_info().cache_hits, 4);
    Fixture {
        dir,
        model,
        cache,
        root,
        snapshot,
    }
}
#[test]
fn cached_query_reuse_and_collection_scope() {
    let f = fixture();
    let unrelated = f.dir.path().join("unrelated.png");
    image::RgbImage::new(11, 11).save(&unrelated).unwrap();
    EmbeddingCache::new(&f.cache, &f.model)
        .unwrap()
        .put(&sha256_file(&unrelated).unwrap(), &vector(0.))
        .unwrap();
    let r = retrieve_with(
        &f.snapshot,
        &f.root.join("0.png"),
        &f.model,
        &f.cache,
        &RetrievalOptions::default(),
        |_| panic!("cache should be used"),
    )
    .unwrap();
    assert!(r.query_cache_hit);
    assert_eq!(r.total_indexed, 4);
    assert_eq!(r.total_matches, 2);
    assert!(
        r.results
            .iter()
            .all(|h| Path::new(&h.image_path).starts_with(f.root.canonicalize().unwrap()))
    );
}
#[test]
fn repeated_external_queries_reuse_sqlite_without_inference() {
    let f = fixture();
    let query = f.dir.path().join("external.png");
    image::RgbImage::new(12, 12).save(&query).unwrap();
    let calls = Cell::new(0);
    let a = retrieve_with(
        &f.snapshot,
        &query,
        &f.model,
        &f.cache,
        &RetrievalOptions::default(),
        |_| {
            calls.set(calls.get() + 1);
            Ok(vector(0.))
        },
    )
    .unwrap();
    let b = retrieve_with(
        &f.snapshot,
        &query,
        &f.model,
        &f.cache,
        &options(None, Some(1)),
        |_| {
            calls.set(calls.get() + 1);
            Ok(vector(0.))
        },
    )
    .unwrap();
    assert!(!a.query_cache_hit);
    assert!(b.query_cache_hit);
    assert_eq!(calls.get(), 1);
    assert_eq!(b.returned_results, 1);
}
#[test]
fn missing_and_modified_candidates_are_skipped_with_warnings() {
    let f = fixture();
    std::fs::remove_file(f.root.join("1.png")).unwrap();
    std::fs::write(f.root.join("2.png"), b"modified corrupt candidate").unwrap();
    let r = retrieve_with(
        &f.snapshot,
        &f.root.join("0.png"),
        &f.model,
        &f.cache,
        &options(None, Some(10)),
        |_| panic!("no inference"),
    )
    .unwrap();
    assert_eq!(r.warnings.len(), 2);
    assert_eq!(r.total_candidates, 2);
    assert_eq!(r.total_indexed, 4);
}
#[test]
fn renamed_files_require_reindex_but_reuse_content_cache() {
    let f = fixture();
    std::fs::rename(f.root.join("1.png"), f.root.join("renamed.png")).unwrap();
    let old = retrieve_with(
        &f.snapshot,
        &f.root.join("0.png"),
        &f.model,
        &f.cache,
        &options(None, Some(10)),
        |_| panic!("no inference"),
    )
    .unwrap();
    assert_eq!(old.warnings.len(), 1);
    let fresh = index_folder(&f.root, &f.model, &f.cache, |_| {}).unwrap();
    assert_eq!(fresh.collection_info().inferred, 0);
    assert_eq!(fresh.collection_info().cache_hits, 4);
    let r = retrieve_with(
        &fresh,
        &f.root.join("0.png"),
        &f.model,
        &f.cache,
        &options(None, Some(10)),
        |_| panic!("no inference"),
    )
    .unwrap();
    assert!(r.results.iter().any(|h| h.file_name == "renamed.png"));
}
#[test]
fn modified_query_uses_new_embedding_and_invalid_queries_fail() {
    let f = fixture();
    let query = f.dir.path().join("query.png");
    std::fs::copy(f.root.join("0.png"), &query).unwrap();
    image::RgbImage::new(18, 18).save(&query).unwrap();
    let r = retrieve_with(
        &f.snapshot,
        &query,
        &f.model,
        &f.cache,
        &RetrievalOptions::default(),
        |_| Ok(vector(30.)),
    )
    .unwrap();
    assert!(!r.query_cache_hit);
    assert_eq!(r.query_width, 18);
    std::fs::write(&query, b"corrupt").unwrap();
    assert!(
        retrieve_with(
            &f.snapshot,
            &query,
            &f.model,
            &f.cache,
            &RetrievalOptions::default(),
            |_| panic!("invalid query must not infer")
        )
        .is_err()
    );
    assert!(
        retrieve_with(
            &f.snapshot,
            &f.dir.path().join("missing.png"),
            &f.model,
            &f.cache,
            &RetrievalOptions::default(),
            |_| panic!("missing query")
        )
        .is_err()
    );
}
#[test]
fn model_change_rejects_old_snapshot() {
    let f = fixture();
    std::fs::write(&f.model, b"changed model").unwrap();
    let e = retrieve_with(
        &f.snapshot,
        &f.root.join("0.png"),
        &f.model,
        &f.cache,
        &RetrievalOptions::default(),
        |_| panic!("old snapshot"),
    )
    .unwrap_err();
    assert!(
        e.to_string()
            .contains("Model or preprocessing version changed")
    );
}
#[test]
fn empty_snapshot_reports_missing_collection() {
    let mut f = fixture();
    f.snapshot.features.clear();
    assert!(
        retrieve_with(
            &f.snapshot,
            &f.root.join("0.png"),
            &f.model,
            &f.cache,
            &RetrievalOptions::default(),
            |_| panic!("empty snapshot")
        )
        .unwrap_err()
        .to_string()
        .contains("No indexed")
    );
}

#[test]
fn shared_index_preserves_strict_clustering_and_reuses_cache() {
    let f = fixture();
    let (groups, snapshot) =
        crate::folder_scan::scan_folder(&f.root, &f.model, &f.cache, 0.8, |_| {}).unwrap();
    assert_eq!(
        (groups.cache_hits, groups.inferred, groups.processed),
        (4, 0, 4)
    );
    assert_eq!(
        groups.groups.iter().map(|g| g.images.len()).sum::<usize>(),
        4
    );
    for group in &groups.groups {
        if let Some(minimum) = group.minimum_similarity {
            assert!(minimum >= 0.8);
        }
        if let Some(matrix) = &group.similarity_matrix {
            for i in 0..matrix.len() {
                assert_eq!(matrix[i][i], 1.);
                for j in 0..matrix.len() {
                    assert_eq!(matrix[i][j], matrix[j][i]);
                }
            }
        }
    }
    let stricter = snapshot.recluster(0.99).unwrap();
    assert!(stricter.groups.len() >= groups.groups.len());
    assert!(
        retrieve_with(
            &snapshot,
            &f.root.join("0.png"),
            &f.model,
            &f.cache,
            &RetrievalOptions::default(),
            |_| panic!("scanner snapshot cache must be reusable")
        )
        .unwrap()
        .query_cache_hit
    );
}

#[test]
fn one_index_supplies_grouping_retrieval_and_duplicate_detection() {
    let f = fixture();
    assert_eq!(f.snapshot.directory(), f.root.canonicalize().unwrap());
    assert_eq!(f.snapshot.image_paths().len(), 4);
    // A later file must not silently expand the collection used by duplicates.
    std::fs::copy(f.root.join("0.png"), f.root.join("later.png")).unwrap();
    let grouped = f.snapshot.recluster(0.8).unwrap();
    assert_eq!(grouped.processed, 4);
    let duplicates = crate::duplicates::scan_duplicate_paths(
        f.snapshot.directory(),
        f.snapshot.image_paths(),
        1,
        |_| {},
    )
    .unwrap();
    assert_eq!(duplicates.report.scanned, 4);
    assert!(
        duplicates
            .report
            .groups
            .iter()
            .flat_map(|g| &g.files)
            .all(|file| !file.path.ends_with("later.png"))
    );
    let found = retrieve_with(
        &f.snapshot,
        &f.root.join("0.png"),
        &f.model,
        &f.cache,
        &options(None, Some(100)),
        |_| panic!("shared vectors must be reused"),
    )
    .unwrap();
    assert_eq!(found.total_indexed, 4);
    assert_eq!(found.total_candidates, 4);
}

#[test]
fn index_retains_empty_folder_and_500_image_safeguards() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("images");
    std::fs::create_dir(&root).unwrap();
    let model = temp.path().join("missing-model");
    let cache = temp.path().join("cache.db");
    assert!(
        index_folder(&root, &model, &cache, |_| {})
            .err()
            .unwrap()
            .to_string()
            .contains("No images")
    );
    for i in 0..501 {
        std::fs::write(root.join(format!("{i}.png")), b"not decoded").unwrap();
    }
    assert!(
        index_folder(&root, &model, &cache, |_| {})
            .err()
            .unwrap()
            .to_string()
            .contains("500")
    );
    assert!(
        !cache.exists(),
        "discovery must reject before opening cache/model"
    );
}
