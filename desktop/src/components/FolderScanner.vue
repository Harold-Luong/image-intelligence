<script setup lang="ts">
import { ref } from "vue";
import {
    invoke,
    Channel,
    convertFileSrc,
} from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

interface ScanProgress {
    phase: string;
    processed: number;
    total: number;
    failed: number;
}

interface ImageResult {
    path: string;
    similarity: number;
}

interface ImageGroup {
    id: number;
    representative: string;
    average_similarity: number | null;
    minimum_similarity: number | null;
    similarity_matrix: number[][] | null;
    images: ImageResult[];
}

interface ScanResult {
    total: number;
    processed: number;
    failed: number;
    elapsed_ms: number;
    threshold: number;
    groups: ImageGroup[];
    errors: string[];
    cache_hits: number;
    inferred: number;
}

const directory = ref("");
const threshold = ref(0.8);
const loading = ref(false);
const error = ref("");
const result = ref<ScanResult | null>(null);

const progress = ref<ScanProgress>({
    phase: "idle",
    processed: 0,
    total: 0,
    failed: 0,
});

const hideSingletons = ref(false);

async function selectFolder() {
    try {
        const selected = await open({
            directory: true,
            multiple: false,
            recursive: true,
        });

        if (typeof selected === "string") {
            directory.value = selected;
            result.value = null;
            error.value = "";
        }
    } catch (e) {
        error.value = String(e);
    }
}

async function startScan() {
    if (!directory.value || loading.value) return;

    loading.value = true;
    result.value = null;
    error.value = "";

    progress.value = {
        phase: "scanning",
        processed: 0,
        total: 0,
        failed: 0,
    };

    const onProgress = new Channel<ScanProgress>();

    onProgress.onmessage = (message) => {
        progress.value = message;
    };

    try {
        result.value = await invoke<ScanResult>(
            "scan_images",
            {
                directory: directory.value,
                threshold: threshold.value,
                onProgress,
            }
        );

        progress.value.phase = "completed";
    } catch (e) {
        error.value = String(e);
        progress.value.phase = "failed";
    } finally {
        loading.value = false;
    }
}

async function reclusterImages() {
    if (!result.value || loading.value) return;

    loading.value = true;
    error.value = "";

    progress.value.phase = "clustering";

    try {
        result.value = await invoke<ScanResult>(
            "recluster_images",
            {
                threshold: threshold.value,
            }
        );

        progress.value.phase = "completed";
    } catch (e) {
        error.value = String(e);
        progress.value.phase = "failed";
    } finally {
        loading.value = false;
    }
}

function fileName(path: string) {
    return path.split(/[\\/]/).pop() || path;
}

function similarityLabel(score: number): string {
    if (score >= 0.9999) return "Nearly Identical";
    if (score >= 0.95) return "Very High Similarity";
    if (score >= 0.80) return "High Similarity";
    if (score >= 0.65) return "Moderate Similarity";
    if (score >= 0.50) return "Low Similarity";

    return "Weak Similarity";
}

function similarityColor(score: number): string {
    if (score >= 0.95) return "#4ade80";
    if (score >= 0.80) return "#60a5fa";
    if (score >= 0.65) return "#facc15";
    if (score >= 0.50) return "#fb923c";

    return "#f87171";
}

function formatScore(score: number | null): string {
    return score === null ? "N/A" : score.toFixed(4);
}
</script>

