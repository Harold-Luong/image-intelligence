use anyhow::{Result, ensure};
use image::RgbImage;

use super::thumbnail::create_thumbnail;
use sha2::{Digest, Sha256};
use std::path::PathBuf;

use super::alignment::align_face;
use super::sface::{
    SFace,
    SFACE_MODEL_PATH,
    cosine_similarity,
};
use super::yunet::{YuNet, MODEL_PATH};

const SCALES: [u32; 3] = [320, 640, 1280];
const DETECTION_THRESHOLD: f32 = 0.65;

fn detect_and_align(
    detector: &mut YuNet,
    path: &str,
) -> Result<Vec<RgbImage>> {
    let image = image::open(path)?.to_rgb8();

    let faces = detector.detect_multiscale(
        &image,
        DETECTION_THRESHOLD,
        &SCALES,
    )?;

    println!("Image: {}", path);
    println!("Detected faces: {}", faces.len());

    let mut aligned_faces = Vec::new();

    for face in faces {
        aligned_faces.push(
            align_face(&image, &face.landmarks)?
        );
    }

    Ok(aligned_faces)
}

fn embed_single(
    detector: &mut YuNet,
    recognizer: &mut SFace,
    path: &str,
) -> Result<Vec<f32>> {
    let faces = detect_and_align(detector, path)?;

    ensure!(
        faces.len() == 1,
        "Expected exactly one face in {}, found {}",
        path,
        faces.len()
    );

    recognizer.embed(&faces[0])
}

pub fn run(args: &[String]) -> Result<()> {
    match args.get(1).map(String::as_str) {
        
    Some("align") => {
        let path = args.get(2)
            .ok_or_else(|| {
                anyhow::anyhow!("Missing image path")
            })?;

        // Read original image and calculate its SHA-256.
        let bytes = std::fs::read(path)?;
        let hash = format!("{:x}", Sha256::digest(&bytes));

        let image = image::load_from_memory(&bytes)?.to_rgb8();

        let aligned_dir = args.get(3)
            .map(|s| PathBuf::from(s.as_str()))
            .unwrap_or_else(|| {
                PathBuf::from("data/faces/aligned").join(&hash)
            });

        let thumbnail_dir =
            PathBuf::from("data/faces/thumbnails").join(&hash);

        let mut detector = YuNet::new(MODEL_PATH)?;

        // Run YuNet only once for the detection pipeline.
        let faces = detector.detect_multiscale(
            &image,
            DETECTION_THRESHOLD,
            &SCALES,
        )?;

        println!("Image: {}", path);
        println!("Image SHA256: {}", hash);
        println!("Detected faces: {}", faces.len());

        ensure!(!faces.is_empty(), "No face detected");

        std::fs::create_dir_all(&aligned_dir)?;
        std::fs::create_dir_all(&thumbnail_dir)?;

        // Check output paths before writing any files.
        for i in 0..faces.len() {
            let name = format!("face_{:03}.png", i + 1);

            ensure!(
                !aligned_dir.join(&name).exists()
                    && !thumbnail_dir.join(&name).exists(),
                "Output already exists: {}",
                name
            );
        }

        for (i, face) in faces.iter().enumerate() {
            let name = format!("face_{:03}.png", i + 1);

            let aligned = align_face(
                &image,
                &face.landmarks,
            )?;

            let thumbnail = create_thumbnail(
                &image,
                &face.bbox,
            )?;

            let aligned_path = aligned_dir.join(&name);
            let thumbnail_path = thumbnail_dir.join(&name);

            aligned.save(&aligned_path)?;
            thumbnail.save(&thumbnail_path)?;

            println!("\nFace #{}", i + 1);
            println!("Confidence: {:.4}", face.confidence);
            println!("Aligned: {}", aligned_path.display());
            println!("Thumbnail: {}", thumbnail_path.display());
        }

        println!("\n=== Face Export Completed ===");
        println!("Total faces: {}", faces.len());
        println!("Aligned images: {}", faces.len());
        println!("Thumbnails: {}", faces.len());
        println!("Aligned directory: {}", aligned_dir.display());
        println!("Thumbnail directory: {}", thumbnail_dir.display());
    }


        Some("embed") => {
            let path = args.get(2)
                .ok_or_else(|| {
                    anyhow::anyhow!("Missing image path")
                })?;

            let mut detector = YuNet::new(MODEL_PATH)?;
            let mut recognizer =
                SFace::new(SFACE_MODEL_PATH)?;

            let embedding = embed_single(
                &mut detector,
                &mut recognizer,
                path,
            )?;

            println!("\nEmbedding size: {}", embedding.len());

            println!("Embedding: {:?}", embedding);

            let norm = embedding.iter()
                .map(|v| v * v)
                .sum::<f32>()
                .sqrt();

            println!("L2 norm: {:.6}", norm);
        }

        Some("compare") => {
            let path_a = args.get(2)
                .ok_or_else(|| {
                    anyhow::anyhow!("Missing first image")
                })?;

            let path_b = args.get(3)
                .ok_or_else(|| {
                    anyhow::anyhow!("Missing second image")
                })?;

            let threshold = args.get(4)
                .map(|v| v.parse::<f32>())
                .transpose()?
                .unwrap_or(0.363);

            ensure!(
                threshold.is_finite()
                    && (0.0..=1.0).contains(&threshold),
                "Invalid recognition threshold"
            );

            let mut detector = YuNet::new(MODEL_PATH)?;
            let mut recognizer =
                SFace::new(SFACE_MODEL_PATH)?;

            let a = embed_single(
                &mut detector,
                &mut recognizer,
                path_a,
            )?;

            let b = embed_single(
                &mut detector,
                &mut recognizer,
                path_b,
            )?;

            let score = cosine_similarity(&a, &b)?;

            println!("\n=== Face Comparison ===");
            println!("Model: SFace");
            println!("Dimensions: {}", a.len());
            println!("Cosine similarity: {:.6}", score);
            println!("Threshold: {:.3}", threshold);

            if score >= threshold {
                println!("Result: MATCH_CANDIDATE");
            } else {
                println!("Result: NO_MATCH");
            }
        }

        _ => {
            anyhow::bail!("Unknown recognition command");
        }
    }

    Ok(())
}
