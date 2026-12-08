//! Local inspection/control of the same persistent library used by desktop.
use anyhow::{Context, Result, ensure};
use dinov2_engine::library::{IndexConfig, LibraryStore, engine::IndexEngine};
use std::path::PathBuf;
fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let command=args.get(1).context("Usage: library_cli <index|status|history|files|resume|retry|pause|cancel|clear|cleanup> <cache-directory> [folder|scan-id|model] [--strict] [--confirm]")?;
    let data = PathBuf::from(args.get(2).context("Missing cache directory")?);
    let db = data.join("embeddings.db");
    let artifacts = data.join("faces/cache-v1");
    let store = LibraryStore::open(&db)?;
    let id = || -> Result<i64> { Ok(args.get(3).context("Missing scan ID")?.parse()?) };
    match command.as_str() {
        "status" => println!("{}", serde_json::to_string_pretty(&store.active()?)?),
        "history" => println!(
            "{}",
            serde_json::to_string_pretty(&store.history(None, 20)?)?
        ),
        "files" => println!(
            "{}",
            serde_json::to_string_pretty(&store.page(
                id()?,
                args.get(4).map(String::as_str).unwrap_or(""),
                100,
                false
            )?)?
        ),
        "pause" | "cancel" => store.request(id()?, command)?,
        "clear" => store.clear_model(
            args.get(3).context("Specify dinov2, yunet or sface")?,
            args.iter().any(|a| a == "--confirm"),
        )?,
        "cleanup" => println!(
            "{}",
            store.cleanup_orphans(&artifacts, args.iter().any(|a| a == "--confirm"))?
        ),
        "index" | "resume" | "retry" => {
            let scan = match command.as_str() {
                "index" => {
                    let mut config = IndexConfig::default();
                    config.strict = args.iter().any(|a| a == "--strict");
                    if args.iter().any(|a| a == "--visual") {
                        config.mode = "visual".into();
                    }
                    if args.iter().any(|a| a == "--faces") {
                        config.mode = "faces".into();
                    }
                    store.start(
                        &PathBuf::from(args.get(3).context("Missing image folder")?),
                        &config,
                    )?
                }
                "retry" => store.retry(id()?)?,
                _ => {
                    let scan = id()?;
                    store.resume(scan)?;
                    scan
                }
            };
            let models = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("models");
            let sessions = data.join("faces/sessions");
            std::fs::create_dir_all(&artifacts)?;
            std::fs::create_dir_all(&sessions)?;
            let excluded = vec![artifacts.canonicalize()?, sessions.canonicalize()?];
            let mut engine = IndexEngine::new(
                &db,
                &models,
                &artifacts,
                &sessions.join(format!("cli-{scan}")),
            )?;
            let job = store.run(
                scan,
                &excluded,
                |p, c| engine.process(p, c),
                |j| eprintln!("{} {} {}/{}", j.id, j.state, j.processed, j.total),
            )?;
            println!(
                "{}",
                serde_json::to_string_pretty(
                    &serde_json::json!({"job":job,"visual_inferences":engine.visual_inferences,"visual_hits":engine.visual_hits,"face":engine.face_counters()?})
                )?
            );
            ensure!(
                job.state == "completed",
                "Scan {}: {}",
                job.state,
                job.error
            );
        }
        _ => anyhow::bail!("Unknown command"),
    }
    Ok(())
}
