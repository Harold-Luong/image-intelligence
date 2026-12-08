use super::*;
use tempfile::TempDir;

#[test]
fn shared_paths_do_not_discover_new_files_or_count_repeated_paths() {
    let temp = tempfile::tempdir().unwrap();
    let first = temp.path().join("first.png");
    let second = temp.path().join("second.png");
    fs::write(&first, b"same content").unwrap();
    fs::write(&second, b"same content").unwrap();
    let paths = vec![first.clone(), second.clone(), first];
    fs::write(temp.path().join("added-after-index.png"), b"same content").unwrap();
    let snapshot = scan_duplicate_paths(temp.path(), &paths, 9, |_| {}).unwrap();
    assert_eq!(snapshot.report.scanned, 2);
    assert_eq!(snapshot.report.groups[0].files.len(), 2);
    assert!(
        snapshot.report.groups[0]
            .files
            .iter()
            .all(|file| !file.path.contains("added-after-index"))
    );
}

#[test]
fn shared_paths_report_missing_and_outside_files_without_accepting_them() {
    let temp = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let valid = temp.path().join("valid.png");
    let invalid = outside.path().join("outside.png");
    fs::write(&valid, b"same content").unwrap();
    fs::write(&invalid, b"same content").unwrap();
    let snapshot = scan_duplicate_paths(
        temp.path(),
        &[valid, invalid, temp.path().join("missing.png")],
        10,
        |_| {},
    )
    .unwrap();
    assert_eq!(snapshot.report.scanned, 1);
    assert_eq!(snapshot.report.failed, 2);
    assert_eq!(snapshot.report.errors.len(), 3); // Undecodable valid image also reports exact-only fallback.
    assert!(snapshot.report.groups.is_empty());
}

fn fixture() -> (TempDir, DuplicateSnapshot) {
    let temp = tempfile::tempdir().unwrap();
    for name in ["a.png", "b.png", "c.png"] {
        fs::write(temp.path().join(name), b"same image content").unwrap();
    }
    fs::write(temp.path().join("different.png"), b"diff image content").unwrap();
    fs::write(temp.path().join("ignored.txt"), b"same image content").unwrap();
    let snapshot = scan_duplicates(temp.path(), 7, |_| {}).unwrap();
    (temp, snapshot)
}

#[test]
fn groups_identical_content_only_and_reports_progress() {
    let (temp, _) = fixture();
    let mut updates = Vec::new();
    let snapshot = scan_duplicates(temp.path(), 8, |p| updates.push(p)).unwrap();
    assert_eq!(snapshot.report.scanned, 4);
    assert_eq!(snapshot.report.groups.len(), 1);
    assert_eq!(snapshot.report.groups[0].files.len(), 3);
    assert_eq!(snapshot.report.scan_id, 8);
    assert_eq!(updates.last().unwrap().processed, 4);
    assert_eq!(updates.last().unwrap().total, 4);
}

#[test]
fn retains_selected_copy_and_removes_resolved_group() {
    let (temp, mut snapshot) = fixture();
    let hash = snapshot.report.groups[0].hash.clone();
    let keeper = temp.path().join("b.png");
    let bin = temp.path().join("fixture-bin");
    fs::create_dir(&bin).unwrap();
    let outcome = snapshot
        .recycle_group(&hash, keeper.to_str().unwrap(), |path| {
            fs::rename(path, bin.join(path.file_name().unwrap()))?;
            Ok(())
        })
        .unwrap();
    assert_eq!(outcome.removed.len(), 2);
    assert!(outcome.failures.is_empty());
    assert_eq!(fs::read(&keeper).unwrap(), b"same image content");
    assert!(outcome.report.groups.is_empty());
    assert!(temp.path().join("different.png").is_file());
}

#[test]
fn rejects_changed_candidate_before_any_mutation() {
    let (temp, mut snapshot) = fixture();
    let hash = snapshot.report.groups[0].hash.clone();
    fs::write(temp.path().join("c.png"), b"different contents").unwrap();
    let mut calls = 0;
    assert!(
        snapshot
            .recycle_group(&hash, temp.path().join("a.png").to_str().unwrap(), |_| {
                calls += 1;
                Ok(())
            })
            .is_err()
    );
    assert_eq!(calls, 0);
    assert!(temp.path().join("b.png").exists());
}

