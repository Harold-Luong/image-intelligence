//! Exact view comparison. All strategies are experimental, not identity probabilities.
use crate::{
    cosine_similarity,
    embedding_cache::valid_embedding,
    multiscale::{ImageView, MultiScaleFeatures},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScoringStrategy {
    GlobalOnly,
    WeightedAverage,
    MaximumSimilarity,
    Balanced,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MultiScaleOptions {
    pub full_image: bool,
    pub upper_region: bool,
    pub lower_region: bool,
    pub cross_view: bool,
    pub strategy: ScoringStrategy,
    /// Global, full, upper, lower; normalized over available same-view comparisons.
    pub weights: [f32; 4],
}
impl Default for MultiScaleOptions {
    fn default() -> Self {
        Self {
            full_image: true,
            upper_region: true,
            lower_region: true,
            cross_view: true,
            strategy: ScoringStrategy::WeightedAverage,
            weights: [0.30, 0.30, 0.25, 0.15],
        }
    }
}
impl MultiScaleOptions {
    pub fn views(&self) -> Vec<ImageView> {
        ImageView::ALL
            .into_iter()
            .filter(|v| match v {
                ImageView::Global => true,
                ImageView::FullImage => self.full_image,
                ImageView::UpperRegion => self.upper_region,
                ImageView::LowerRegion => self.lower_region,
            })
            .collect()
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.weights.iter().all(|v| v.is_finite() && *v >= 0.),
            "Weights must be finite and non-negative"
        );
        if self.strategy == ScoringStrategy::WeightedAverage {
            ensure!(
                self.views()
                    .iter()
                    .map(|v| self.weights[v.index()] as f64)
                    .sum::<f64>()
                    > 0.,
                "Enable at least one positive view weight"
            );
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct ViewScore {
    pub query_view: ImageView,
    pub candidate_view: ImageView,
    pub similarity: f32,
}
#[derive(Debug, Serialize)]
pub struct ScoreBreakdown {
    pub global_similarity: Option<f32>,
    pub full_image_similarity: Option<f32>,
    pub upper_region_similarity: Option<f32>,
    pub lower_region_similarity: Option<f32>,
    pub best_cross_view_similarity: Option<f32>,
    pub best_match: ViewScore,
    pub final_similarity: f32,
    pub comparisons: Vec<ViewScore>,
    pub available_views: Vec<ImageView>,
    pub missing_query_views: Vec<ImageView>,
    pub missing_candidate_views: Vec<ImageView>,
    pub applied_weights: [f32; 4],
    pub degraded: bool,
}
pub fn compare_features(
    query: &MultiScaleFeatures,
    candidate: &MultiScaleFeatures,
    options: &MultiScaleOptions,
) -> Result<ScoreBreakdown> {
    options.validate()?;
    let views = options.views();
    let get = |f: &MultiScaleFeatures, v: ImageView| f.get(&v).is_some_and(|e| valid_embedding(e));
    let missing_query_views: Vec<_> = views.iter().copied().filter(|v| !get(query, *v)).collect();
    let missing_candidate_views: Vec<_> = views
        .iter()
        .copied()
        .filter(|v| !get(candidate, *v))
        .collect();
    let mut comparisons = Vec::new();
    let mut same = [None; 4];
    for &q in &views {
        for &c in &views {
            let compatible = q == c
                || (options.cross_view
                    && matches!(
                        (q, c),
                        (
                            ImageView::FullImage,
                            ImageView::UpperRegion | ImageView::LowerRegion
                        ) | (
                            ImageView::UpperRegion | ImageView::LowerRegion,
                            ImageView::FullImage
                        )
                    ));
            if !compatible || !get(query, q) || !get(candidate, c) {
                continue;
            }
            let score = cosine_similarity(&query[&q], &candidate[&c]).clamp(-1., 1.);
            if q == c {
                same[q.index()] = Some(score);
            }
            comparisons.push(ViewScore {
                query_view: q,
                candidate_view: c,
                similarity: score,
            });
        }
    }
    let best = |items: Vec<&ViewScore>| {
        items
            .into_iter()
            .max_by(|a, b| {
                a.similarity
                    .total_cmp(&b.similarity)
                    .then_with(|| b.query_view.cmp(&a.query_view))
                    .then_with(|| b.candidate_view.cmp(&a.candidate_view))
            })
            .cloned()
    };
    let best_match = best(comparisons.iter().collect()).context("No valid view comparisons")?;
    let cross = best(
        comparisons
            .iter()
            .filter(|s| s.query_view != s.candidate_view)
            .collect(),
    );
    let mut applied_weights = [0.; 4];
    let final_similarity = match options.strategy {
        ScoringStrategy::GlobalOnly => {
            applied_weights[0] = 1.;
            same[0].context("Global embedding unavailable")?
        }
        ScoringStrategy::MaximumSimilarity => best_match.similarity,
        ScoringStrategy::WeightedAverage => {
            let total: f64 = (0..4)
                .filter(|&i| same[i].is_some())
                .map(|i| options.weights[i] as f64)
                .sum();
            ensure!(total > 0., "No available view has a positive weight");
            let mut score = 0.;
            for i in 0..4 {
                if let Some(s) = same[i] {
                    applied_weights[i] = (options.weights[i] as f64 / total) as f32;
                    score += s * applied_weights[i];
                }
            }
            score
        }
        // G has 50%, mean of available non-global same-view scores 30%,
        // best permitted non-global comparison 20%; renormalize available terms.
        ScoringStrategy::Balanced => {
            let regional: Vec<_> = same[1..].iter().flatten().copied().collect();
            let best_region = best(
                comparisons
                    .iter()
                    .filter(|s| {
                        s.query_view != ImageView::Global && s.candidate_view != ImageView::Global
                    })
                    .collect(),
            );
            let mut numerator = 0.;
            let mut denominator = 0.;
            if let Some(g) = same[0] {
                numerator += 0.5 * g;
                denominator += 0.5;
            }
            if !regional.is_empty() {
                numerator += 0.3 * regional.iter().sum::<f32>() / regional.len() as f32;
                denominator += 0.3;
            }
            if let Some(r) = best_region {
                numerator += 0.2 * r.similarity;
                denominator += 0.2;
            }
            ensure!(denominator > 0., "No valid balanced terms");
            numerator / denominator
        }
    }
    .clamp(-1., 1.);
    Ok(ScoreBreakdown {
        global_similarity: same[0],
        full_image_similarity: same[1],
        upper_region_similarity: same[2],
        lower_region_similarity: same[3],
        best_cross_view_similarity: cross.map(|s| s.similarity),
        best_match,
        final_similarity,
        comparisons,
        available_views: views
            .into_iter()
            .filter(|v| same[v.index()].is_some())
            .collect(),
        degraded: !missing_query_views.is_empty() || !missing_candidate_views.is_empty(),
        missing_query_views,
        missing_candidate_views,
        applied_weights,
    })
}
