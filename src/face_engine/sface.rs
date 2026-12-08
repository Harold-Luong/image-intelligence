use anyhow::{Result, ensure};
use image::RgbImage;
use ort::{session::Session, value::Tensor};
use std::path::Path;
use std::time::Instant;

use super::alignment::FACE_SIZE;

pub const SFACE_MODEL_PATH: &str =
    "models/face_recognition_sface_2021dec.onnx";

pub const FACE_EMBEDDING_SIZE: usize = 128;

pub struct SFace {
    session: Session,
}

impl SFace {
    pub fn new(
        model_path: impl AsRef<Path>,
    ) -> Result<Self> {
        let start = Instant::now();

        let session = Session::builder()?
            .with_intra_threads(4)?
            .commit_from_file(model_path)?;

        println!("SFace loaded: {:?}", start.elapsed());

        Ok(Self { session })
    }

    pub fn embed(
        &mut self,
        face: &RgbImage,
    ) -> Result<Vec<f32>> {
        ensure!(
            face.width() == FACE_SIZE
                && face.height() == FACE_SIZE,
            "SFace requires a 112x112 aligned face"
        );

        let size = FACE_SIZE as usize;
        let plane = size * size;

        let mut data = vec![0.0_f32; 3 * plane];

        // RGB HWC -> RGB CHW.
        // Pixel range remains 0..255.
        for (x, y, pixel) in face.enumerate_pixels() {
            let i = y as usize * size + x as usize;

            data[i] = pixel[0] as f32;
            data[plane + i] = pixel[1] as f32;
            data[2 * plane + i] = pixel[2] as f32;
        }

        let input = Tensor::from_array((
            [1_usize, 3, size, size],
            data.into_boxed_slice(),
        ))?;

        let start = Instant::now();

        let outputs =
            self.session.run(ort::inputs![input])?;

        let (shape, values) =
            outputs[0].try_extract_tensor::<f32>()?;

        ensure!(
            values.len() == FACE_EMBEDDING_SIZE,
            "Unexpected SFace output: {:?}",
            shape
        );

        let mut embedding = values.to_vec();

        ensure!(
            embedding.iter().all(|v| v.is_finite()),
            "Invalid face embedding"
        );

        let norm = embedding
            .iter()
            .map(|v| v * v)
            .sum::<f32>()
            .sqrt();

        ensure!(
            norm.is_finite() && norm > 0.0,
            "Invalid embedding norm"
        );

        for value in &mut embedding {
            *value /= norm;
        }

        println!(
            "SFace inference: {:?}",
            start.elapsed()
        );

        Ok(embedding)
    }
}

pub fn cosine_similarity(
    a: &[f32],
    b: &[f32],
) -> Result<f32> {
    ensure!(
        a.len() == FACE_EMBEDDING_SIZE
            && b.len() == FACE_EMBEDDING_SIZE,
        "Invalid embedding dimensions"
    );

    let dot = a.iter()
        .zip(b.iter())
        .map(|(x, y)| x * y)
        .sum::<f32>();

    let norm_a = a.iter()
        .map(|v| v * v)
        .sum::<f32>()
        .sqrt();

    let norm_b = b.iter()
        .map(|v| v * v)
        .sum::<f32>()
        .sqrt();

    ensure!(
        norm_a.is_finite() && norm_a > 0.0
            && norm_b.is_finite() && norm_b > 0.0
            && dot.is_finite(),
        "Invalid embedding norm or score"
    );

    Ok((dot / (norm_a * norm_b)).clamp(-1.0, 1.0))
}