#[test]
fn rejects_missing_or_changed_keeper() {
    let (temp, mut snapshot) = fixture();
    let hash = snapshot.report.groups[0].hash.clone();
    let keep = temp.path().join("a.png");
    fs::write(&keep, b"changed keeper").unwrap();
    assert!(
        snapshot
            .recycle_group(&hash, keep.to_str().unwrap(), |_| panic!(
                "must not recycle"
            ))
            .is_err()
    );
    fs::rename(&keep, temp.path().join("moved.png")).unwrap();
    assert!(
        snapshot
            .recycle_group(&hash, keep.to_str().unwrap(), |_| panic!(
                "must not recycle"
            ))
            .is_err()
    );
}

#[test]
fn rejects_unscanned_keeper_or_unknown_group() {
    let (temp, mut snapshot) = fixture();
    let hash = snapshot.report.groups[0].hash.clone();
    assert!(
        snapshot
            .recycle_group(
                &hash,
                temp.path().join("different.png").to_str().unwrap(),
                |_| panic!()
            )
            .is_err()
    );
    assert!(
        snapshot
            .recycle_group(
                "unknown",
                temp.path().join("a.png").to_str().unwrap(),
                |_| panic!()
            )
            .is_err()
    );
}

#[test]
fn partial_failure_keeps_failed_candidate_and_can_retry() {
    let (temp, mut snapshot) = fixture();
    let hash = snapshot.report.groups[0].hash.clone();
    let keep = temp.path().join("a.png");
    let bin = temp.path().join("fixture-bin");
    fs::create_dir(&bin).unwrap();
    let outcome = snapshot
        .recycle_group(&hash, keep.to_str().unwrap(), |path| {
            ensure!(
                path.file_name().unwrap() != "b.png",
                "simulated permission failure"
            );
            fs::rename(path, bin.join(path.file_name().unwrap()))?;
            Ok(())
        })
        .unwrap();
    assert_eq!(outcome.removed.len(), 1);
    assert_eq!(outcome.failures.len(), 1);
    assert_eq!(outcome.report.groups[0].files.len(), 2);
    let retry = snapshot
        .recycle_group(&hash, keep.to_str().unwrap(), |path| {
            fs::rename(path, bin.join(path.file_name().unwrap()))?;
            Ok(())
        })
        .unwrap();
    assert_eq!(retry.removed.len(), 1);
    assert!(retry.report.groups.is_empty());
    assert!(keep.exists());
}

#[test]
fn canceled_recycle_is_not_counted_as_removed() {
    let (temp, mut snapshot) = fixture();
    let hash = snapshot.report.groups[0].hash.clone();
    let outcome = snapshot
        .recycle_group(&hash, temp.path().join("a.png").to_str().unwrap(), |_| {
            Ok(())
        })
        .unwrap();
    assert!(outcome.removed.is_empty());
    assert_eq!(outcome.failures.len(), 2);
    assert_eq!(outcome.report.groups[0].files.len(), 3);
}

#[test]
fn move_followed_by_error_still_removes_stale_paths() {
    let (temp, mut snapshot) = fixture();
    let hash = snapshot.report.groups[0].hash.clone();
    let bin = temp.path().join("fixture-bin");
    fs::create_dir(&bin).unwrap();
    let outcome = snapshot
        .recycle_group(&hash, temp.path().join("a.png").to_str().unwrap(), |path| {
            fs::rename(path, bin.join(path.file_name().unwrap()))?;
            anyhow::bail!("simulated shell error after move")
        })
        .unwrap();
    assert_eq!(outcome.removed.len(), 2);
    assert_eq!(outcome.failures.len(), 2);
    assert!(outcome.report.groups.is_empty());
}

#[test]
fn refuses_paths_outside_snapshot_root() {
    let (temp, mut snapshot) = fixture();
    let outside = tempfile::tempdir().unwrap();
    let outside_file = outside.path().join("outside.png");
    fs::write(&outside_file, b"same image content").unwrap();
    // Even a corrupt snapshot cannot authorize a path outside its root.
    snapshot.report.groups[0].files[1].path = outside_file.to_str().unwrap().into();
    let hash = snapshot.report.groups[0].hash.clone();
    assert!(
        snapshot
            .recycle_group(
                &hash,
                temp.path().join("a.png").to_str().unwrap(),
                |_| panic!()
            )
            .is_err()
    );
    assert!(outside_file.is_file());
}