<template>
    <section class="folder-scanner">
        <header>
            <h2>Folder Scanner</h2>
            <p>Automatic visual similarity grouping</p>
        </header>

        <div class="scanner-panel">
            <div class="folder-row">
                <div class="folder-path">
                    {{ directory || "Select an image folder" }}
                </div>

                <button :disabled="loading" @click="selectFolder">
                    Browse
                </button>
            </div>

            <div class="threshold-row">
                <span>Similarity Threshold</span>

                <strong>
                    {{ threshold.toFixed(2) }}
                </strong>
            </div>

            <input v-model.number="threshold" type="range" min="0.30" max="1" step="0.01" :disabled="loading" />

            <button class="scan-button" :disabled="!directory || loading" @click="startScan">
                {{ loading ? "Processing..." : "Start Scan" }}
            </button>
            <button class="recluster-button" :disabled="!result || loading" @click="reclusterImages">
                Apply Threshold
            </button>

            <p class="threshold-hint">
                Regroup existing images without running
                DINOv2 inference again.
            </p>
        </div>

        <div v-if="loading" class="scanner-panel">
            <h3>{{ progress.phase }}</h3>

            <progress :value="progress.processed" :max="progress.total || 1" />

            <p>
                {{ progress.processed }} /
                {{ progress.total }} images
            </p>

            <p>Failed: {{ progress.failed }}</p>
        </div>

        <p v-if="error" class="scan-error">
            {{ error }}
        </p>

        <template v-if="result">
            <div class="stats-grid">
                <div class="stat-card">
                    <span>Cache Hits</span>
                    <strong>{{ result.cache_hits }}</strong>
                    <p v-if="result.processed > 0" class="cache-info">
                        Last scan cache hit rate:
                        {{
                            (
                                result.cache_hits /
                                result.processed * 100
                            ).toFixed(2)
                        }}%
                    </p>
                </div>

                <div class="stat-card">
                    <span>New Embeddings</span>
                    <strong>{{ result.inferred }}</strong>
                </div>

                <div class="stat-card">
                    <span>Images</span>
                    <strong>{{ result.processed }}</strong>
                </div>

                <div class="stat-card">
                    <span>Groups</span>
                    <strong>{{ result.groups.length }}</strong>
                </div>

                <div class="stat-card">
                    <span>Failed</span>
                    <strong>{{ result.failed }}</strong>
                </div>

                <div class="stat-card">
                    <span>Elapsed</span>
                    <strong>
                        {{ (result.elapsed_ms / 1000).toFixed(2) }}s
                    </strong>
                </div>
            </div>

            <p>
                Applied threshold:
                {{ result.threshold.toFixed(2) }}
            </p>

            <label class="filter-row">
                <input v-model="hideSingletons" type="checkbox" />
                Hide single-image groups
            </label>

            <div v-for="group in result.groups.filter(g => !hideSingletons || g.images.length > 1)" :key="group.id"
                class="group-panel">
                <div class="group-header">
                    <h3>
                        Group {{ String(group.id).padStart(3, "0") }}
                    </h3>

                    <span>{{ group.images.length }} images</span>
                </div>

                <div class="group-stats">
                    <div class="group-stat">
                        <span>Reference Image</span>

                        <strong>
                            {{ fileName(group.representative) }}
                        </strong>
                    </div>

                    <div class="group-stat">
                        <span>Average Similarity</span>

                        <strong>
                            {{ formatScore(group.average_similarity) }}
                        </strong>
                    </div>

                    <div class="group-stat">
                        <span>Minimum Similarity</span>

                        <strong>
                            {{ formatScore(group.minimum_similarity) }}
                        </strong>
                    </div>
                </div>

                <div class="gallery">
                    <div v-for="image in group.images" :key="image.path" class="thumbnail-card">
                        <img :src="convertFileSrc(image.path)" :alt="fileName(image.path)" loading="lazy" />

                        <div class="image-details">
                            <span class="image-name" :title="image.path">
                                {{ fileName(image.path) }}
                            </span>

                            <template v-if="image.path === group.representative">
                                <span class="reference-label">
                                    Reference Image
                                </span>

                                <strong class="similarity-score">
                                    1.0000
                                </strong>

                                <small>
                                    Group reference
                                </small>
                            </template>

                            <template v-else>
                                <small>
                                    Compared with:
                                    {{ fileName(group.representative) }}
                                </small>

                                <strong class="similarity-score" :style="{
                                    color: similarityColor(image.similarity)
                                }">
                                    {{ image.similarity.toFixed(4) }}
                                </strong>

                                <small :style="{
                                    color: similarityColor(image.similarity)
                                }">
                                    {{ similarityLabel(image.similarity) }}
                                </small>
                            </template>
                        </div>

                    </div>
                </div>

                <details v-if="group.similarity_matrix && group.images.length > 1" class="matrix-panel">
                    <summary>
                        View Similarity Matrix
                    </summary>

                    <p class="matrix-description">
                        Cosine similarity between every pair
                        of images in this group.
                    </p>

                    <div class="matrix-scroll">
                        <table class="similarity-table">
                            <thead>
                                <tr>
                                    <th>Image</th>

                                    <th v-for="image in group.images" :key="image.path">
                                        {{ fileName(image.path) }}
                                    </th>
                                </tr>
                            </thead>

                            <tbody>
                                <tr v-for="(row, i) in group.similarity_matrix" :key="i">
                                    <th>
                                        {{ fileName(group.images[i]?.path ?? "") }}
                                    </th>

                                    <td v-for="(score, j) in row" :key="j" :style="{
                                        color: similarityColor(score),
                                        backgroundColor:
                                            i === j ? '#334155' : '#111827'
                                    }">
                                        {{ score.toFixed(4) }}
                                    </td>
                                </tr>
                            </tbody>
                        </table>
                    </div>
                </details>

                <p v-else-if="group.images.length > 30" class="matrix-description">
                    Similarity matrix is disabled for groups
                    containing more than 30 images.
                </p>

            </div>

            <details v-if="result.errors.length">
                <summary>Processing warnings</summary>

                <p v-for="(message, index) in result.errors" :key="index" class="scan-error">
                    {{ message }}
                </p>
            </details>
        </template>
    </section>
