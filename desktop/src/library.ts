export interface CollectionInfo {
    directory: string;
    indexed_images: number;
    total_images: number;
    failed: number;
    cache_hits: number;
    inferred: number;
    warnings: string[];
}

export interface LibraryProgress {
    phase: string;
    processed: number;
    total: number;
    failed: number;
}