#[test]
fn empty_folder_returns_empty_report() {
    let temp = tempfile::tempdir().unwrap();
    let report = scan_duplicates(temp.path(), 1, |_| {}).unwrap().report;
    assert_eq!(report.scanned, 0);
    assert!(report.groups.is_empty());
}

#[test]
fn scan_includes_subfolders_and_rejects_more_than_500_files() {
    let (temp, _) = fixture();
    let nested = temp.path().join("nested");
    fs::create_dir(&nested).unwrap();
    fs::write(nested.join("copy.PNG"), b"same image content").unwrap();
    assert_eq!(
        scan_duplicates(temp.path(), 1, |_| {})
            .unwrap()
            .report
            .groups[0]
            .files
            .len(),
        4
    );
    for index in 0..496 {
        fs::write(nested.join(format!("{index}.png")), b"x").unwrap();
    }
    assert!(scan_duplicates(temp.path(), 2, |_| {}).is_err());
}

#[test]
#[cfg(windows)]
fn keeper_is_locked_during_recycling() {
    let (temp, mut snapshot) = fixture();
    let keep = temp.path().join("a.png");
    let hash = snapshot.report.groups[0].hash.clone();
    snapshot
        .recycle_group(&hash, keep.to_str().unwrap(), |_| {
            assert!(fs::write(&keep, b"cannot overwrite keeper").is_err());
            assert!(fs::rename(&keep, temp.path().join("moved.png")).is_err());
            Ok(())
        })
        .unwrap();
    assert_eq!(fs::read(&keep).unwrap(), b"same image content");
}

fn detailed_image() -> image::RgbImage {
    image::RgbImage::from_fn(640, 480, |x, y| {
        let xf = x as f64 / 640.;
        let yf = y as f64 / 480.;
        let wave = (xf * 30. + yf * 14.).sin() * 25.;
        let detail = if (x / 20 + y / 20) % 2 == 0 {
            20.
        } else {
            -20.
        };
        image::Rgb([
            (40. + xf * 140. + wave + detail).clamp(0., 255.) as u8,
            (60. + yf * 130. - wave + detail).clamp(0., 255.) as u8,
            (120. + (xf * 13.).cos() * 65. + detail).clamp(0., 255.) as u8,
        ])
    })
}

fn write_jpeg(path: &Path, image: &image::RgbImage, quality: u8) {
    let mut file = File::create(path).unwrap();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut file, quality)
        .encode_image(image)
        .unwrap();
}

#[test]
fn visual_variants_group_across_resolution_format_and_compression() {
    let temp = tempfile::tempdir().unwrap();
    let source = detailed_image();
    source.save(temp.path().join("original.png")).unwrap();
    source.save(temp.path().join("same_pixels.bmp")).unwrap();
    source.save(temp.path().join("same_pixels.webp")).unwrap();
    let small = image::imageops::resize(&source, 320, 240, image::imageops::FilterType::Lanczos3);
    small.save(temp.path().join("small.png")).unwrap();
    write_jpeg(&temp.path().join("compressed.jpg"), &source, 40);
    let snapshot = scan_duplicates(temp.path(), 1, |_| {}).unwrap();
    assert_eq!(snapshot.report.groups.len(), 1, "{:?}", snapshot.report);
    let group = &snapshot.report.groups[0];
    assert_eq!(group.files.len(), 5, "{:?}", snapshot.report);
    assert_eq!(group.kind, DuplicateKind::Visual);
    assert!(group.minimum_similarity.unwrap() >= 0.97);
    let chosen = group
        .files
        .iter()
        .find(|f| f.path == group.recommended_path)
        .unwrap();
    assert_eq!((chosen.width, chosen.height), (Some(640), Some(480)));
    assert!(
        !chosen.path.ends_with("compressed.jpg"),
        "{:?}",
        group.files
    );
}