</template>

<style scoped>
.folder-scanner {
    margin-top: 32px;
}

.recluster-button {
    width: 100%;
    margin-top: 12px;
    background: #0f766e;
    color: white;
}

.threshold-hint {
    color: #94a3b8;
    font-size: 12px;
}

.cache-info {
    color: #4ade80;
    font-size: 14px;
}

.stats-grid {
    grid-template-columns:
        repeat(auto-fit, minmax(140px, 1fr));
}

.scanner-panel,
.group-panel {
    background: #1f2937;
    padding: 20px;
    border-radius: 12px;
    margin-bottom: 20px;
}

.folder-row,
.threshold-row,
.group-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
}

.folder-path {
    flex: 1;
    min-width: 0;
    padding: 12px;
    background: #111827;
    border-radius: 8px;
    overflow-wrap: anywhere;
}

.threshold-row {
    margin-top: 24px;
}

input[type="range"] {
    width: 100%;
    margin: 16px 0;
    accent-color: #60a5fa;
}

.scan-button {
    width: 100%;
    background: #2563eb;
    color: white;
}

.stats-grid {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 12px;
    margin: 24px 0;
}

.stat-card {
    display: flex;
    flex-direction: column;
    gap: 10px;
    background: #1f2937;
    padding: 16px;
    border-radius: 10px;
}

.stat-card span {
    color: #9ca3af;
}

.stat-card strong {
    font-size: 24px;
}

.gallery {
    display: grid;
    grid-template-columns:
        repeat(auto-fill, minmax(150px, 1fr));
    gap: 12px;
}

.thumbnail-card {
    min-width: 0;
    background: #111827;
    border-radius: 8px;
    overflow: hidden;
}

.thumbnail-card img {
    display: block;
    width: 100%;
    aspect-ratio: 3 / 4;
    object-fit: contain;
}

.image-details {
    padding: 10px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 12px;
}

.image-details span {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
}

.image-details strong {
    color: #60a5fa;
}

.filter-row {
    display: flex;
    gap: 8px;
    margin-bottom: 20px;
}

.scan-error {
    color: #f87171;
    overflow-wrap: anywhere;
}

.group-stats {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 12px;
    margin: 12px 0 20px;
}

.group-stat {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    background: #111827;
    padding: 14px;
    border-radius: 8px;
}

.group-stat span {
    color: #94a3b8;
    font-size: 12px;
}

.group-stat strong {
    color: #60a5fa;
    font-size: 18px;
    overflow-wrap: anywhere;
}

.image-name {
    color: #f1f5f9;
    font-weight: 600;
}

.image-details small {
    color: #94a3b8;
    font-size: 11px;
    overflow-wrap: anywhere;
}

.image-details .reference-label {
    color: #93c5fd;
    font-size: 11px;
    font-weight: 600;
}

.image-details .similarity-score {
    font-size: 22px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
}

.matrix-panel {
    margin-top: 20px;
    background: #111827;
    padding: 16px;
    border-radius: 8px;
}

.matrix-panel summary {
    cursor: pointer;
    color: #93c5fd;
    font-weight: 600;
}

.matrix-description {
    color: #94a3b8;
    font-size: 12px;
    margin: 12px 0;
}

.matrix-scroll {
    overflow-x: auto;
}

.similarity-table {
    width: 100%;
    border-collapse: collapse;
    font-size: 12px;
}

.similarity-table th,
.similarity-table td {
    padding: 12px;
    border: 1px solid #374151;
    text-align: center;
    white-space: nowrap;
}

.similarity-table th {
    background: #1f2937;
    color: #cbd5e1;
}

.similarity-table td {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
}
</style>
