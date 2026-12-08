export interface FaceConfig {
    threshold: number;
    multiscale: boolean;
    max_side: number;
    local_nms: number;
    global_nms: number;
}
export const defaultFaceConfig = (): FaceConfig => ({ threshold: 0.6, multiscale: true, max_side: 1280, local_nms: 0.3, global_nms: 0.3 });
export interface ProcessedFace {
    id: string;
    index: number;
    confidence: number;
    bbox: [number, number, number, number];
    landmarks: [number, number][];
    aligned_path: string | null;
    thumbnail_path: string | null;
    embedding_ready: boolean;
    excluded: boolean;
    error: string | null;
}
export interface FaceResult {
    id: string;
    source_path: string;
    image_sha256: string;
    preview_path: string;
    width: number;
    height: number;
    config: FaceConfig;
    faces: ProcessedFace[];
    elapsed_ms: number;
}
export interface FacePair { a: string; b: string; score: number }
export interface FaceSearchHit { face: FolderFace; query_face_id: string; score: number }
export interface FaceSearchImage {
    source_path: string;
    preview_path: string;
    width: number;
    height: number;
    score: number;
    hits: FaceSearchHit[];
}
export interface FaceSearchResult {
    scan_id: string;
    query_id: string;
    query_face_ids: string[];
    threshold: number;
    exclude_query_image: boolean;
    images: FaceSearchImage[];
    compared_faces: number;
    elapsed_ms: number;
}
export interface FaceComparison { pairs: FacePair[]; elapsed_ms: number }
export interface FolderFace {
    id: string;
    source_path: string;
    image_sha256: string;
    preview_path: string;
    width: number;
    height: number;
    face_index: number;
    confidence: number;
    bbox: [number, number, number, number];
    thumbnail_path: string;
    aligned_path: string;
}
export interface FaceFolderGroup {
    id: number;
    representative_id: string;
    face_ids: string[];
    source_images: number;
    average_similarity: number | null;
    minimum_similarity: number | null;
}
export interface FaceFolderResult {
    scan_id: string;
    directory: string;
    config: FaceConfig;
    threshold: number;
    total_images: number;
    processed_images: number;
    failed_images: number;
    failed_faces: number;
    images_with_faces: number;
    no_face_images: string[];
    faces: FolderFace[];
    groups: FaceFolderGroup[];
    excluded_ids: string[];
    issues: { path: string; message: string }[];
    scan_elapsed_ms: number;
    grouping_elapsed_ms: number;
}
export interface FaceFolderProgress {
    phase: string;
    processed: number;
    total: number;
    faces: number;
    failed: number;
    current_path: string | null;
}
export function fileName(path: string) { return path.split(/[\\/]/).pop() || path; }
