//! Conservative whole-image matching, independent of semantic/AI similarity.
use anyhow::{Result, bail, ensure};
use image::{DynamicImage, ImageDecoder, ImageReader, imageops::FilterType};
use std::io::Cursor;

const SIDE: usize = 128;

#[derive(Debug)]
pub(super) struct VisualSignature {
    pub width: u32,
    pub height: u32,
    pub format: String,
    pub sharpness: f64,
    pub jpeg_quantization: Option<f64>,
    hash: u64,
    pixels: Vec<[u8; 4]>,
    luma: Vec<f64>,
}

// Read actual quantization steps rather than using compressed file size as a
// quality proxy. Smaller steps preserve more information in JPEG encoding.
fn jpeg_quantization(bytes: &[u8]) -> Option<f64> {
    if !bytes.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let (mut offset, mut sum, mut count) = (2usize, 0u64, 0u64);
    while offset + 4 <= bytes.len() {
        if bytes[offset] != 0xff {
            break;
        }
        let marker = bytes[offset + 1];
        if marker == 0xda || marker == 0xd9 {
            break;
        }
        if marker == 0xff {
            offset += 1;
            continue;
        }
        if marker == 0x01 || (0xd0..=0xd7).contains(&marker) {
            offset += 2;
            continue;
        }
        let length = u16::from_be_bytes([bytes[offset + 2], bytes[offset + 3]]) as usize;
        if length < 2 || offset + 2 + length > bytes.len() {
            break;
        }
        if marker == 0xdb {
            let end = offset + 2 + length;
            let mut position = offset + 4;
            while position < end {
                let precision = bytes[position] >> 4;
                if precision > 1 {
                    return None;
                }
                let stride = if precision == 0 { 1 } else { 2 };
                position += 1;
                if position + 64 * stride > end {
                    return None;
                }
                for _ in 0..64 {
                    sum += if stride == 1 {
                        u64::from(bytes[position])
                    } else {
                        u64::from(u16::from_be_bytes([bytes[position], bytes[position + 1]]))
                    };
                    count += 1;
                    position += stride;
                }
            }
        }
        offset += 2 + length;
    }
    (count > 0).then(|| sum as f64 / count as f64)
}

// Do not silently compare only the first frame of an animation or multi-page file.
fn animated(bytes: &[u8], format: image::ImageFormat) -> bool {
    let (mut offset, marker, big_endian) = match format {
        image::ImageFormat::Png => (8usize, b"acTL", true),
        image::ImageFormat::WebP => (12usize, b"ANIM", false),
        _ => return false,
    };
    while offset + 8 <= bytes.len() {
        let (tag, length) = if big_endian {
            (
                &bytes[offset + 4..offset + 8],
                u32::from_be_bytes(bytes[offset..offset + 4].try_into().unwrap()),
            )
        } else {
            (
                &bytes[offset..offset + 4],
                u32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().unwrap()),
            )
        };
        if tag == marker {
            return true;
        }
        let step = if big_endian {
            u64::from(length) + 12
        } else {
            u64::from(length) + 8 + u64::from(length % 2)
        };
        let Some(next) = (offset as u64)
            .checked_add(step)
            .and_then(|n| usize::try_from(n).ok())
        else {
            break;
        };
        if next > bytes.len() {
            break;
        }
        offset = next;
    }
    false
}

