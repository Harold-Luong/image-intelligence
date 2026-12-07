<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { invoke, Channel, convertFileSrc } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import AppIcon from "./AppIcon.vue";
import ImagePreview from "./ImagePreview.vue";
const props = defineProps<{ libraryVersion?: number; collectionVersion?: number }>();
const emit = defineEmits<{ 'busy-change': [busy: boolean]; 'collection-changed': [] }>();

interface ScanProgress { phase: string; processed: number; total: number; failed: number }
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

const directory = ref("");
const threshold = ref(0.8);
const loading = ref(false);
const operation = ref<"scan" | "recluster">("scan");
const resultOperation = ref<"scan" | "recluster">("scan");
const error = ref("");
const result = ref<ScanResult | null>(null);
const previewPath = ref("");
const progress = ref<ScanProgress>({ phase: "idle", processed: 0, total: 0, failed: 0 });
const hideSingletons = ref(true);
const libraryNotice = ref(false);
watch(() => props.collectionVersion, () => { result.value = null; previewPath.value = ''; error.value = ''; libraryNotice.value = false; });
watch(loading, (value) => emit('busy-change', value), { flush: 'sync' });
watch(() => props.libraryVersion, () => {
    result.value = null;
    previewPath.value = '';
    error.value = '';
    libraryNotice.value = !!directory.value;
});
const visibleGroups = computed(() => (result.value?.groups ?? []).filter(
    (group) => !hideSingletons.value || group.images.length > 1
));
const visibleImages = computed(() => visibleGroups.value.reduce((sum, group) => sum + group.images.length, 0));
const thresholdChanged = computed(() => result.value !== null && Math.abs(threshold.value - result.value.threshold) > 0.00001);
const phaseLabel = computed(() => ({
    scanning: "Đang tìm ảnh trong thư mục", loading_cache: "Đang kiểm tra dữ liệu đã lưu",
    loading_model: "Đang khởi động bộ phân tích", inference: "Đang phân tích ảnh",
    clustering: "Đang nhóm các ảnh tương đồng", completed: "Hoàn tất", failed: "Không thể hoàn tất",
}[progress.value.phase] || "Đang xử lý"));
const progressPercent = computed(() => progress.value.total ? Math.round(progress.value.processed / progress.value.total * 100) : 0);
const presets = [{ value: 0.6, label: "Rộng" }, { value: 0.8, label: "Cân bằng" }, { value: 0.95, label: "Rất giống" }];

async function selectFolder() {
    if (loading.value) return;
    try {
        const selected = await open({ directory: true, multiple: false, recursive: true });
        if (typeof selected === "string" && selected !== directory.value) {
            directory.value = selected;
            result.value = null;
            error.value = "";
        }
    } catch (e) { error.value = String(e); }
}

async function startScan() {
    if (!directory.value || loading.value) return;
    operation.value = "scan";
    loading.value = true;
    result.value = null;
    libraryNotice.value = false;
    error.value = "";
    progress.value = { phase: "scanning", processed: 0, total: 0, failed: 0 };
    try {
        const onProgress = new Channel<ScanProgress>();
        onProgress.onmessage = (message) => { progress.value = message; };
        result.value = await invoke<ScanResult>("scan_images", {
            directory: directory.value, threshold: threshold.value, onProgress,
        });
        resultOperation.value = "scan";
        progress.value.phase = "completed";
    } catch (e) { error.value = String(e); progress.value.phase = "failed"; }
    finally { loading.value = false; emit('collection-changed'); }
}

async function reclusterImages() {
    if (!result.value || loading.value || !thresholdChanged.value) return;
    operation.value = "recluster";
    loading.value = true;
    error.value = "";
    progress.value.phase = "clustering";
    try {
        result.value = await invoke<ScanResult>("recluster_images", { threshold: threshold.value });
        resultOperation.value = "recluster";
        progress.value.phase = "completed";
    } catch (e) { error.value = String(e); progress.value.phase = "failed"; }
    finally { loading.value = false; }
}

function fileName(path: string) { return path.split(/[\\/]/).filter(Boolean).pop() || path; }
function formatScore(score: number | null) { return score === null ? '—' : score.toFixed(4); }
function scoreColor(score: number) { return score >= 0.95 ? 'var(--accent)' : score >= 0.8 ? 'var(--blue)' : 'var(--amber)'; }
</script>

