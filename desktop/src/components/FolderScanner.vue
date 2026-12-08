<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { invoke, convertFileSrc } from "@tauri-apps/api/core";
import type { CollectionInfo } from '../library';
import AppIcon from "./AppIcon.vue";
import ImagePreview from "./ImagePreview.vue";
const props = defineProps<{ collection: CollectionInfo | null; collectionVersion: number }>();
const emit = defineEmits<{ 'busy-change': [busy: boolean] }>();

interface ImageResult { path: string; similarity: number }
interface ImageGroup {
    id: number;
    representative: string;
    average_similarity: number | null;
    minimum_similarity: number | null;
    similarity_matrix: number[][] | null;
    images: ImageResult[];
}
interface ScanResult {
    total: number; processed: number; failed: number; elapsed_ms: number; threshold: number;
    groups: ImageGroup[]; errors: string[]; cache_hits: number; inferred: number;
}

const directory = computed(() => props.collection?.directory || "");
const threshold = ref(0.8);
const loading = ref(false);
const error = ref("");
const result = ref<ScanResult | null>(null);
const previewPath = ref("");
const hideSingletons = ref(true);
watch(() => props.collectionVersion, () => { result.value = null; previewPath.value = ''; error.value = ''; });
watch(loading, value => emit('busy-change', value), { flush: 'sync' });
const visibleGroups = computed(() => (result.value?.groups ?? []).filter(
    (group) => !hideSingletons.value || group.images.length > 1
));
const visibleImages = computed(() => visibleGroups.value.reduce((sum, group) => sum + group.images.length, 0));
const thresholdChanged = computed(() => result.value !== null && Math.abs(threshold.value - result.value.threshold) > 0.00001);
const presets = [{ value: 0.6, label: "Rộng" }, { value: 0.8, label: "Cân bằng" }, { value: 0.95, label: "Rất giống" }];

async function groupImages() {
    if (!props.collection?.indexed_images || loading.value) return;
    loading.value = true; error.value = '';
    try {
        result.value = await invoke<ScanResult>('recluster_images', { threshold: threshold.value });
    } catch (e) { error.value = String(e); }
    finally { loading.value = false; }
}

function fileName(path: string) { return path.split(/[\\/]/).filter(Boolean).pop() || path; }
function formatScore(score: number | null) { return score === null ? '—' : score.toFixed(4); }
function scoreColor(score: number) { return score >= 0.95 ? 'var(--accent)' : score >= 0.8 ? 'var(--blue)' : 'var(--amber)'; }
</script>

