//! Versioned spatial views and independent, content-addressed feature caching.
use crate::{
    embedding_cache::{EmbeddingCache, valid_embedding},
    preprocess,
};
use anyhow::{Result, ensure};
use image::{
    Rgb, RgbImage,
    imageops::{self, FilterType},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, io::Cursor, path::Path, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageView {
    Global,
    FullImage,
    UpperRegion,
    LowerRegion,
}
impl ImageView {
    pub const ALL: [Self; 4] = [
        Self::Global,
        Self::FullImage,
        Self::UpperRegion,
        Self::LowerRegion,
    ];
    pub fn index(self) -> usize {
        self as usize
    }
    pub fn cache_key(self, global_key: &str) -> String {
        if self == Self::Global {
            global_key.to_owned()
        } else {
            format!("{global_key}:cls:{self:?}:rgb-letterbox-124-116-104-catmullrom-crop65ceil-v1")
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct ViewGeometry {
    /// Source-image region in pixels. Global crops after resizing; see resized_crop.
    pub source_region: [u32; 4],
    pub resized_size: [u32; 2],
    pub resized_crop: Option<[u32; 4]>,
    pub padding: [u32; 4], // left, top, right, bottom
}

pub fn view_geometry(width: u32, height: u32, view: ImageView) -> Result<ViewGeometry> {
    ensure!(width > 0 && height > 0, "Empty image");
    if view == ImageView::Global {
        let scale = 256.0 / width.min(height) as f64;
        let (w, h) = (
            (width as f64 * scale) as u32,
            (height as f64 * scale) as u32,
        );
        return Ok(ViewGeometry {
            source_region: [0, 0, width, height],
            resized_size: [w, h],
            resized_crop: Some([(w - 224) / 2, (h - 224) / 2, 224, 224]),
            padding: [0; 4],
        });
    }
    let h = if matches!(view, ImageView::UpperRegion | ImageView::LowerRegion) {
        (u64::from(height) * 65).div_ceil(100) as u32
    } else {
        height
    };
    let y = if view == ImageView::LowerRegion {
        height - h
    } else {
        0
    };
    let scale = 224.0 / width.max(h) as f64;
    let w2 = ((width as f64 * scale).round() as u32).clamp(1, 224);
    let h2 = ((h as f64 * scale).round() as u32).clamp(1, 224);
    let (left, top) = ((224 - w2) / 2, (224 - h2) / 2);
    Ok(ViewGeometry {
        source_region: [0, y, width, h],
        resized_size: [w2, h2],
        resized_crop: None,
        padding: [left, top, 224 - w2 - left, 224 - h2 - top],
    })
}

/// These exact pixels are both normalized for inference and returned for preview.
pub fn render_view(image: &RgbImage, view: ImageView) -> Result<RgbImage> {
    let g = view_geometry(image.width(), image.height(), view)?;
    if view == ImageView::Global {
        return Ok(preprocess::global_image(image));
    }
    let [x, y, w, h] = g.source_region;
    let region = imageops::crop_imm(image, x, y, w, h);
    let resized = imageops::resize(
        &*region,
        g.resized_size[0],
        g.resized_size[1],
        FilterType::CatmullRom,
    );
    let mut output = RgbImage::from_pixel(224, 224, Rgb([124, 116, 104]));
    imageops::replace(
        &mut output,
        &resized,
        g.padding[0] as i64,
        g.padding[1] as i64,
    );
    Ok(output)
}

#[derive(Serialize)]
pub struct ViewPreview {
    pub view: ImageView,
    pub geometry: ViewGeometry,
    pub png: Vec<u8>,
}
pub fn preview_views(path: &Path) -> Result<Vec<ViewPreview>> {
    let image = image::open(path)?.to_rgb8();
    ImageView::ALL
        .into_iter()
        .map(|view| {
            let mut png = Cursor::new(Vec::new());
            render_view(&image, view)?.write_to(&mut png, image::ImageFormat::Png)?;
            Ok(ViewPreview {
                view,
                geometry: view_geometry(image.width(), image.height(), view)?,
                png: png.into_inner(),
            })
        })
        .collect()
}

pub type MultiScaleFeatures = BTreeMap<ImageView, Arc<Vec<f32>>>;
#[derive(Default)]
pub struct FeatureMemory {
    model_key: String,
    entries: BTreeMap<String, MultiScaleFeatures>,
}
impl FeatureMemory {
    pub fn clear(&mut self) {
        self.entries.clear();
    }
    fn use_model(&mut self, key: &str) {
        if self.model_key != key {
            self.entries.clear();
            self.model_key = key.to_owned();
        }
    }
}
#[derive(Default, Debug, Serialize)]
pub struct CacheStats {
    pub global_cache_hits: usize,
    pub multiscale_cache_hits: usize,
    pub memory_hits: usize,
    pub new_global_embeddings: usize,
    pub new_multiscale_embeddings: usize,
    pub identical_views_reused: usize,
    pub inference_ms: u64,
}

/// Decode only when a view is missing; one decoder and one caller-owned session per operation.
/// Cache writes are keyed to the exact decoded bytes, even if a file is concurrently replaced.
#[cfg(test)]
#[allow(clippy::too_many_arguments)] // Compatibility helper for existing extraction tests.
pub(crate) fn load_features(
    path: &Path,
    hash: &str,
    views: &[ImageView],
    cache: &EmbeddingCache,
    memory: &mut FeatureMemory,
    stats: &mut CacheStats,
    infer: impl FnMut(Vec<f32>) -> Result<Vec<f32>>,
    phase: impl FnMut(&str),
    warnings: &mut Vec<String>,
) -> Result<MultiScaleFeatures> {
    load_features_cancellable(
        path,
        hash,
        views,
        cache,
        memory,
        stats,
        infer,
        phase,
        warnings,
        &Default::default(),
    )
}

#[allow(clippy::too_many_arguments)] // Existing extraction dependencies plus cooperative cancellation.
pub(crate) fn load_features_cancellable(
    path: &Path,
    hash: &str,
    views: &[ImageView],
    cache: &EmbeddingCache,
    memory: &mut FeatureMemory,
    stats: &mut CacheStats,
    mut infer: impl FnMut(Vec<f32>) -> Result<Vec<f32>>,
    mut phase: impl FnMut(&str),
    warnings: &mut Vec<String>,
    cancellation: &crate::search_control::SearchCancellation,
) -> Result<MultiScaleFeatures> {
    cancellation.check()?;
    memory.use_model(cache.model_key());
    phase("loading_cache");
    let mut features = MultiScaleFeatures::new();
    for &view in views {
        cancellation.check()?;
        let mem = memory.entries.get(hash).and_then(|f| f.get(&view)).cloned();
        let value = if let Some(v) = mem {
            stats.memory_hits += 1;
            Some(v)
        } else {
            cache.get_view(hash, view)?.map(Arc::new)
        };
        if let Some(value) = value {
            if view == ImageView::Global {
                stats.global_cache_hits += 1;
            } else {
                stats.multiscale_cache_hits += 1;
            }
            features.insert(view, value);
        }
    }
    if features.len() != views.len() {
        let bytes = std::fs::read(path)?;
        ensure!(
            format!("{:x}", Sha256::digest(&bytes)) == hash,
            "Image changed before feature extraction"
        );
        let image = image::load_from_memory(&bytes)?.to_rgb8();
        // Compare exact 224x224 RGB pixels (normalization is deterministic).
        let mut rendered: Vec<(RgbImage, Arc<Vec<f32>>)> = Vec::new();
        for &view in views {
            if let Some(v) = features.get(&view) {
                rendered.push((render_view(&image, view)?, Arc::clone(v)));
            }
        }
        phase("generating_views");
        for &view in views {
            cancellation.check()?;
            if features.contains_key(&view) {
                continue;
            }
            let outcome = (|| -> Result<_> {
                let pixels = render_view(&image, view)?;
                let vector = if let Some((_, v)) = rendered.iter().find(|(p, _)| *p == pixels) {
                    stats.identical_views_reused += 1;
                    Arc::clone(v)
                } else {
                    let tensor = preprocess::normalize(&pixels);
                    let started = std::time::Instant::now();
                    let outcome = infer(tensor);
                    stats.inference_ms += started.elapsed().as_millis() as u64;
                    let v = outcome?;
                    cancellation.check()?;
                    ensure!(valid_embedding(&v), "Invalid embedding for {view:?}");
                    if view == ImageView::Global {
                        stats.new_global_embeddings += 1;
                    } else {
                        stats.new_multiscale_embeddings += 1;
                    }
                    Arc::new(v)
                };
                cache.put_view(hash, view, &vector)?;
                rendered.push((pixels, Arc::clone(&vector)));
                Ok(vector)
            })();
            match outcome {
                Ok(v) => {
                    features.insert(view, v);
                }
                Err(e) => warnings.push(format!("{} / {view:?}: {e:#}", path.display())),
            }
        }
    }
    cancellation.check()?;
    // 500 candidates plus up to 20 references. SQLite remains authoritative.
    if !memory.entries.contains_key(hash) && memory.entries.len() >= 520 {
        memory.entries.pop_first();
    }
    memory
        .entries
        .entry(hash.to_owned())
        .or_default()
        .extend(features.clone());
    Ok(features)
}

#[cfg(test)]
mod tests;
