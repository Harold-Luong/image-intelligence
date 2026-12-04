use anyhow::{ensure, Result};
use ort::{
    session::Session,
    value::Tensor,
};
use std::path::Path;

use crate::preprocess::{preprocess, IMAGE_SIZE};

pub const EMBEDDING_SIZE: usize = 384;

pub struct DinoV2 {
    session: Session,
}

impl DinoV2 {
    pub fn new(
        model_path: impl AsRef<Path>,
    ) -> Result<Self> {
        let session = Session::builder()?
            .with_intra_threads(4)?
            .commit_from_file(model_path)?;

        Ok(Self { session })
    }

    pub fn embed(
        &mut self,
        image_path: impl AsRef<Path>,
    ) -> Result<Vec<f32>> {
        let data = preprocess(image_path)?;

        let input = Tensor::from_array((
            [1_usize, 3, IMAGE_SIZE, IMAGE_SIZE],
            data.into_boxed_slice(),
        ))?;

        let outputs = self.session.run(
            ort::inputs![
                "pixel_values" => input
            ],
        )?;

        let (shape, values) = outputs["last_hidden_state"]
            .try_extract_tensor::<f32>()?;

        ensure!(
            shape.len() == 3
                && shape[0] == 1
                && shape[1] == 257
                && shape[2] == EMBEDDING_SIZE as i64,
            "Unexpected output shape: {:?}",
            shape
        );

        // Extract CLS token.
        let mut embedding =
            values[..EMBEDDING_SIZE].to_vec();

        // L2 normalization.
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

        Ok(embedding)
    }
}