<template>
    <section class="page scan-page" aria-labelledby="scan-heading">
        <div class="page-heading">
            <div><h1 id="scan-heading">Nhóm ảnh giống nhau</h1>
                <p>Gom các ảnh giống nhau từ thư mục đã quét. Không cần quét lại khi đổi cách nhóm.</p></div>
            <span class="page-number">01 / THƯ VIỆN</span>
        </div>
        <div class="scan-layout">
            <aside class="scan-controls" aria-label="Thiết lập quét">
                <section class="panel setup-panel">
                    <h2>Mức độ giống để vào cùng nhóm</h2>
                    <p v-if="directory" class="selected-path">Đang nhóm trong: {{ directory }}</p>
                    <p v-else class="field-note">Chọn và quét thư mục ảnh dùng chung ở phía trên.</p>
                    <div class="threshold-value"><label for="similarity-threshold">Ngưỡng nhóm ảnh</label><output for="similarity-threshold">{{ threshold.toFixed(2) }}</output></div>
                    <input id="similarity-threshold" v-model.number="threshold" type="range" min="0.30" max="1" step="0.01" :disabled="loading" aria-describedby="similarity-threshold-note" />
                    <div class="range-labels"><span>0.30 · Rộng hơn</span><span>1.00 · Chặt hơn</span></div>
                    <div class="preset-row"><button v-for="preset in presets" :key="preset.value"
                        :class="{ selected: threshold === preset.value }" :aria-pressed="threshold === preset.value"
                        :disabled="loading" @click="threshold = preset.value">{{ preset.label }}</button></div>
                    <p id="similarity-threshold-note" class="field-note"><strong>Phân nhóm nghiêm ngặt:</strong>
                        mọi cặp ảnh trong cùng nhóm đều phải có điểm tương đồng lớn hơn hoặc bằng ngưỡng đã đặt.
                        Ngưỡng càng cao, điều kiện vào nhóm càng chặt.</p>
                    <button class="button primary full-width" :disabled="!collection?.indexed_images || loading || (result !== null && !thresholdChanged)" @click="groupImages">
                        <span v-if="loading" class="spinner"></span><AppIcon v-else name="grid" :size="18" />
                        {{ loading ? 'Đang nhóm ảnh…' : result ? 'Áp dụng cách nhóm mới' : 'Nhóm ảnh' }}
                    </button>
                    <p class="field-note">Sử dụng dữ liệu đã phân tích từ thư mục dùng chung.</p>
                </section>
                <div class="cache-note"><AppIcon name="shield" :size="18" /><div><strong>Dữ liệu đã lưu</strong>
                    <p>Đặc trưng ảnh được lưu trên máy và dùng lại khi ảnh không đổi. Kết quả nhóm chỉ giữ trong phiên hiện tại.</p></div></div>
            </aside>

            <div class="scan-workspace" :aria-busy="loading">
                <div class="workspace-heading"><div><h2>Kết quả phân nhóm</h2><p>{{ result ? `${result.processed} ảnh đã xử lý trong thư mục` : 'Các nhóm ảnh sẽ xuất hiện tại đây' }}</p></div>
                    <span v-if="result && !loading" class="badge success"><AppIcon name="check" :size="14" /> Hoàn tất</span>
                    <span v-else class="badge">{{ loading ? 'Đang xử lý' : 'Chưa nhóm' }}</span>
                </div>
                <p v-if="error" class="error-banner" role="alert">{{ error }}</p>
                <section v-if="loading" class="panel progress-panel" role="status">
                    <strong>Đang nhóm ảnh từ dữ liệu đã quét…</strong><progress aria-label="Tiến độ nhóm ảnh" />
                </section>
                <section v-if="!result && !loading" class="panel empty-workspace">
                    <div class="empty-art" aria-hidden="true"><div class="art-card back"><AppIcon name="image" :size="34" /></div>
                        <div class="art-card front"><AppIcon name="image" :size="44" /><span></span></div><span class="art-spark"><AppIcon name="spark" :size="18" /></span></div>
                    <h2>Chưa có nhóm ảnh</h2>
                    <p>{{ collection ? 'Chọn mức độ giống rồi nhấn Nhóm ảnh.' : 'Quét thư mục ảnh dùng chung ở phía trên để bắt đầu.' }}</p>
                    <button v-if="collection" class="button secondary" :disabled="loading" @click="groupImages"><AppIcon name="grid" :size="18" />Nhóm ảnh từ thư mục đã quét</button>
                </section>
                <template v-if="result">
                    <div class="stats-grid">
                        <article class="stat-card"><span>Ảnh đã xử lý</span><strong>{{ result.processed }}<small> / {{ result.total }}</small></strong></article>
                        <article class="stat-card"><span>Nhóm hiển thị</span><strong class="accent">{{ visibleGroups.length }}<small> / {{ result.groups.length }}</small></strong></article>
                        <article class="stat-card"><span>Dùng lại cache</span><strong>{{ result.cache_hits }}<small> ảnh</small></strong></article>
                        <article class="stat-card"><span>Thời gian phân nhóm</span><strong>{{ (result.elapsed_ms / 1000).toFixed(2) }}<small> s</small></strong></article>
                    </div>
                    <div class="scan-summary"><span>Phân tích mới: <b>{{ result.inferred }}</b> ảnh · Lỗi: <b>{{ result.failed }}</b> ảnh <span class="muted">(lần quét gần nhất)</span></span></div>
                    <div class="results-toolbar"><label class="filter-toggle"><input v-model="hideSingletons" type="checkbox" /> Chỉ nhóm từ 2 ảnh</label>
                        <span>{{ visibleImages }} ảnh hiển thị <span class="toolbar-dot">·</span> Ngưỡng {{ result.threshold.toFixed(2) }}</span></div>
                    <div v-if="thresholdChanged" class="pending-banner"><span>Ngưỡng mới {{ threshold.toFixed(2) }} chưa được áp dụng.</span>
                        <button class="text-button" :disabled="loading" @click="groupImages">Nhóm lại ảnh <AppIcon name="arrow" :size="14" /></button></div>
                    <section v-if="!visibleGroups.length" class="panel empty-filter" role="status">
                        <AppIcon name="grid" :size="30" /><h3>Chưa có nhóm phù hợp</h3>
                        <p>{{ hideSingletons ? 'Không có nhóm từ 2 ảnh ở ngưỡng hiện tại. Thử giảm ngưỡng hoặc xem cả ảnh đơn.' : 'Không có nhóm ảnh ở ngưỡng hiện tại.' }}</p>
                        <button v-if="hideSingletons" class="button secondary" @click="hideSingletons = false">Hiện cả ảnh đơn</button>
                    </section>
                    <article v-for="group in visibleGroups" :key="group.id" class="panel group-panel">
                        <div class="group-heading"><div class="group-title"><span class="group-symbol"><AppIcon name="grid" :size="18" /></span>
                            <h3>Nhóm {{ String(group.id).padStart(2, '0') }}</h3><span class="badge">{{ group.images.length }} ảnh</span></div>
                            <div class="group-scores"><span>Trung bình <b>{{ formatScore(group.average_similarity) }}</b></span>
                                <span>Thấp nhất <b>{{ formatScore(group.minimum_similarity) }}</b></span></div></div>
                        <div class="gallery"><article v-for="image in group.images" :key="image.path" class="thumbnail-card">
                            <button class="thumbnail-button" :aria-label="`Xem ảnh ${fileName(image.path)}`" @click="previewPath = image.path">
                                <img :src="convertFileSrc(image.path)" :alt="fileName(image.path)" loading="lazy" />
                                <span v-if="image.path === group.representative" class="reference-badge">Ảnh tham chiếu</span>
                                <span class="expand-badge"><AppIcon name="expand" :size="15" /></span>
                            </button>
                            <div class="image-details"><strong class="truncate" :title="image.path">{{ fileName(image.path) }}</strong>
                                <div><span>{{ image.path === group.representative ? 'Mốc so sánh' : 'So với ảnh tham chiếu' }}</span>
                                    <b class="mono" :style="{ color: scoreColor(image.similarity) }">{{ image.similarity.toFixed(4) }}</b></div></div>
                        </article></div>
                        <details v-if="group.similarity_matrix && group.images.length > 1" class="matrix-panel">
                            <summary>Ma trận tương đồng <span>So sánh từng cặp ảnh</span></summary>
                            <div class="matrix-scroll" tabindex="0" :aria-label="`Ma trận nhóm ${group.id}`"><table>
                                <caption>Điểm cosine của từng cặp ảnh trong nhóm {{ group.id }}</caption>
                                <thead><tr><th scope="col">Ảnh</th><th v-for="image in group.images" :key="image.path" scope="col" :title="image.path">{{ fileName(image.path) }}</th></tr></thead>
                                <tbody><tr v-for="(row, i) in group.similarity_matrix" :key="i"><th scope="row" :title="group.images[i]?.path">{{ fileName(group.images[i]?.path ?? '') }}</th>
                                    <td v-for="(score, j) in row" :key="j" :class="{ diagonal: i === j }" :style="{ color: scoreColor(score) }">{{ score.toFixed(4) }}</td></tr></tbody>
                            </table></div>
                        </details>
                        <p v-else-if="group.images.length > 30" class="matrix-note">Ma trận khả dụng cho nhóm tối đa 30 ảnh.</p>
                    </article>
                    <p class="results-footnote">Điểm tương đồng phản ánh đặc trưng thị giác; điểm 1.0000 không xác nhận hai tệp giống hệt nhau.</p>
                    <details v-if="result.errors.length" class="panel warnings"><summary>{{ result.errors.length }} cảnh báo xử lý</summary>
                        <p v-for="(message, index) in result.errors" :key="index">{{ message }}</p></details>
                </template>
            </div>
        </div>
        <ImagePreview :path="previewPath" @close="previewPath = ''" />
    </section>
</template>
