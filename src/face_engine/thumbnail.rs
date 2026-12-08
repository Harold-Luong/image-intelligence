use anyhow::{Result, ensure};
use image::{RgbImage, imageops};

pub const THUMBNAIL_SIZE: u32 = 256;
pub const FACE_EXPANSION: f32 = 1.5;

pub fn create_thumbnail(
    image: &RgbImage,
    bbox: &[f32; 4],
) -> Result<RgbImage> {
    let [x, y, w, h] = *bbox;

    ensure!(
        bbox.iter().all(|v| v.is_finite())
            && w > 0.0 && h > 0.0,
        "Invalid bounding box"
    );

    let (iw, ih) = image.dimensions();

    ensure!(iw > 0 && ih > 0, "Empty image");

    let cx = x + w / 2.0;
    let cy = y + h / 2.0;

    // Expand face region to include surrounding details.
    let side = (w.max(h) * FACE_EXPANSION)
        .ceil()
        .clamp(1.0, iw.min(ih) as f32) as u32;

    let left = (cx - side as f32 / 2.0)
        .round()
        .clamp(0.0, (iw - side) as f32) as u32;

    let top = (cy - side as f32 / 2.0)
        .round()
        .clamp(0.0, (ih - side) as f32) as u32;

    let cropped = imageops::crop_imm(
        image,
        left,
        top,
        side,
        side,
    ).to_image();

    Ok(imageops::resize(
        &cropped,
        THUMBNAIL_SIZE,
        THUMBNAIL_SIZE,
        imageops::FilterType::Lanczos3,
    ))
}