#[test]
fn visual_matching_rejects_changed_subject_crop_colors_and_alpha() {
    let temp = tempfile::tempdir().unwrap();
    let source = detailed_image();
    source.save(temp.path().join("original.png")).unwrap();
    let mut edited = source.clone();
    for y in 140..240 {
        for x in 250..350 {
            edited.put_pixel(x, y, image::Rgb([20, 200, 60]));
        }
    }
    edited
        .save(temp.path().join("different_subject.png"))
        .unwrap();
    image::imageops::crop_imm(&source, 30, 30, 560, 420)
        .to_image()
        .save(temp.path().join("cropped.png"))
        .unwrap();
    let recolored = image::RgbImage::from_fn(640, 480, |x, y| {
        let p = source.get_pixel(x, y);
        image::Rgb([p[2], p[0], p[1]])
    });
    recolored.save(temp.path().join("recolored.png")).unwrap();
    let transparent = image::RgbaImage::from_fn(640, 480, |x, y| {
        let p = source.get_pixel(x, y);
        image::Rgba([
            p[0],
            p[1],
            p[2],
            if (250..350).contains(&x) && (140..240).contains(&y) {
                0
            } else {
                255
            },
        ])
    });
    transparent.save(temp.path().join("alpha.png")).unwrap();
    let snapshot = scan_duplicates(temp.path(), 1, |_| {}).unwrap();
    assert!(
        snapshot.report.groups.is_empty(),
        "{:?}",
        snapshot.report.groups
    );
}

#[test]
fn clearer_original_is_recommended_over_larger_blurred_version() {
    let temp = tempfile::tempdir().unwrap();
    let source = detailed_image();
    source.save(temp.path().join("sharp.png")).unwrap();
    let blurry = image::imageops::blur(&source, 1.2);
    let larger = image::imageops::resize(&blurry, 1280, 960, image::imageops::FilterType::Triangle);
    larger.save(temp.path().join("large_blurry.png")).unwrap();
    let snapshot = scan_duplicates(temp.path(), 1, |_| {}).unwrap();
    assert_eq!(snapshot.report.groups.len(), 1, "{:?}", snapshot.report);
    assert!(
        snapshot.report.groups[0]
            .recommended_path
            .ends_with("sharp.png"),
        "{:?}",
        snapshot.report.groups
    );
}

#[test]
fn visual_cleanup_verifies_each_versions_hash_and_retains_recommendation() {
    let temp = tempfile::tempdir().unwrap();
    let source = detailed_image();
    source.save(temp.path().join("original.png")).unwrap();
    write_jpeg(&temp.path().join("compressed.jpg"), &source, 60);
    let mut snapshot = scan_duplicates(temp.path(), 1, |_| {}).unwrap();
    let group = snapshot.report.groups[0].clone();
    assert_ne!(group.files[0].content_hash, group.files[1].content_hash);
    let bin = temp.path().join("fixture-bin");
    fs::create_dir(&bin).unwrap();
    let outcome = snapshot
        .recycle_group(&group.hash, &group.recommended_path, |path| {
            fs::rename(path, bin.join(path.file_name().unwrap()))?;
            Ok(())
        })
        .unwrap();
    assert_eq!(outcome.removed.len(), 1);
    assert!(outcome.failures.is_empty());
    assert!(Path::new(&group.recommended_path).exists());
    assert!(outcome.report.groups.is_empty());
}

#[test]
fn changed_visual_version_aborts_before_any_cleanup() {
    let temp = tempfile::tempdir().unwrap();
    let source = detailed_image();
    source.save(temp.path().join("original.png")).unwrap();
    write_jpeg(&temp.path().join("compressed.jpg"), &source, 60);
    let mut snapshot = scan_duplicates(temp.path(), 1, |_| {}).unwrap();
    let group = snapshot.report.groups[0].clone();
    let candidate = group
        .files
        .iter()
        .find(|f| f.path != group.recommended_path)
        .unwrap();
    fs::write(&candidate.path, b"changed").unwrap();
    assert!(
        snapshot
            .recycle_group(&group.hash, &group.recommended_path, |_| panic!(
                "must not recycle"
            ))
            .is_err()
    );
}