impl VisualSignature {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
        let format = reader
            .format()
            .ok_or_else(|| anyhow::anyhow!("Không nhận diện được định dạng ảnh"))?;
        if format == image::ImageFormat::Tiff || animated(bytes, format) {
            bail!(
                "Ảnh động/TIFF chỉ được kiểm tra trùng file, chưa so sánh toàn bộ khung hình/trang"
            );
        }
        let mut limits = image::Limits::default();
        limits.max_alloc = Some(256 * 1024 * 1024);
        reader.limits(limits);
        let mut decoder = reader.into_decoder()?;
        let (width, height) = decoder.dimensions();
        ensure!(
            u64::from(width) * u64::from(height) <= 40_000_000,
            "Ảnh trên 40 megapixel chỉ được kiểm tra trùng file"
        );
        let orientation = decoder.orientation()?;
        let mut decoded = DynamicImage::from_decoder(decoder)?;
        decoded.apply_orientation(orientation);
        let width = decoded.width();
        let height = decoded.height();
        // Premultiply alpha before filtering: hidden RGB must not affect matching.
        let rgba = decoded.into_rgba8();
        let rgb = image::RgbImage::from_fn(width, height, |x, y| {
            let p = rgba.get_pixel(x, y).0;
            image::Rgb([0, 1, 2].map(|c| {
                ((u16::from(p[c]) * u16::from(p[3]) + 127 * (255 - u16::from(p[3]))) / 255) as u8
            }))
        });
        let alpha =
            image::GrayImage::from_fn(width, height, |x, y| image::Luma([rgba.get_pixel(x, y)[3]]));
        drop(rgba);
        let small = image::imageops::resize(&rgb, SIDE as u32, SIDE as u32, FilterType::Triangle);
        let small_alpha =
            image::imageops::resize(&alpha, SIDE as u32, SIDE as u32, FilterType::Triangle);
        drop(alpha);
        let pixels: Vec<_> = small
            .pixels()
            .zip(small_alpha.pixels())
            .map(|(p, a)| [p[0], p[1], p[2], a[0]])
            .collect();
        let luma: Vec<_> = pixels
            .iter()
            .map(|p| {
                (0.299 * f64::from(p[0]) + 0.587 * f64::from(p[1]) + 0.114 * f64::from(p[2])) / 255.
            })
            .collect();
        let tiny = image::imageops::resize(&small, 9, 8, FilterType::Triangle);
        let mut hash = 0;
        for y in 0..8 {
            for x in 0..8 {
                let gray = |x| {
                    let p = tiny.get_pixel(x, y);
                    299 * u32::from(p[0]) + 587 * u32::from(p[1]) + 114 * u32::from(p[2])
                };
                hash = (hash << 1) | u64::from(gray(x) > gray(x + 1));
            }
        }
        // Evaluate all versions at the same scale. Mild smoothing reduces JPEG
        // block/noise bias; this remains a heuristic, not a source-quality oracle.
        let quality = image::imageops::resize(&rgb, 512, 512, FilterType::Triangle);
        let quality = DynamicImage::ImageRgb8(quality).into_luma8();
        let quality = image::imageops::blur(&quality, 0.8);
        let mut energy = 0.;
        for y in 1..511 {
            for x in 1..511 {
                let p = |x, y| f64::from(quality.get_pixel(x, y)[0]);
                let laplacian =
                    4. * p(x, y) - p(x - 1, y) - p(x + 1, y) - p(x, y - 1) - p(x, y + 1);
                energy += laplacian * laplacian;
            }
        }
        Ok(Self {
            width,
            height,
            format: format!("{format:?}"),
            sharpness: energy / (510. * 510.),
            jpeg_quantization: jpeg_quantization(bytes),
            hash,
            pixels,
            luma,
        })
    }

    pub fn similarity(&self, other: &Self) -> Option<f64> {
        let aspect = self.width as f64 / self.height as f64;
        let other_aspect = other.width as f64 / other.height as f64;
        if (aspect / other_aspect - 1.).abs() > 0.01 || (self.hash ^ other.hash).count_ones() > 10 {
            return None;
        }
        let error: u64 = self
            .pixels
            .iter()
            .zip(&other.pixels)
            .map(|(a, b)| (0..4).map(|c| u64::from(a[c].abs_diff(b[c]))).sum::<u64>())
            .sum();
        if error as f64 / (SIDE * SIDE * 4 * 255) as f64 > 0.025 {
            return None;
        }
        let mut sum = 0.;
        let mut weak = 0;
        for by in (0..SIDE).step_by(8) {
            for bx in (0..SIDE).step_by(8) {
                let (mut a, mut b, mut aa, mut bb, mut ab, mut color_error, mut alpha_error) =
                    (0., 0., 0., 0., 0., 0., 0.);
                for y in by..by + 8 {
                    for x in bx..bx + 8 {
                        let i = y * SIDE + x;
                        let (u, v) = (self.luma[i], other.luma[i]);
                        a += u;
                        b += v;
                        aa += u * u;
                        bb += v * v;
                        ab += u * v;
                        color_error += (0..3)
                            .map(|c| {
                                f64::from(self.pixels[i][c].abs_diff(other.pixels[i][c])) / 255.
                            })
                            .sum::<f64>();
                        alpha_error +=
                            f64::from(self.pixels[i][3].abs_diff(other.pixels[i][3])) / 255.;
                    }
                }
                // Local checks stop a shared background hiding a changed subject,
                // caption, watermark, color block or transparency region.
                if color_error / 192. > 0.08 || alpha_error / 64. > 0.02 {
                    return None;
                }
                a /= 64.;
                b /= 64.;
                let va = (aa / 64. - a * a).max(0.);
                let vb = (bb / 64. - b * b).max(0.);
                let cov = ab / 64. - a * b;
                let ssim = ((2. * a * b + 0.0001) * (2. * cov + 0.0009))
                    / ((a * a + b * b + 0.0001) * (va + vb + 0.0009));
                if ssim < 0.65 {
                    return None;
                }
                if ssim < 0.90 {
                    weak += 1;
                }
                sum += ssim;
            }
        }
        let score = (sum / 256.).clamp(-1., 1.);
        (score >= 0.97 && weak <= 12).then_some(score)
    }
}
