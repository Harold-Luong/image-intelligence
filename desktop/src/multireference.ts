import type { CacheStats, MultiScaleOptions } from './multiscale';
export type FusionMode = 'max' | 'average' | 'centroid' | 'hybrid';
export interface FusionWeights { max_weight: number; average_weight: number; centroid_weight: number }
export const defaultFusionWeights = (): FusionWeights => ({ max_weight: 0.5, average_weight: 0.3, centroid_weight: 0.2 });
export interface MultiReferenceOptions { mode: FusionMode; weights: FusionWeights; multiscale: MultiScaleOptions | null }
export interface ReferenceInfo { id: string; image_path: string; width: number; height: number; degraded: boolean; cache_hit: boolean }
export interface MultiReferenceMetadata {
    references: ReferenceInfo[]; rejected_references: { image_path: string; reason: string }[];
    configuration: MultiReferenceOptions; applied_weights: number[] | null; single_reference_compatibility: boolean;
    centroid_available: boolean; cache: CacheStats; feature_extraction_ms: number; similarity_ms: number; sort_ms: number;
}
export interface FusionBreakdown {
    max_similarity: number; average_similarity: number; centroid_similarity: number | null; final_similarity: number;
    reference_scores: number[]; best_reference_id: string; degraded: boolean;
}
