export type ImageView = 'global' | 'full_image' | 'upper_region' | 'lower_region';
export const viewNames: Record<ImageView, string> = { global: 'Global (cắt giữa)', full_image: 'Toàn ảnh', upper_region: 'Vùng trên 65%', lower_region: 'Vùng dưới 65%' };
export interface MultiScaleOptions {
    full_image: boolean; upper_region: boolean; lower_region: boolean; cross_view: boolean;
    strategy: 'global_only' | 'weighted_average' | 'maximum_similarity' | 'balanced';
    weights: [number, number, number, number];
}
export const defaultMultiScale = (): MultiScaleOptions => ({ full_image: true, upper_region: true, lower_region: true,
    cross_view: true, strategy: 'weighted_average', weights: [0.30, 0.30, 0.25, 0.15] });
export interface ViewScore { query_view: ImageView; candidate_view: ImageView; similarity: number }
export interface ScoreBreakdown {
    global_similarity: number | null; full_image_similarity: number | null;
    upper_region_similarity: number | null; lower_region_similarity: number | null;
    best_cross_view_similarity: number | null; best_match: ViewScore; final_similarity: number;
    comparisons: ViewScore[]; available_views: ImageView[]; missing_query_views: ImageView[];
    missing_candidate_views: ImageView[]; applied_weights: number[]; degraded: boolean;
}
export interface CacheStats { global_cache_hits: number; multiscale_cache_hits: number; memory_hits: number;
    new_global_embeddings: number; new_multiscale_embeddings: number; identical_views_reused: number; inference_ms: number }
export interface MultiScaleMetadata { search_mode: string; configuration: MultiScaleOptions; cache: CacheStats;
    feature_extraction_ms: number; similarity_ms: number; sort_ms: number }
export interface PreparationResponse { processed: number; failed: number; elapsed_ms: number; cache: CacheStats; warnings: string[] }
