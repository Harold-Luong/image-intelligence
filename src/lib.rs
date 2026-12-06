pub mod model;
pub mod preprocess;
pub mod folder_scan;
pub mod embedding_cache;
pub mod duplicates;

pub use model::DinoV2;

pub fn cosine_similarity(
    a: &[f32],
    b: &[f32],
) -> f32 {
    assert_eq!(a.len(), b.len());

    a.iter()
        .zip(b)
        .map(|(x, y)| x * y)
        .sum()
}
