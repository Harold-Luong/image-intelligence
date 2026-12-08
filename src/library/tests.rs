use super::*;
use tempfile::tempdir;

#[test]
fn face_only_membership_can_feed_duplicate_checks_without_a_dino_model() {
    let tmp = tempdir().unwrap();
    let images = tmp.path().join("images");
    std::fs::create_dir(&images).unwrap();
    for name in ["a.png", "b.png"] {
        std::fs::write(images.join(name), b"same content").unwrap();
    }
    let db = tmp.path().join("db");
    let store = LibraryStore::open(&db).unwrap();
    let config = IndexConfig {
        mode: "faces".into(),
        ..Default::default()
    };
    let id = store.start(&images, &config).unwrap();
    store.run(id, &[], complete, |_| {}).unwrap();
    let snapshot = store
        .visual_snapshot(&db, &tmp.path().join("absent.onnx"))
        .unwrap()
        .unwrap();
    assert_eq!(snapshot.collection_info().indexed_images, 0);
    let duplicates = crate::duplicates::scan_duplicate_paths(
        snapshot.directory(),
        snapshot.image_paths(),
        1,
        |_| {},
    )
    .unwrap();
    assert_eq!(duplicates.report.scanned, 2);
    assert_eq!(duplicates.report.groups.len(), 1);
}

