//! Local-only, isolated cold/warm/restart benchmark. Never modifies the input library.
//! cargo run --release --example benchmark_face_cache -- <image-folder> [report.json]
use anyhow::{Result, ensure};
use dinov2_engine::{
    face_engine::{
        processing::{FaceConfig, FaceSession},
        yunet::YuNet,
    },
    search_control::SearchCancellation,
};
use image::{ImageDecoder, ImageReader};
use std::{
    path::{Path, PathBuf},
    time::Instant,
};

fn session(root: &Path, models: &Path) -> Result<FaceSession> {
    FaceSession::persistent(
        models.to_owned(),
        root.join("sessions"),
        &root.join("embeddings.db"),
        &root.join("artifacts"),
    )
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().collect();
    let input = PathBuf::from(
        args.get(1)
            .ok_or_else(|| anyhow::anyhow!("Provide a local image folder"))?,
    );
    let fixture = tempfile::tempdir()?;
    let root = fixture.path();
    let library = root.join("library");
    std::fs::create_dir(&library)?;
    let models = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("models");
    let mut count = 0;
    for entry in walkdir::WalkDir::new(&input).follow_links(false) {
        let entry = entry?;
        if !entry.file_type().is_file() {
            continue;
        }
        let extension = entry
            .path()
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !["jpg", "jpeg", "png", "webp"].contains(&extension.as_str()) {
            continue;
        }
        // Normalize orientation identically to the desktop, into isolated PNG fixtures.
        let decoder = ImageReader::open(entry.path())?
            .with_guessed_format()?
            .into_decoder()?;
        let mut decoder = decoder;
        let orientation = decoder.orientation()?;
        let mut image = image::DynamicImage::from_decoder(decoder)?;
        image.apply_orientation(orientation);
        image
            .to_rgb8()
            .save(library.join(format!("sample-{count}.png")))?;
        count += 1;
        if count == 3 {
            break;
        }
    }
    ensure!(count > 0, "No input images");
    std::fs::copy(library.join("sample-0.png"), library.join("duplicate.png"))?;
    image::RgbImage::new(256, 256).save(library.join("blank.png"))?;
    std::fs::write(library.join("broken.png"), b"invalid image")?;
    let config = FaceConfig {
        threshold: 0.6,
        multiscale: false,
        max_side: 640,
        local_nms: 0.3,
        global_nms: 0.3,
    };
    let cancel = SearchCancellation::default();
    let mut s = session(root, &models)?;
    let start = Instant::now();
    let cold = s.scan_face_library(&library, config.clone(), &cancel, |_| {})?;
    let cold_ms = start.elapsed().as_millis();
    let cold_stats = s.cache_status()?.unwrap();
    ensure!(
        cold_stats.counters.yunet_inferences > 0,
        "Cold run did not exercise YuNet"
    );
    drop(s);
    let mut s = session(root, &models)?;
    let start = Instant::now();
    let warm = s.scan_face_library(&library, config.clone(), &cancel, |_| {})?;
    let warm_ms = start.elapsed().as_millis();
    let warm_stats = s.cache_status()?.unwrap();
    ensure!(
        warm_stats.counters.yunet_inferences == 0 && warm_stats.counters.sface_inferences == 0,
        "Warm run executed AI"
    );
    ensure!(
        cold.faces.len() == warm.faces.len() && cold.failed_images == warm.failed_images,
        "Cold/warm mismatch"
    );
    let mut changed = config.clone();
    changed.threshold = 0.7;
    let start = Instant::now();
    s.scan_face_library(&library, changed.clone(), &cancel, |_| {})?;
    let threshold_ms = start.elapsed().as_millis();
    let threshold_stats = s.cache_status()?.unwrap();
    ensure!(
        threshold_stats.counters.yunet_inferences == 0
            && threshold_stats.counters.sface_inferences == 0,
        "Higher threshold repeated inference"
    );
    // Independent direct-inference path must agree with cached reconstruction.
    let mut detector = YuNet::new(models.join("face_detection_yunet_2026may.onnx"))?;
    let original = image::open(library.join("sample-0.png"))?.to_rgb8();
    for threshold in [0.3, 0.6, 0.7, 0.95] {
        let direct = detector.detect(&original, threshold, 640)?;
        let mut cfg = config.clone();
        cfg.threshold = threshold;
        let result = s.process(&library.join("sample-0.png"), cfg, &cancel, |_| {})?;
        ensure!(
            direct.len() == result.faces.len(),
            "Candidate reconstruction count differs"
        );
        for (a, b) in direct.iter().zip(&result.faces) {
            ensure!(
                a.bbox == b.bbox && a.landmarks == b.landmarks && a.confidence == b.confidence,
                "Candidate geometry differs"
            );
        }
        s.release(&result.id)?;
    }
    let before = s.cache_status()?.unwrap().counters.yunet_inferences;
    let mut multi = config.clone();
    multi.multiscale = true;
    multi.max_side = 1280;
    let multiscale = s.process(
        &library.join("sample-0.png"),
        multi.clone(),
        &cancel,
        |_| {},
    )?;
    let direct = detector.detect_multiscale(&original, 0.6, &[320, 640, 1280])?;
    ensure!(
        direct.len() == multiscale.faces.len(),
        "Multiscale count differs"
    );
    for (a, b) in direct.iter().zip(&multiscale.faces) {
        ensure!(
            a.bbox == b.bbox && a.landmarks == b.landmarks,
            "Multiscale geometry differs"
        );
    }
    let added_scale_inferences = s.cache_status()?.unwrap().counters.yunet_inferences - before;
    let existing_calls = s.cache_status()?.unwrap().counters.yunet_inferences;
    s.release(&multiscale.id)?;
    let again = s.process(&library.join("sample-0.png"), multi, &cancel, |_| {})?;
    ensure!(
        s.cache_status()?.unwrap().counters.yunet_inferences == existing_calls,
        "Repeated scales ran inference"
    );
    s.release(&again.id)?;
    let report = serde_json::json!({"images":cold.total_images,"valid_faces":cold.faces.len(),"failed_images":cold.failed_images,
        "zero_face_images":cold.no_face_images.len(),"cold_ms":cold_ms,"warm_restart_ms":warm_ms,"threshold_ms":threshold_ms,
        "cold":cold_stats,"warm_restart":warm_stats,"threshold":threshold_stats,"new_scale_inferences":added_scale_inferences,
        "direct_reconstruction_equal":true,"sface_exercised":cold_stats.counters.sface_inferences>0});
    let json = serde_json::to_string_pretty(&report)?;
    println!("{json}");
    if let Some(output) = args.get(2) {
        std::fs::write(output, &json)?;
    }
    Ok(())
}
