
use anyhow::{ensure, Result};
use dinov2_engine::{cosine_similarity, DinoV2};

use std::{
    env,
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    time::Instant,
};

struct ImageFeature {
    path: PathBuf,
    embedding: Vec<f32>,
}

// Recursively scan image files.
fn scan_images(
    dir: &Path,
    images: &mut Vec<PathBuf>,
) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let file_type = entry.file_type()?;

        if file_type.is_dir() {
            scan_images(&path, images)?;
        } else if file_type.is_file() {
            let extension = path
                .extension()
                .and_then(|ext| ext.to_str())
                .unwrap_or("")
                .to_lowercase();

            if matches!(
                extension.as_str(),
                "jpg" | "jpeg" | "png" | "webp" | "bmp"
            ) {
                images.push(path);
            }
        }
    }

    Ok(())
}

// Escape paths for CSV output.
fn csv_path(path: &Path) -> String {
    format!(
        "\"{}\"",
        path.to_string_lossy().replace('"', "\"\"")
    )
}

fn main() -> Result<()> {
    let args: Vec<String> = env::args().collect();

    ensure!(
        args.len() >= 2,
        "Usage: scan <directory> [threshold]"
    );

    let directory = Path::new(&args[1]);

    let threshold: f32 = args
        .get(2)
        .map(|s| s.parse::<f32>())
        .transpose()?
        .unwrap_or(0.80);

    ensure!(
        (0.0..=1.0).contains(&threshold),
        "Threshold must be between 0 and 1"
    );

    let start = Instant::now();

    // Step 1: Scan images.
    let mut images = Vec::new();

    scan_images(directory, &mut images)?;
    images.sort();

    ensure!(!images.is_empty(), "No images found");

    println!("Images found: {}", images.len());
    println!("Threshold: {}", threshold);

    // Step 2: Load model only once.
    let mut model = DinoV2::new(
        "models/dinov2-small.onnx"
    )?;

    // Step 3: Extract embeddings.
    let mut features = Vec::new();

    for (index, path) in images.iter().enumerate() {
        let timer = Instant::now();

        match model.embed(path) {
            Ok(embedding) => {
                println!(
                    "[{}/{}] {} - {:?}",
                    index + 1,
                    images.len(),
                    path.display(),
                    timer.elapsed()
                );

                features.push(ImageFeature {
                    path: path.clone(),
                    embedding,
                });
            }
            Err(error) => {
                eprintln!(
                    "Skipped {}: {}",
                    path.display(),
                    error
                );
            }
        }
    }

    ensure!(!features.is_empty(), "No valid images");

    println!("Embeddings: {}", features.len());

    fs::create_dir_all("output")?;

    // Step 4: Compare all image pairs.
    let mut similarity_file = BufWriter::new(
        File::create("output/similarity.csv")?
    );

    writeln!(
        similarity_file,
        "image_a,image_b,similarity,matched"
    )?;

    for i in 0..features.len() {
        for j in (i + 1)..features.len() {
            let score = cosine_similarity(
                &features[i].embedding,
                &features[j].embedding,
            )
            .clamp(-1.0, 1.0);

            writeln!(
                similarity_file,
                "{},{},{:.6},{}",
                csv_path(&features[i].path),
                csv_path(&features[j].path),
                score,
                score >= threshold
            )?;
        }
    }

    similarity_file.flush()?;

    // Step 5: Greedy clustering.
    // Every image must match all members of a group.
    let mut groups: Vec<Vec<usize>> = Vec::new();

    for i in 0..features.len() {
        let mut best_group: Option<usize> = None;
        let mut best_score = -1.0_f32;

        for (group_id, members) in
            groups.iter().enumerate()
        {
            let minimum_score = members
                .iter()
                .map(|&j| {
                    cosine_similarity(
                        &features[i].embedding,
                        &features[j].embedding,
                    )
                })
                .fold(1.0_f32, f32::min);

            if minimum_score >= threshold
                && minimum_score > best_score
            {
                best_group = Some(group_id);
                best_score = minimum_score;
            }
        }

        match best_group {
            Some(group_id) => {
                groups[group_id].push(i);
            }
            None => {
                groups.push(vec![i]);
            }
        }
    }

    // Step 6: Export groups.
    let mut groups_file = BufWriter::new(
        File::create("output/groups.csv")?
    );

    writeln!(
        groups_file,
        "group_id,image_path,group_size,similarity_to_representative"
    )?;

    for (group_id, members) in
        groups.iter().enumerate()
    {
        println!(
            "Group_{:03}: {} images",
            group_id + 1,
            members.len()
        );

        let representative = members[0];

        for &image_id in members {
            let score = cosine_similarity(
                &features[representative].embedding,
                &features[image_id].embedding,
            )
            .clamp(-1.0, 1.0);

            writeln!(
                groups_file,
                "Group_{:03},{},{},{:.6}",
                group_id + 1,
                csv_path(&features[image_id].path),
                members.len(),
                score
            )?;
        }
    }

    groups_file.flush()?;

    println!("Total images: {}", features.len());
    println!("Total groups: {}", groups.len());
    println!("Total time: {:?}", start.elapsed());

    println!("Output: output/similarity.csv");
    println!("Output: output/groups.csv");

    Ok(())
}
