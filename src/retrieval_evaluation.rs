//! Labeled, exhaustive evaluation of the same collection under different scorers.
use crate::image_retrieval::RetrievalHit;
use anyhow::{Result, ensure};
use std::collections::{BTreeMap, BTreeSet};
#[derive(Debug)]
pub struct RetrievalMetrics {
    pub precision_at_k: f64,
    pub recall_at_k: f64,
    pub average_precision: f64,
    pub false_positive_rate: Option<f64>,
    pub false_negative_rate: f64,
}
/// Requires unfiltered full ranking and one label per candidate, so skipped files
/// or incomplete annotations cannot silently inflate reported accuracy.
pub fn evaluate(
    ranked: &[RetrievalHit],
    labels: &BTreeMap<String, bool>,
    k: usize,
    threshold: f32,
) -> Result<RetrievalMetrics> {
    ensure!(
        k > 0 && threshold.is_finite() && (-1.0..=1.0).contains(&threshold),
        "Invalid evaluation cutoff"
    );
    ensure!(
        ranked.len() == labels.len() && !ranked.is_empty(),
        "Evaluation requires all labeled candidates, without exclusions or skipped files"
    );
    let unique: BTreeSet<_> = ranked.iter().map(|h| &h.image_path).collect();
    ensure!(
        unique.len() == ranked.len() && ranked.iter().all(|h| labels.contains_key(&h.image_path)),
        "Mismatched or duplicate evaluation candidates"
    );
    ensure!(
        ranked.iter().all(|h| h.similarity.is_finite())
            && ranked
                .windows(2)
                .all(|p| p[0].similarity >= p[1].similarity),
        "Expected a finite descending ranking"
    );
    let positives = labels.values().filter(|&&v| v).count();
    let negatives = labels.len() - positives;
    ensure!(
        positives > 0,
        "Each query needs at least one labeled relevant candidate"
    );
    let mut found = 0;
    let mut top = 0;
    let mut ap = 0.;
    let mut fp = 0;
    let mut fn_count = 0;
    for (i, hit) in ranked.iter().enumerate() {
        let relevant = labels[&hit.image_path];
        if relevant {
            found += 1;
            ap += found as f64 / (i + 1) as f64;
            if i < k {
                top += 1;
            }
            if hit.similarity < threshold {
                fn_count += 1;
            }
        } else if hit.similarity >= threshold {
            fp += 1;
        }
    }
    Ok(RetrievalMetrics {
        precision_at_k: top as f64 / k.min(ranked.len()) as f64,
        recall_at_k: top as f64 / positives as f64,
        average_precision: ap / positives as f64,
        false_positive_rate: (negatives > 0).then(|| fp as f64 / negatives as f64),
        false_negative_rate: fn_count as f64 / positives as f64,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn metrics_use_ranks_and_threshold_separately() {
        let ranked: Vec<_> = [("a", 0.9), ("b", 0.8), ("c", 0.6)]
            .into_iter()
            .enumerate()
            .map(|(i, (p, s))| RetrievalHit {
                rank: i + 1,
                image_path: p.into(),
                file_name: p.into(),
                similarity: s,
                is_exact_duplicate: false,
                multiscale: None,
            })
            .collect();
        let labels = BTreeMap::from([("a".into(), true), ("b".into(), false), ("c".into(), true)]);
        let m = evaluate(&ranked, &labels, 2, 0.7).unwrap();
        assert_eq!(m.precision_at_k, 0.5);
        assert_eq!(m.recall_at_k, 0.5);
        assert!((m.average_precision - 5. / 6.).abs() < 1e-8);
        assert_eq!(m.false_positive_rate, Some(1.));
        assert_eq!(m.false_negative_rate, 0.5);
        assert!(evaluate(&ranked[..2], &labels, 2, 0.7).is_err());
    }
}
