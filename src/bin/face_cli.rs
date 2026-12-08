use dinov2_engine::face_engine;

use anyhow::Result;
use face_engine::yunet::{MODEL_PATH, YuNet};
use image::Rgb;
use std::path::Path;
use std::time::Instant;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();

    match args.get(1).map(String::as_str) {
        Some("cache-status") => {
            let data = std::path::PathBuf::from(args.get(2).map(String::as_str).unwrap_or("data"));
            let cache = face_engine::cache::FaceCache::open(
                &data.join("embeddings.db"),
                &data.join("faces/cache-v1"),
            )?;
            println!("{}", serde_json::to_string_pretty(&cache.status()?)?);
        }
        Some("scan-faces") => {
            let directory = args
                .get(2)
                .ok_or_else(|| anyhow::anyhow!("Missing image folder"))?;
            let data = std::path::PathBuf::from(
                args.get(3)
                    .map(String::as_str)
                    .filter(|v| !v.starts_with("--"))
                    .unwrap_or("data"),
            );
            let mut session = face_engine::processing::FaceSession::persistent(
                "models".into(),
                data.join(format!("faces/sessions/cli-{}", std::process::id())),
                &data.join("embeddings.db"),
                &data.join("faces/cache-v1"),
            )?;
            if args.iter().any(|a| a == "--strict") {
                session.set_strict_verification(true)?;
            }
            let config = face_engine::processing::FaceConfig {
                threshold: 0.6,
                multiscale: true,
                max_side: 1280,
                local_nms: 0.3,
                global_nms: 0.3,
            };
            let result = session.scan_face_library(
                Path::new(directory),
                config,
                &dinov2_engine::search_control::SearchCancellation::default(),
                |_| {},
            )?;
            println!(
                "{}",
                serde_json::to_string_pretty(
                    &serde_json::json!({"images":result.total_images,"faces":result.faces.len(),"failed_images":result.failed_images,"issues":result.issues,"cache":session.cache_status()?})
                )?
            );
        }
        Some("inspect") => {
            let mut model = YuNet::new(MODEL_PATH)?;
            model.inspect()?;
        }

        Some("detect") | Some("detect-multiscale") => {
            let multiscale = args.get(1).map(String::as_str) == Some("detect-multiscale");
            let path = args
                .get(2)
                .ok_or_else(|| anyhow::anyhow!("Missing image path"))?;

            let threshold = args
                .get(3)
                .map(|v| v.parse::<f32>())
                .transpose()?
                .unwrap_or(if multiscale { 0.5 } else { 0.7 });

            let max_side = args
                .get(4)
                .map(|v| v.parse::<u32>())
                .transpose()?
                .unwrap_or(if multiscale { 1280 } else { 640 });

            let output = args
                .get(5)
                .map(String::as_str)
                .unwrap_or("face-detected.png");

            anyhow::ensure!(
                !Path::new(output).exists(),
                "Output already exists: {output}"
            );

            let mut model = YuNet::new(MODEL_PATH)?;

            let start = Instant::now();

            let mut img = image::open(path)?.to_rgb8();

            println!("Image: {}", path);
            println!("Image size: {} x {}", img.width(), img.height());
            println!("Threshold: {}", threshold);

            let faces = if multiscale {
                let mut scales = vec![320_u32, 640, 1280];

                scales.retain(|s| *s <= max_side);
                scales.push(max_side);

                scales.sort_unstable();
                scales.dedup();

                model.detect_multiscale(&img, threshold, &scales)?
            } else {
                model.detect(&img, threshold, max_side)?
            };

            println!("Detected faces: {}", faces.len());
            println!("Total detection time: {:?}", start.elapsed());

            for (i, face) in faces.iter().enumerate() {
                println!("\nFace #{}", i + 1);
                println!("Confidence: {:.4}", face.confidence);
                println!("Bounding box: {:?}", face.bbox);
                println!("Landmarks: {:?}", face.landmarks);

                let [x, y, w, h] = face.bbox;

                let x1 = x as u32;
                let y1 = y as u32;

                let x2 = ((x + w) as u32).min(img.width() - 1);

                let y2 = ((y + h) as u32).min(img.height() - 1);

                let green = Rgb([0, 255, 0]);
                let red = Rgb([255, 0, 0]);

                // Bounding box.
                for xx in x1..=x2 {
                    img.put_pixel(xx, y1, green);
                    img.put_pixel(xx, y2, green);
                }

                for yy in y1..=y2 {
                    img.put_pixel(x1, yy, green);
                    img.put_pixel(x2, yy, green);
                }

                // Facial landmarks.
                for point in &face.landmarks {
                    let px = point[0].round() as i64;
                    let py = point[1].round() as i64;

                    for dx in -3..=3 {
                        for dy in -3..=3 {
                            let xx = px + dx;
                            let yy = py + dy;

                            if xx >= 0
                                && yy >= 0
                                && xx < img.width() as i64
                                && yy < img.height() as i64
                            {
                                img.put_pixel(xx as u32, yy as u32, red);
                            }
                        }
                    }
                }
            }

            img.save(output)?;

            println!("\nOutput saved: {}", output);
        }

        Some("align") | Some("embed") | Some("compare") => {
            face_engine::recognition::run(&args)?;
        }

        _ => {
            println!("Available commands:");
            println!("  scan-faces <folder> [cache_directory] [--strict]");
            println!("  cache-status [cache_directory]");
            println!("  detect-multiscale <image> [threshold] [max_side] [output]");
            println!("  inspect");
            println!("  detect <image> [threshold] [max_side] [output]");

            println!("  align <image> [output_directory]");
            println!("  embed <image>");
            println!("  compare <image1> <image2> [threshold]");
        }
    }

    Ok(())
}
