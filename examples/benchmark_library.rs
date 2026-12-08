//! Isolated real-model cold/warm/restart and synthetic scale measurement.
//! benchmark_library <face-fixture-directory> <synthetic-count> [report.json]
use anyhow::{Result, ensure};
use dinov2_engine::library::{IndexConfig, LibraryStore, engine::IndexEngine};
use std::{
    path::{Path, PathBuf},
    time::Instant,
};
fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let source = PathBuf::from(
        args.get(1)
            .ok_or_else(|| anyhow::anyhow!("Provide fixture directory"))?,
    );
    let count: usize = args.get(2).map(|s| s.parse()).transpose()?.unwrap_or(1000);
    ensure!(
        count <= 100_000,
        "Maximum synthetic fixture count is 100000"
    );
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let images = root.join("images");
    std::fs::create_dir(&images)?;
    let mut copied = 0;
    for entry in walkdir::WalkDir::new(source).follow_links(false) {
        let entry = entry?;
        if !entry.file_type().is_file() {
            continue;
        }
        if let Ok(image) = image::open(entry.path()) {
            image
                .to_rgb8()
                .save(images.join(format!("real-{copied}.png")))?;
            copied += 1;
            if copied == 3 {
                break;
            }
        }
    }
    ensure!(copied > 0, "No valid fixture images");
    let blank = root.join("blank.png");
    image::RgbImage::new(64, 64).save(&blank)?;
    for i in 0..count {
        std::fs::copy(&blank, images.join(format!("synthetic-{i:06}.png")))?;
    }
    std::fs::write(images.join("broken.png"), b"invalid")?;
    let db = root.join("embeddings.db");
    let artifacts = root.join("artifacts");
    let sessions = root.join("sessions");
    let models = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("models");
    let mut config = IndexConfig::default();
    config.face.multiscale = false;
    config.face.max_side = 640;
    let run = |label: &str| -> Result<serde_json::Value> {
        let store = LibraryStore::open(&db)?;
        let id = store.start(&images, &config)?;
        let mut engine = IndexEngine::new(&db, &models, &artifacts, &sessions.join(label))?;
        let start = Instant::now();
        let job = store.run(id, &[], |p, c| engine.process(p, c), |_| {})?;
        ensure!(job.state == "completed", "{}", job.error);
        let counters = engine.face_counters()?;
        if label == "warm" {
            ensure!(
                engine.visual_inferences == 0
                    && counters.yunet_inferences == 0
                    && counters.sface_inferences == 0,
                "Warm scan executed models"
            );
        }
        ensure!(
            job.failed == 1,
            "Unexpected failed source count: {}",
            job.failed
        );
        Ok(
            serde_json::json!({"label":label,"elapsed_ms":start.elapsed().as_millis(),"images":job.total,"failed":job.failed,"visual_inferences":engine.visual_inferences,"visual_hits":engine.visual_hits,"face":counters}),
        )
    };
    let cold = run("cold")?;
    let warm = run("warm")?;
    let store = LibraryStore::open(&db)?;
    let active = store.active()?.unwrap();
    let start = Instant::now();
    let mut cursor = String::new();
    let mut paged = 0;
    loop {
        let page = store.page(active.scan_id, &cursor, 100, false)?;
        if page.is_empty() {
            break;
        }
        paged += page.len();
        cursor = page.last().unwrap().path.to_string_lossy().into_owned();
    }
    ensure!(paged == active.total, "Pagination lost membership");
    let report = serde_json::json!({"real_fixture_images":copied,"synthetic_identical_blank_images":count,"cold":cold,"warm_restart":warm,"page_all_ms":start.elapsed().as_millis(),"paged":paged,"storage":store.storage_status(&db,&artifacts,&models)?,"note":"Synthetic duplicate throughput is not inference throughput for 100k distinct photos; source images are untouched."});
    let json = serde_json::to_string_pretty(&report)?;
    println!("{json}");
    if let Some(output) = args.get(3) {
        std::fs::write(Path::new(output), json)?;
    }
    Ok(())
}
