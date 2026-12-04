use anyhow::{ensure, Result};
use dinov2_engine::{DinoV2, cosine_similarity};
use std::{env, time::Instant};

fn main() -> Result<()> {
    let args: Vec<String> = env::args().collect();

    ensure!(
        args.len() >= 2,
        "Usage: dinov2-engine <image1> [image2]"
    );

    let start = Instant::now();

    let mut model = DinoV2::new(
        "models/dinov2-small.onnx"
    )?;

    println!("Model loaded: {:?}", start.elapsed());

    let start = Instant::now();

    let embedding1 = model.embed(&args[1])?;

    println!(
        "Inference time: {:?}",
        start.elapsed()
    );

    println!(
        "Embedding size: {}",
        embedding1.len()
    );

    println!(
        "First 10 values: {:?}",
        &embedding1[..10]
    );

    if args.len() >= 3 {
        let embedding2 = model.embed(&args[2])?;

        let score = cosine_similarity(
            &embedding1,
            &embedding2,
        );

        println!("Cosine similarity: {:.6}", score);
    }

    Ok(())
}