<template>
    <section class="page scan-page" aria-labelledby="scan-heading">
        <div class="page-heading">
            <div><h1 id="scan-heading">Quét và nhóm ảnh</h1>
                <p>Chọn thư mục và ngưỡng tương đồng để phân nhóm ảnh.</p></div>
            <span class="page-number">01 / THƯ VIỆN</span>
        </div>
        <div class="scan-layout">
            <aside class="scan-controls" aria-label="Thiết lập quét">
                <section class="panel setup-panel">
                    <div class="section-heading"><span class="step-number">01</span><h2>Nguồn ảnh</h2></div>
                    <button class="folder-picker" :class="{ selected: directory }" :disabled="loading" @click="selectFolder">
                        <span class="folder-icon"><AppIcon name="folder" :size="28" /></span>
                        <strong>{{ directory ? fileName(directory) : 'Chọn thư mục ảnh' }}</strong>
                        <span>{{ directory ? 'Nhấn để đổi thư mục' : 'Bao gồm cả các thư mục con' }}</span>
                    </button>
                    <p v-if="directory" class="selected-path" :title="directory">{{ directory }}</p>
                    <p class="field-note">JPG, PNG, WebP, BMP, TIFF · Tối đa 500 ảnh</p>
                    <div class="control-divider"></div>
                    <div class="section-heading"><span class="step-number">02</span><h2>Mức tương đồng</h2></div>
                    <div class="threshold-value"><label for="similarity-threshold">Ngưỡng nhóm ảnh</label><output for="similarity-threshold">{{ threshold.toFixed(2) }}</output></div>
                    <input id="similarity-threshold" v-model.number="threshold" type="range" min="0.30" max="1" step="0.01" :disabled="loading" aria-describedby="similarity-threshold-note" />
                    <div class="range-labels"><span>0.30 · Rộng hơn</span><span>1.00 · Chặt hơn</span></div>
                    <div class="preset-row"><button v-for="preset in presets" :key="preset.value"
                        :class="{ selected: threshold === preset.value }" :aria-pressed="threshold === preset.value"
                        :disabled="loading" @click="threshold = preset.value">{{ preset.label }}</button></div>
                    <p id="similarity-threshold-note" class="field-note"><strong>Phân nhóm nghiêm ngặt:</strong>
                        mọi cặp ảnh trong cùng nhóm đều phải có điểm tương đồng lớn hơn hoặc bằng ngưỡng đã đặt.
                        Ngưỡng càng cao, điều kiện vào nhóm càng chặt.</p>
                    <button class="button primary full-width" :disabled="!directory || loading" @click="startScan">
                        <span v-if="loading && operation === 'scan'" class="spinner"></span><AppIcon v-else name="grid" :size="18" />
                        {{ loading && operation === 'scan' ? 'Đang quét…' : result ? 'Quét lại thư mục' : 'Bắt đầu quét' }}
                        <AppIcon v-if="!loading" name="arrow" :size="18" />
                    </button>
                    <template v-if="result">
                        <button class="button secondary full-width" :disabled="loading || !thresholdChanged" @click="reclusterImages">
                            <span v-if="loading && operation === 'recluster'" class="spinner"></span><AppIcon v-else name="refresh" :size="16" />
                            {{ loading && operation === 'recluster' ? 'Đang nhóm lại…' : 'Nhóm lại ảnh' }}
                        </button>
                        <p :class="['field-note', { 'pending-note': thresholdChanged }]">
                            {{ thresholdChanged ? `Chưa áp dụng. Kết quả hiện tại dùng ngưỡng ${result.threshold.toFixed(2)}. ` : '' }}
                            Nhóm lại theo ngưỡng mới bằng dữ liệu có sẵn, không chạy lại AI.
                        </p>
                    </template>
                </section>
                <div class="cache-note"><AppIcon name="shield" :size="18" /><div><strong>Dữ liệu đã lưu</strong>
                    <p>Đặc trưng ảnh được lưu trên máy và dùng lại khi ảnh không đổi. Kết quả nhóm chỉ giữ trong phiên hiện tại.</p></div></div>
            </aside>

            <div class="scan-workspace" :aria-busy="loading">
                <p v-if="libraryNotice" class="notice-banner" role="status">Sau thao tác dọn bản trùng, hãy quét lại để cập nhật nhóm ảnh. Dữ liệu cache vẫn được giữ.</p>
                <div class="workspace-heading"><div><h2>Kết quả quét</h2><p>{{ result ? `${result.processed} ảnh đã xử lý trong thư mục` : 'Các nhóm ảnh sẽ xuất hiện tại đây' }}</p></div>
                    <span v-if="result && !loading" class="badge success"><AppIcon name="check" :size="14" /> Hoàn tất</span>
                    <span v-else class="badge">{{ loading ? 'Đang xử lý' : 'Chưa quét' }}</span>
                </div>
                <p v-if="error" class="error-banner" role="alert">{{ error }}</p>
                <section v-if="loading" class="panel progress-panel" role="status" aria-live="polite">
                    <div class="card-heading"><strong><span class="spinner"></span> {{ phaseLabel }}</strong>
                        <span v-if="progress.phase === 'inference'" class="mono">{{ progressPercent }}%</span></div>
                    <progress v-if="progress.phase === 'inference'" :value="progress.processed" :max="progress.total || 1" aria-label="Tiến độ phân tích" />
                    <progress v-else aria-label="Đang xử lý" />
                    <p>{{ operation === 'recluster' ? 'Sử dụng lại đặc trưng ảnh của lần quét hiện tại.' : `${progress.processed} / ${progress.total} ảnh · ${progress.failed} ảnh lỗi` }}</p>
                </section>
                <section v-if="!result && !loading" class="panel empty-workspace">
                    <div class="empty-art" aria-hidden="true"><div class="art-card back"><AppIcon name="image" :size="34" /></div>
                        <div class="art-card front"><AppIcon name="image" :size="44" /><span></span></div><span class="art-spark"><AppIcon name="spark" :size="18" /></span></div>
                    <h2>Chưa có kết quả quét</h2>
                    <p>Chọn thư mục, đặt ngưỡng rồi nhấn Bắt đầu quét.</p>
                    <button class="button secondary" :disabled="loading" @click="directory ? startScan() : selectFolder()">
                        <AppIcon :name="directory ? 'grid' : 'folder'" :size="18" />{{ directory ? 'Quét thư mục đã chọn' : 'Chọn thư mục' }}</button>
                    <div class="empty-steps"><span><b>01</b> Chọn thư mục</span><span><b>02</b> Đặt ngưỡng</span><span><b>03</b> Xem nhóm ảnh</span></div>
                </section>
                <template v-if="result">
                    <div class="stats-grid">
                        <article class="stat-card"><span>Ảnh đã xử lý</span><strong>{{ result.processed }}<small> / {{ result.total }}</small></strong></article>
                        <article class="stat-card"><span>Nhóm hiển thị</span><strong class="accent">{{ visibleGroups.length }}<small> / {{ result.groups.length }}</small></strong></article>
                        <article class="stat-card"><span>Dùng lại cache</span><strong>{{ result.cache_hits }}<small> ảnh</small></strong></article>
                        <article class="stat-card"><span>{{ resultOperation === 'recluster' ? 'Thời gian nhóm lại' : 'Thời gian quét' }}</span><strong>{{ (result.elapsed_ms / 1000).toFixed(2) }}<small> s</small></strong></article>
                    </div>
                    <div class="scan-summary"><span>Phân tích mới: <b>{{ result.inferred }}</b> ảnh · Lỗi: <b>{{ result.failed }}</b> ảnh <span class="muted">(lần quét gần nhất)</span></span></div>
                    <div class="results-toolbar"><label class="filter-toggle"><input v-model="hideSingletons" type="checkbox" /> Chỉ nhóm từ 2 ảnh</label>
                        <span>{{ visibleImages }} ảnh hiển thị <span class="toolbar-dot">·</span> Ngưỡng {{ result.threshold.toFixed(2) }}</span></div>
                    <div v-if="thresholdChanged" class="pending-banner"><span>Ngưỡng mới {{ threshold.toFixed(2) }} chưa được áp dụng.</span>
                        <button class="text-button" :disabled="loading" @click="reclusterImages">Nhóm lại ảnh <AppIcon name="arrow" :size="14" /></button></div>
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
