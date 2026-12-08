pub mod duplicates;
pub mod embedding_cache;
pub mod face_engine;
pub mod folder_scan;
pub mod image_retrieval;
pub mod library;
pub mod model;
pub mod multireference_retrieval;
pub mod multiscale;
pub mod multiscale_retrieval;
pub mod multiscale_similarity;
pub mod preprocess;
pub mod reference_fusion;
pub mod retrieval_evaluation;
pub mod search_control;

pub use model::DinoV2;

pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());

    a.iter().zip(b).map(|(x, y)| x * y).sum()
}
