//! Fusion operates on per-reference scores, never on flattened crop embeddings.
use crate::embedding_cache::valid_embedding;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FusionMode {
    Max,
    Average,
    Centroid,
    #[default]
    Hybrid,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HybridFusionConfig {
    pub max_weight: f32,
    pub average_weight: f32,
    pub centroid_weight: f32,
}
impl Default for HybridFusionConfig {
    fn default() -> Self {
        Self {
            max_weight: 0.5,
            average_weight: 0.3,
            centroid_weight: 0.2,
        }
    }
}
impl HybridFusionConfig {
    pub fn normalized(&self) -> Result<[f32; 3]> {
        let weights = [self.max_weight, self.average_weight, self.centroid_weight];
        ensure!(
            weights.iter().all(|w| w.is_finite() && *w >= 0.),
            "Trọng số fusion phải hữu hạn và không âm"
        );
        let sum: f64 = weights.iter().map(|w| *w as f64).sum();
        ensure!(sum > 0., "Cần ít nhất một trọng số fusion lớn hơn 0");
        Ok(weights.map(|w| (w as f64 / sum) as f32))
    }
}

pub fn centroid(embeddings: &[&[f32]]) -> Result<Option<Vec<f32>>> {
    ensure!(!embeddings.is_empty(), "Không có embedding tham chiếu");
    ensure!(
        embeddings.iter().all(|e| valid_embedding(e)),
        "Embedding tham chiếu phải có 384 giá trị hữu hạn, đã chuẩn hóa L2"
    );
    let mut mean = vec![0f64; 384];
    for e in embeddings {
        for (m, v) in mean.iter_mut().zip(*e) {
            *m += *v as f64 / embeddings.len() as f64;
        }
    }
    let norm = mean.iter().map(|v| v * v).sum::<f64>().sqrt();
    if norm <= 1e-6 {
        return Ok(None);
    }
    Ok(Some(mean.iter().map(|v| (v / norm) as f32).collect()))
}

#[derive(Debug, Serialize)]
pub struct SimilarityBreakdown {
    pub max_similarity: f32,
    pub average_similarity: f32,
    pub centroid_similarity: Option<f32>,
    pub final_similarity: f32,
    /// Same order as response references; IDs and paths are supplied there.
    pub reference_scores: Vec<f32>,
    pub best_reference_id: String,
    pub degraded: bool,
}

pub fn applied_weights(
    mode: FusionMode,
    config: &HybridFusionConfig,
    has_centroid: bool,
) -> Result<[f32; 3]> {
    let mut weights = config.normalized()?;
    match mode {
        FusionMode::Max => Ok([1., 0., 0.]),
        FusionMode::Average => Ok([0., 1., 0.]),
        FusionMode::Centroid => {
            ensure!(
                has_centroid,
                "Centroid gần bằng 0; hãy chọn MAX hoặc AVERAGE"
            );
            Ok([0., 0., 1.])
        }
        FusionMode::Hybrid => {
            if !has_centroid {
                weights[2] = 0.;
                let sum = weights[0] as f64 + weights[1] as f64;
                ensure!(
                    sum > 0.,
                    "Centroid không khả dụng và các trọng số còn lại bằng 0"
                );
                weights = weights.map(|v| (v as f64 / sum) as f32);
            }
            Ok(weights)
        }
    }
}

pub fn fuse(
    scores: &[f32],
    centroid_score: Option<f32>,
    weights: [f32; 3],
) -> Result<(f32, f32, f32)> {
    ensure!(
        !scores.is_empty()
            && scores
                .iter()
                .all(|s| s.is_finite() && (-1.0..=1.0).contains(s)),
        "Điểm tham chiếu không hợp lệ"
    );
    ensure!(
        centroid_score.is_none_or(|s| s.is_finite() && (-1.0..=1.0).contains(&s)),
        "Điểm centroid không hợp lệ"
    );
    ensure!(
        weights.iter().all(|w| w.is_finite() && *w >= 0.)
            && (weights.iter().sum::<f32>() - 1.).abs() < 1e-5,
        "Trọng số áp dụng chưa được chuẩn hóa"
    );
    ensure!(
        weights[2] == 0. || centroid_score.is_some(),
        "Thiếu điểm centroid"
    );
    let max = scores.iter().copied().max_by(f32::total_cmp).unwrap();
    let avg = (scores.iter().map(|s| *s as f64).sum::<f64>() / scores.len() as f64) as f32;
    let final_score =
        (weights[0] * max + weights[1] * avg + weights[2] * centroid_score.unwrap_or(0.))
            .clamp(-1., 1.);
    Ok((max, avg, final_score))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modes_and_documented_example() {
        let config = HybridFusionConfig::default();
        for (mode, expected) in [
            (FusionMode::Max, 0.92),
            (FusionMode::Average, 0.76),
            (FusionMode::Centroid, 0.81),
            (FusionMode::Hybrid, 0.85),
        ] {
            let (_, _, score) = fuse(
                &[0.92, 0.65, 0.71],
                Some(0.81),
                applied_weights(mode, &config, true).unwrap(),
            )
            .unwrap();
            assert!((score - expected).abs() < 1e-6);
        }
    }
    #[test]
    fn normalization_rejects_bad_values_and_handles_large_finite_weights() {
        for bad in [-1., f32::NAN, f32::INFINITY] {
            assert!(
                HybridFusionConfig {
                    max_weight: bad,
                    ..Default::default()
                }
                .normalized()
                .is_err()
            );
        }
        assert!(
            HybridFusionConfig {
                max_weight: 0.,
                average_weight: 0.,
                centroid_weight: 0.
            }
            .normalized()
            .is_err()
        );
        assert_eq!(
            HybridFusionConfig {
                max_weight: f32::MAX,
                average_weight: f32::MAX,
                centroid_weight: 0.
            }
            .normalized()
            .unwrap(),
            [0.5, 0.5, 0.]
        );
        assert_eq!(
            HybridFusionConfig {
                max_weight: 5.,
                average_weight: 3.,
                centroid_weight: 2.
            }
            .normalized()
            .unwrap(),
            [0.5, 0.3, 0.2]
        );
    }
    #[test]
    fn centroid_equal_contribution_degeneracy_and_invalid_vectors() {
        let mut a = vec![0.; 384];
        a[0] = 1.;
        let mut b = vec![0.; 384];
        b[1] = 1.;
        let c = centroid(&[&a, &b]).unwrap().unwrap();
        assert!((c[0] - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-6);
        assert_eq!(c[0], c[1]);
        b[1] = 0.;
        b[0] = -1.;
        assert!(centroid(&[&a, &b]).unwrap().is_none());
        b[1] = 1e-8;
        assert!(centroid(&[&a, &b]).unwrap().is_none());
        assert!(centroid(&[]).is_err());
        assert!(centroid(&[&[0.; 384]]).is_err());
        assert!(centroid(&[&[1.; 383]]).is_err());
        b[0] = f32::NAN;
        assert!(centroid(&[&b]).is_err());
        let w = applied_weights(FusionMode::Hybrid, &HybridFusionConfig::default(), false).unwrap();
        assert!((w[0] - 0.625).abs() < 1e-6);
        assert!(
            applied_weights(FusionMode::Centroid, &HybridFusionConfig::default(), false).is_err()
        );
    }
}