#[test]
fn unreadable_images_keep_exact_detection_and_report_visual_warning() {
    let (_, snapshot) = fixture();
    assert_eq!(snapshot.report.groups[0].kind, DuplicateKind::Exact);
    assert!(!snapshot.report.errors.is_empty());
    assert!(
        snapshot.report.groups[0]
            .files
            .iter()
            .all(|f| f.width.is_none())
    );
}

#[test]
fn visual_groups_do_not_merge_through_transitive_matches() {
    let temp = tempfile::tempdir().unwrap();
    for (name, tone) in [("a.png", 100), ("b.png", 105), ("c.png", 110)] {
        image::RgbImage::from_pixel(64, 64, image::Rgb([tone; 3]))
            .save(temp.path().join(name))
            .unwrap();
    }
    let a = VisualSignature::from_bytes(&fs::read(temp.path().join("a.png")).unwrap()).unwrap();
    let b = VisualSignature::from_bytes(&fs::read(temp.path().join("b.png")).unwrap()).unwrap();
    let c = VisualSignature::from_bytes(&fs::read(temp.path().join("c.png")).unwrap()).unwrap();
    assert!(a.similarity(&b).is_some());
    assert!(b.similarity(&c).is_some());
    assert!(a.similarity(&c).is_none());
    let snapshot = scan_duplicates(temp.path(), 1, |_| {}).unwrap();
    assert_eq!(snapshot.report.groups.len(), 1);
    assert_eq!(snapshot.report.groups[0].files.len(), 2);
}

#[test]
fn jpeg_recompression_prefers_finer_quantization_at_equal_resolution() {
    let temp = tempfile::tempdir().unwrap();
    let source = detailed_image();
    write_jpeg(&temp.path().join("high.jpg"), &source, 95);
    write_jpeg(&temp.path().join("low.jpg"), &source, 35);
    let snapshot = scan_duplicates(temp.path(), 1, |_| {}).unwrap();
    assert_eq!(snapshot.report.groups.len(), 1, "{:?}", snapshot.report);
    let group = &snapshot.report.groups[0];
    assert!(
        group.recommended_path.ends_with("high.jpg"),
        "{:?}",
        group.files
    );
    assert!(group.files[0].jpeg_quantization.unwrap() < group.files[1].jpeg_quantization.unwrap());
}

#[test]
fn exif_orientation_is_applied_before_visual_comparison() {
    use image::ImageEncoder;
    let temp = tempfile::tempdir().unwrap();
    let source = detailed_image();
    // Little-endian TIFF EXIF, orientation = 6 (rotate 90 degrees clockwise).
    let exif = vec![
        0x49, 0x49, 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0,
    ];
    let mut bytes = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 90);
    encoder.set_exif_metadata(exif).unwrap();
    encoder.encode_image(&source).unwrap();
    fs::write(temp.path().join("oriented.jpg"), &bytes).unwrap();
    let decoded = image::load_from_memory(&bytes).unwrap().to_rgb8();
    image::imageops::rotate90(&decoded)
        .save(temp.path().join("displayed.png"))
        .unwrap();
    let snapshot = scan_duplicates(temp.path(), 1, |_| {}).unwrap();
    assert_eq!(snapshot.report.groups.len(), 1, "{:?}", snapshot.report);
    assert!(
        snapshot.report.groups[0]
            .files
            .iter()
            .all(|f| f.width == Some(480) && f.height == Some(640))
    );
}

#[test]
fn tiff_uses_exact_only_instead_of_assuming_single_page() {
    let temp = tempfile::tempdir().unwrap();
    let source = detailed_image();
    source.save(temp.path().join("pages.tiff")).unwrap();
    fs::copy(
        temp.path().join("pages.tiff"),
        temp.path().join("copy.tiff"),
    )
    .unwrap();
    source.save(temp.path().join("first_page.png")).unwrap();
    let snapshot = scan_duplicates(temp.path(), 1, |_| {}).unwrap();
    assert_eq!(snapshot.report.groups.len(), 1);
    assert_eq!(snapshot.report.groups[0].kind, DuplicateKind::Exact);
    assert_eq!(snapshot.report.groups[0].files.len(), 2);
    assert!(snapshot.report.errors.iter().any(|e| e.contains("TIFF")));
}