#[test]
fn version_one_migration_backfills_counts_without_losing_history() {
    let tmp = tempdir().unwrap();
    let images = tmp.path().join("images");
    std::fs::create_dir(&images).unwrap();
    std::fs::write(images.join("a.png"), b"a").unwrap();
    let db = tmp.path().join("db");
    let store = LibraryStore::open(&db).unwrap();
    let scan = store.start(&images, &IndexConfig::default()).unwrap();
    store.run(scan, &[], complete, |_| {}).unwrap();
    store.db.execute_batch("DROP TRIGGER library_item_insert; DROP TRIGGER library_item_update; DROP TRIGGER library_item_delete;
        ALTER TABLE library_scans DROP COLUMN total; ALTER TABLE library_scans DROP COLUMN processed; ALTER TABLE library_scans DROP COLUMN failed;
        UPDATE ai_cache_migrations SET version=1 WHERE component='library';").unwrap();
    drop(store);
    let store = LibraryStore::open(&db).unwrap();
    let job = store.job(scan).unwrap();
    assert_eq!((job.total, job.processed, job.failed), (1, 1, 0));
    assert_eq!(store.active().unwrap().unwrap().scan_id, scan);
    assert_eq!(
        store.page(scan, "", 10, false).unwrap()[0].hash,
        digest(b"a")
    );
}

#[test]
fn status_connection_can_open_while_another_connection_holds_a_write_transaction() {
    let tmp = tempdir().unwrap();
    let db = tmp.path().join("db");
    let store = LibraryStore::open(&db).unwrap();
    let _face =
        crate::face_engine::cache::FaceCache::open(&db, &tmp.path().join("artifacts")).unwrap();
    let tx = store.db.unchecked_transaction().unwrap();
    tx.execute("INSERT INTO library_settings VALUES('test','value')", [])
        .unwrap();
    let other = LibraryStore::open(&db).unwrap();
    assert!(other.active().unwrap().is_none());
    let face =
        crate::face_engine::cache::FaceCache::open(&db, &tmp.path().join("artifacts")).unwrap();
    assert_eq!(face.status().unwrap().locations, 0);
    tx.rollback().unwrap();
}

#[test]
fn warm_visual_restore_uses_cache_without_loading_model_and_strict_rehashes_same_stamp() {
    let tmp = tempdir().unwrap();
    let images = tmp.path().join("images");
    let models = tmp.path().join("models");
    std::fs::create_dir(&images).unwrap();
    std::fs::create_dir(&models).unwrap();
    let source = images.join("a.bmp");
    image::RgbImage::new(16, 16).save(&source).unwrap();
    let model = models.join("dinov2-small.onnx");
    std::fs::write(&model, b"invalid model ensures no inference can succeed").unwrap();
    let db = tmp.path().join("db");
    let cache = crate::embedding_cache::EmbeddingCache::new(&db, &model).unwrap();
    let mut vector = vec![0.; 384];
    vector[0] = 1.;
    cache
        .put(
            &crate::embedding_cache::sha256_file(&source).unwrap(),
            &vector,
        )
        .unwrap();
    let store = LibraryStore::open(&db).unwrap();
    let mut config = IndexConfig::default();
    config.mode = "visual".into();
    let scan = store.start(&images, &config).unwrap();
    let mut engine = engine::IndexEngine::new(
        &db,
        &models,
        &tmp.path().join("artifacts"),
        &tmp.path().join("sessions"),
    )
    .unwrap();
    assert_eq!(
        store
            .run(scan, &[], |p, c| engine.process(p, c), |_| {})
            .unwrap()
            .failed,
        0
    );
    assert_eq!(engine.visual_inferences, 0);
    drop(engine);
    drop(store);
    let store = LibraryStore::open(&db).unwrap();
    assert_eq!(
        store
            .visual_snapshot(&db, &model)
            .unwrap()
            .unwrap()
            .collection_info()
            .indexed_images,
        1
    );
    let metadata = source.metadata().unwrap();
    let modified = metadata.modified().unwrap();
    image::RgbImage::from_pixel(16, 16, image::Rgb([255, 0, 0]))
        .save(&source)
        .unwrap();
    std::fs::File::options()
        .write(true)
        .open(&source)
        .unwrap()
        .set_times(std::fs::FileTimes::new().set_modified(modified))
        .unwrap();
    assert_eq!(source.metadata().unwrap().len(), metadata.len());
    let mut engine = engine::IndexEngine::new(
        &db,
        &models,
        &tmp.path().join("artifacts"),
        &tmp.path().join("sessions2"),
    )
    .unwrap();
    let canonical = source.canonicalize().unwrap();
    assert_eq!(
        engine.process(&canonical, &config).unwrap().visual,
        "complete"
    );
    config.strict = true;
    assert_eq!(
        engine.process(&canonical, &config).unwrap().visual,
        "failed"
    );
}

#[test]
fn cleanup_retains_referenced_crops_and_aborts_on_corrupt_metadata() {
    use crate::face_engine::{
        cache::{FaceCache, aligned_key, thumbnail_key},
        processing::{FaceResult, ProcessedFace},
    };
    let tmp = tempdir().unwrap();
    let db = tmp.path().join("db");
    let root = tmp.path().join("artifacts");
    let mut cache = FaceCache::open(&db, &root).unwrap();
    let hash = digest(b"source");
    let landmarks = [[1., 2.]; 5];
    let bbox = [0., 0., 10., 10.];
    let aligned = cache.artifact_path(&aligned_key(&hash, &landmarks), "aligned");
    let thumb = cache.artifact_path(&thumbnail_key(&hash, &bbox), "thumbnails");
    cache
        .write_artifact(&aligned, 112, || Ok(image::RgbImage::new(112, 112)))
        .unwrap();
    cache
        .write_artifact(&thumb, 256, || Ok(image::RgbImage::new(256, 256)))
        .unwrap();
    cache
        .put_processed(
            "key",
            &FaceResult {
                id: "result".into(),
                source_path: tmp.path().join("source.png"),
                preview_path: tmp.path().join("source.png"),
                image_sha256: hash,
                width: 16,
                height: 16,
                config: IndexConfig::default().face,
                elapsed_ms: 0,
                faces: vec![ProcessedFace {
                    id: "face".into(),
                    index: 1,
                    confidence: 0.8,
                    bbox,
                    landmarks,
                    aligned_path: Some(aligned.clone()),
                    thumbnail_path: Some(thumb.clone()),
                    embedding_ready: false,
                    excluded: false,
                    error: None,
                }],
            },
        )
        .unwrap();
    let store = LibraryStore::open(&db).unwrap();
    assert_eq!(store.cleanup_orphans(&root, true).unwrap(), 0);
    assert!(aligned.exists() && thumb.exists());
    store
        .db
        .execute("UPDATE face_processed SET checksum='corrupt'", [])
        .unwrap();
    assert!(store.cleanup_orphans(&root, true).is_err());
    assert!(aligned.exists() && thumb.exists());
}

fn complete(path: &Path, _: &IndexConfig) -> Result<Item> {
    Ok(Item {
        path: path.into(),
        stamp: file_stamp(path)?,
        hash: crate::embedding_cache::sha256_file(path)?,
        visual: "complete".into(),
        detection: "complete".into(),
        embedding: "complete".into(),
        error: String::new(),
    })
}
#[test]
fn interrupted_cancelled_and_failed_scans_never_replace_published_membership() {
    let tmp = tempdir().unwrap();
    let images = tmp.path().join("images");
    std::fs::create_dir(&images).unwrap();
    std::fs::write(images.join("a.png"), b"a").unwrap();
    let db = tmp.path().join("db");
    let store = LibraryStore::open(&db).unwrap();
    let first = store.start(&images, &IndexConfig::default()).unwrap();
    assert_eq!(
        store.run(first, &[], complete, |_| {}).unwrap().state,
        "completed"
    );
    std::fs::write(images.join("b.png"), b"b").unwrap();
    let next = store.start(&images, &IndexConfig::default()).unwrap();
    let control = LibraryStore::open(&db).unwrap();
    let paused = store
        .run(
            next,
            &[],
            |path, cfg| {
                control.request(next, "pause")?;
                complete(path, cfg)
            },
            |_| {},
        )
        .unwrap();
    assert_eq!(paused.state, "paused");
    assert_eq!(paused.processed, 1);
    assert_eq!(store.active().unwrap().unwrap().scan_id, first);
    drop(store);
    let store = LibraryStore::open(&db).unwrap();
    store.resume(next).unwrap();
    std::fs::write(images.join("a.png"), b"changed").unwrap();
    assert_eq!(
        store.run(next, &[], complete, |_| {}).unwrap().state,
        "completed"
    );
    assert_eq!(store.active().unwrap().unwrap().total, 2);
    assert_eq!(
        store.page(next, "", 10, false).unwrap()[0].hash,
        digest(b"changed")
    );
    let cancelled = store.start(&images, &IndexConfig::default()).unwrap();
    store.request(cancelled, "cancel").unwrap();
    assert_eq!(
        store.run(cancelled, &[], complete, |_| {}).unwrap().state,
        "cancelled"
    );
    let broken = store.start(&images, &IndexConfig::default()).unwrap();
    std::fs::rename(&images, tmp.path().join("moved")).unwrap();
    assert_eq!(
        store.run(broken, &[], complete, |_| {}).unwrap().state,
        "failed"
    );
    assert_eq!(store.active().unwrap().unwrap().scan_id, next);
    store.state(broken, "running", "").unwrap();
    store.recover_interrupted().unwrap();
    assert_eq!(store.job(broken).unwrap().state, "interrupted");
}
#[test]
fn stage_failures_retry_and_deletions_keep_history_and_duplicate_content() {
    let tmp = tempdir().unwrap();
    let images = tmp.path().join("images");
    std::fs::create_dir(&images).unwrap();
    for name in ["a.png", "b.png"] {
        std::fs::write(images.join(name), b"same").unwrap();
    }
    let store = LibraryStore::open(&tmp.path().join("db")).unwrap();
    let first = store.start(&images, &IndexConfig::default()).unwrap();
    let failed = store
        .run(
            first,
            &[],
            |p, c| {
                let mut i = complete(p, c)?;
                i.embedding = "failed".into();
                i.error = "SFace unavailable".into();
                Ok(i)
            },
            |_| {},
        )
        .unwrap();
    assert_eq!(failed.failed, 2);
    assert_eq!(failed.state, "completed");
    let retry = store.retry(first).unwrap();
    store.run(retry, &[], complete, |_| {}).unwrap();
    assert_eq!(store.job(retry).unwrap().failed, 0);
    assert_eq!(store.job(first).unwrap().failed, 2);
    std::fs::remove_file(images.join("a.png")).unwrap();
    let third = store.start(&images, &IndexConfig::default()).unwrap();
    store.run(third, &[], complete, |_| {}).unwrap();
    assert_eq!(store.active().unwrap().unwrap().total, 1);
    assert_eq!(
        store.page(third, "", 10, false).unwrap()[0].hash,
        digest(b"same")
    );
    for mode in ["visual", "faces"] {
        let config = IndexConfig {
            mode: mode.into(),
            ..Default::default()
        };
        let scan = store.start(&images, &config).unwrap();
        store
            .run(
                scan,
                &[],
                |_, _| anyhow::bail!("Cannot read source"),
                |_| {},
            )
            .unwrap();
        let item = store.page(scan, "", 10, true).unwrap().remove(0);
        assert_eq!(
            item.visual,
            if mode == "faces" { "skipped" } else { "failed" }
        );
        assert_eq!(
            item.detection,
            if mode == "visual" {
                "skipped"
            } else {
                "failed"
            }
        );
        assert_eq!(item.embedding, item.detection);
    }
}
#[test]
fn streaming_index_exceeds_ui_limit_and_pages_are_disjoint() {
    let tmp = tempdir().unwrap();
    let images = tmp.path().join("images");
    std::fs::create_dir(&images).unwrap();
    for i in 0..501 {
        std::fs::write(images.join(format!("{i:04}.png")), b"x").unwrap();
    }
    let store = LibraryStore::open(&tmp.path().join("db")).unwrap();
    let id = store.start(&images, &IndexConfig::default()).unwrap();
    assert_eq!(store.run(id, &[], complete, |_| {}).unwrap().total, 501);
    let first = store.page(id, "", 500, false).unwrap();
    let second = store
        .page(id, first.last().unwrap().path.to_str().unwrap(), 500, false)
        .unwrap();
    assert_eq!(first.len(), 500);
    assert_eq!(second.len(), 1);
    assert!(first.last().unwrap().path < second[0].path);
    assert!(store.paths_for(&images).is_err());
}
#[test]
fn model_clear_preserves_other_models_and_user_decisions_and_cleanup_is_scoped() {
    let tmp = tempdir().unwrap();
    let db = tmp.path().join("db");
    let root = tmp.path().join("artifacts");
    let mut cache = crate::face_engine::cache::FaceCache::open(&db, &root).unwrap();
    let original = tmp.path().join("original.png");
    std::fs::write(&original, b"source").unwrap();
    let key = digest(b"orphan");
    let artifact = cache.artifact_path(&key, "aligned");
    cache
        .write_artifact(&artifact, 112, || Ok(image::RgbImage::new(112, 112)))
        .unwrap();
    cache.set_excluded(&original, "face", true).unwrap();
    let mut vector = vec![0.; 128];
    vector[0] = 1.;
    cache.put_vector("face", "model", &vector).unwrap();
    let store = LibraryStore::open(&db).unwrap();
    assert!(store.clear_model("sface", false).is_err());
    store.clear_model("yunet", true).unwrap();
    assert!(cache.vector("face", "model").unwrap().is_some());
    store.clear_model("sface", true).unwrap();
    assert!(cache.is_excluded(&original, "face").unwrap());
    assert!(cache.vector("face", "model").unwrap().is_none());
    assert_eq!(store.cleanup_orphans(&root, true).unwrap(), 1);
    assert!(!artifact.exists());
    assert_eq!(std::fs::read(original).unwrap(), b"source");
}
