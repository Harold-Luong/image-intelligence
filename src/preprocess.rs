use anyhow::Result;
use image::imageops::{self, FilterType};
use std::path::Path;

pub const IMAGE_SIZE: usize = 224;

const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const STD: [f32; 3] = [0.229, 0.224, 0.225];

pub fn preprocess(path: impl AsRef<Path>) -> Result<Vec<f32>> {
    let image = image::open(path)?.to_rgb8();
    Ok(normalize(&global_image(&image)))
}

/// The legacy resize-to-256 / center-crop pipeline, shared without changing pixels.
pub fn global_image(image: &image::RgbImage) -> image::RgbImage {
    let (width, height) = image.dimensions();

    let scale = 256.0 / width.min(height) as f64;

    let new_width = (width as f64 * scale) as u32;
    let new_height = (height as f64 * scale) as u32;

    let resized = imageops::resize(image, new_width, new_height, FilterType::CatmullRom);

    let x = (new_width - 224) / 2;
    let y = (new_height - 224) / 2;

    imageops::crop_imm(&resized, x, y, 224, 224).to_image()
}

pub fn normalize(cropped: &image::RgbImage) -> Vec<f32> {
    let plane = IMAGE_SIZE * IMAGE_SIZE;

    let mut tensor = vec![0.0_f32; 3 * plane];

    for (x, y, pixel) in cropped.enumerate_pixels() {
        let index = y as usize * IMAGE_SIZE + x as usize;

        for c in 0..3 {
            let value = pixel[c] as f32 / 255.0;

            tensor[c * plane + index] = (value - MEAN[c]) / STD[c];
        }
    }

    tensor
}
