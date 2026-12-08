use anyhow::Result;
use ort::{session::Session, value::Tensor};
use std::path::Path;
use std::time::Instant;

pub const MODEL_PATH: &str = "models/face_detection_yunet_2026may.onnx";

pub struct YuNet {
    session: Session,
}

impl YuNet {
    pub fn new(model_path: impl AsRef<Path>) -> Result<Self> {
        let start = Instant::now();

        let session = Session::builder()?
            .with_intra_threads(4)?
            .commit_from_file(model_path)?;

        println!("Model loaded: {:?}", start.elapsed());

        Ok(Self { session })
    }

    pub fn inspect(&mut self) -> Result<()> {
        let width = 320_usize;
        let height = 320_usize;

        let data = vec![0.0_f32; 3 * width * height];

        let input = Tensor::from_array(([1_usize, 3, height, width], data.into_boxed_slice()))?;

        println!("Input shape: [1, 3, 320, 320]");

        let start = Instant::now();

        let outputs = self.session.run(ort::inputs![input])?;

        println!("Inference time: {:?}", start.elapsed());

        let names = [
            "cls_8", "cls_16", "cls_32", "obj_8", "obj_16", "obj_32", "bbox_8", "bbox_16",
            "bbox_32", "kps_8", "kps_16", "kps_32",
        ];

        for name in names {
            let (shape, values) = outputs[name].try_extract_tensor::<f32>()?;

            println!("{:<10} Shape: {:?}, Values: {}", name, shape, values.len());
        }

        println!("YuNet inspection completed.");

        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct FaceDetection {
    pub confidence: f32,
    pub bbox: [f32; 4],
    pub landmarks: [[f32; 2]; 5],
}

impl YuNet {
    pub fn detect(
        &mut self,
        image: &image::RgbImage,
        threshold: f32,
        max_side: u32,
    ) -> Result<Vec<FaceDetection>> {
        self.detect_with_nms(image, threshold, max_side, 0.3)
    }

    pub fn detect_with_nms(
        &mut self,
        image: &image::RgbImage,
        threshold: f32,
        max_side: u32,
        nms_iou: f32,
    ) -> Result<Vec<FaceDetection>> {
        anyhow::ensure!(
            nms_iou.is_finite() && (0.0..=1.0).contains(&nms_iou),
            "Invalid NMS IoU"
        );
        let candidates = self.candidates(image, threshold, max_side)?;
        Ok(filter_candidates(candidates, threshold, nms_iou))
    }

    /// Complete decoded candidates in model traversal order, before top-K and NMS.
    pub fn candidates(
        &mut self,
        image: &image::RgbImage,
        threshold: f32,
        max_side: u32,
    ) -> Result<Vec<FaceDetection>> {
        anyhow::ensure!(
            threshold.is_finite() && (0.0..=1.0).contains(&threshold),
            "Invalid threshold"
        );

        anyhow::ensure!((32..=4096).contains(&max_side), "Invalid max_side");

        let (ow, oh) = image.dimensions();

        anyhow::ensure!(ow > 0 && oh > 0, "Empty image");

        let scale = (max_side as f32 / ow.max(oh) as f32).min(1.0);

        let rw = ((ow as f32 * scale).round() as u32).max(1);
        let rh = ((oh as f32 * scale).round() as u32).max(1);

        let resized = image::imageops::resize(image, rw, rh, image::imageops::FilterType::Triangle);

        // Pad to multiples of 32.
        let w = (rw as usize).div_ceil(32) * 32;
        let h = (rh as usize).div_ceil(32) * 32;

        let plane = w * h;
        let mut data = vec![0.0_f32; 3 * plane];

        // RGB -> BGR, HWC -> CHW.
        for (x, y, pixel) in resized.enumerate_pixels() {
            let i = y as usize * w + x as usize;

            data[i] = pixel[2] as f32;
            data[plane + i] = pixel[1] as f32;
            data[2 * plane + i] = pixel[0] as f32;
        }

        let input = Tensor::from_array(([1_usize, 3, h, w], data.into_boxed_slice()))?;

        println!("Input size: {} x {}", w, h);

        let start = Instant::now();

        let outputs = self.session.run(ort::inputs![input])?;

        println!("Inference time: {:?}", start.elapsed());

        let sx = ow as f32 / rw as f32;
        let sy = oh as f32 / rh as f32;

        let mut faces = Vec::new();

        for stride in [8_usize, 16, 32] {
            let cols = w / stride;
            let rows = h / stride;
            let count = cols * rows;
            let s = stride as f32;

            let (_, cls) = outputs[format!("cls_{stride}").as_str()].try_extract_tensor::<f32>()?;

            let (_, obj) = outputs[format!("obj_{stride}").as_str()].try_extract_tensor::<f32>()?;

            let (_, bbox) =
                outputs[format!("bbox_{stride}").as_str()].try_extract_tensor::<f32>()?;

            let (_, kps) = outputs[format!("kps_{stride}").as_str()].try_extract_tensor::<f32>()?;

            anyhow::ensure!(
                cls.len() == count
                    && obj.len() == count
                    && bbox.len() == count * 4
                    && kps.len() == count * 10,
                "Unexpected output size at stride {stride}"
            );

            for i in 0..count {
                let score = (cls[i].clamp(0.0, 1.0) * obj[i].clamp(0.0, 1.0)).sqrt();

                if !score.is_finite() || score < threshold {
                    continue;
                }

                let col = (i % cols) as f32;
                let row = (i / cols) as f32;

                let b = i * 4;

                let cx = (col + bbox[b]) * s;
                let cy = (row + bbox[b + 1]) * s;

                let bw = bbox[b + 2].exp() * s;
                let bh = bbox[b + 3].exp() * s;

                if ![cx, cy, bw, bh].iter().all(|v| v.is_finite()) {
                    continue;
                }

                let x1 = ((cx - bw / 2.0) * sx).clamp(0.0, ow as f32);

                let y1 = ((cy - bh / 2.0) * sy).clamp(0.0, oh as f32);

                let x2 = ((cx + bw / 2.0) * sx).clamp(0.0, ow as f32);

                let y2 = ((cy + bh / 2.0) * sy).clamp(0.0, oh as f32);

                if x2 <= x1 || y2 <= y1 {
                    continue;
                }

                let mut landmarks = [[0.0_f32; 2]; 5];

                for n in 0..5 {
                    landmarks[n][0] = (col + kps[i * 10 + n * 2]) * s * sx;

                    landmarks[n][1] = (row + kps[i * 10 + n * 2 + 1]) * s * sy;
                }

                if !landmarks.iter().flatten().all(|v| v.is_finite()) {
                    continue;
                }

                faces.push(FaceDetection {
                    confidence: score,
                    bbox: [x1, y1, x2 - x1, y2 - y1],
                    landmarks,
                });
            }
        }

        Ok(faces)
    }
}

/// Stable sorting preserves candidate ordinal for equal scores.
pub fn filter_candidates(
    mut faces: Vec<FaceDetection>,
    threshold: f32,
    nms_iou: f32,
) -> Vec<FaceDetection> {
    faces.retain(|f| f.confidence >= threshold);
    faces.sort_by(|a, b| b.confidence.total_cmp(&a.confidence));
    faces.truncate(5000);
    suppress(faces, nms_iou)
}

pub fn suppress(mut faces: Vec<FaceDetection>, nms_iou: f32) -> Vec<FaceDetection> {
    faces.sort_by(|a, b| b.confidence.total_cmp(&a.confidence));
    let mut selected: Vec<FaceDetection> = Vec::new();
    for face in faces {
        if selected
            .iter()
            .all(|f| bbox_iou(&face.bbox, &f.bbox) <= nms_iou)
        {
            selected.push(face);
        }
    }
    selected
}

fn bbox_iou(a: &[f32; 4], b: &[f32; 4]) -> f32 {
    let x1 = a[0].max(b[0]);
    let y1 = a[1].max(b[1]);

    let x2 = (a[0] + a[2]).min(b[0] + b[2]);
    let y2 = (a[1] + a[3]).min(b[1] + b[3]);

    let intersection = (x2 - x1).max(0.0) * (y2 - y1).max(0.0);

    let union = a[2] * a[3] + b[2] * b[3] - intersection;

    if union > 0.0 {
        intersection / union
    } else {
        0.0
    }
}

impl YuNet {
    pub fn detect_multiscale(
        &mut self,
        image: &image::RgbImage,
        threshold: f32,
        scales: &[u32],
    ) -> Result<Vec<FaceDetection>> {
        self.detect_multiscale_with_nms(image, threshold, scales, 0.3, 0.3, || Ok(()))
    }

    pub fn detect_multiscale_with_nms(
        &mut self,
        image: &image::RgbImage,
        threshold: f32,
        scales: &[u32],
        local_nms: f32,
        global_nms: f32,
        check_cancelled: impl Fn() -> Result<()>,
    ) -> Result<Vec<FaceDetection>> {
        anyhow::ensure!(
            global_nms.is_finite() && (0.0..=1.0).contains(&global_nms),
            "Invalid global NMS IoU"
        );
        anyhow::ensure!(!scales.is_empty(), "At least one scale is required");

        anyhow::ensure!(
            scales.iter().all(|s| (32..=4096).contains(s)),
            "Invalid scale"
        );

        let (width, height) = image.dimensions();

        anyhow::ensure!(width > 0 && height > 0, "Empty image");

        let start = Instant::now();

        // Avoid repeated inference at identical resolutions.
        let original_max = width.max(height).max(32);

        let mut effective_scales: Vec<u32> =
            scales.iter().map(|s| (*s).min(original_max)).collect();

        effective_scales.sort_unstable();
        effective_scales.dedup();

        println!("\nMulti-scale Face Detection");
        println!("Scales: {:?}", effective_scales);
        println!("Threshold: {}", threshold);

        let mut all_faces: Vec<FaceDetection> = Vec::new();

        for scale in effective_scales {
            check_cancelled()?;
            println!("\n--- Scale: {} ---", scale);

            let scale_start = Instant::now();

            let faces = self.detect_with_nms(image, threshold, scale, local_nms)?;

            println!("Detected faces: {}", faces.len());
            println!("Scale time: {:?}", scale_start.elapsed());

            all_faces.extend(faces);
        }

        let before_nms = all_faces.len();

        // Highest confidence first.
        all_faces.sort_by(|a, b| b.confidence.total_cmp(&a.confidence));

        // Global Non-Maximum Suppression.
        let mut selected: Vec<FaceDetection> = Vec::new();

        for face in all_faces {
            if selected
                .iter()
                .all(|existing| bbox_iou(&face.bbox, &existing.bbox) <= global_nms)
            {
                selected.push(face);
            }
        }

        println!("\n--- Multi-scale Summary ---");
        println!("Before Global NMS: {}", before_nms);
        println!("After Global NMS: {}", selected.len());
        println!("Duplicates removed: {}", before_nms - selected.len());
        println!("Total time: {:?}", start.elapsed());

        Ok(selected)
    }
}
