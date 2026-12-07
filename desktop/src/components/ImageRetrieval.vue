<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import { Channel, convertFileSrc, invoke } from '@tauri-apps/api/core';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { open } from '@tauri-apps/plugin-dialog';
import AppIcon from './AppIcon.vue';
import ImagePreview from './ImagePreview.vue';
import MultiScaleViews from './MultiScaleViews.vue';
import { defaultMultiScale, viewNames, type ImageView, type ScoreBreakdown, type MultiScaleMetadata, type PreparationResponse } from '../multiscale';
import { defaultFusionWeights, type FusionMode, type MultiReferenceMetadata, type FusionBreakdown } from '../multireference';

interface CollectionInfo {
    directory: string; indexed_images: number; total_images: number;
    failed: number; cache_hits: number; inferred: number; warnings: string[];
}
interface Hit { rank: number; image_path: string; file_name: string; similarity: number; is_exact_duplicate: boolean; multiscale?: ScoreBreakdown }
interface SearchOptions { threshold: number | null; limit: number | null; exclude_query: boolean; exclude_exact_duplicates: boolean }
interface SearchResult {
    query_image: string; query_width: number; query_height: number; directory: string;
    total_indexed: number; total_candidates: number; total_matches: number; returned_results: number;
    threshold: number | null; limit: number | null; query_cache_hit: boolean;
    elapsed_ms: number; results: Hit[]; warnings: string[];
    multiscale?: MultiScaleMetadata;
    multi_reference?: MultiReferenceMetadata;
    fusion_details?: Record<string, FusionBreakdown>;
}
interface Progress { phase: string; processed: number; total: number; failed: number }
const props = defineProps<{ collectionVersion: number; libraryVersion: number }>();
const emit = defineEmits<{ 'busy-change': [busy: boolean]; indexed: [] }>();
const collection = ref<CollectionInfo | null>(null);
const query = ref('');
const queries = ref<string[]>([]);
const selectionBusy = ref(false);
const selectionNotice = ref('');
const fusionMode = ref<FusionMode>('hybrid');
const fusionWeights = ref(defaultFusionWeights());
const weightFields = [{ key: 'max_weight', label: 'Max Similarity' }, { key: 'average_weight', label: 'Average Similarity' }, { key: 'centroid_weight', label: 'Centroid Similarity' }] as const;
const weightSum = computed(() => Object.values(fusionWeights.value).reduce((a,b) => a+b,0));
const validFusionWeights = computed(() => Object.values(fusionWeights.value).every(w => Number.isFinite(w) && w >= 0) && Number.isFinite(weightSum.value) && weightSum.value > 0);
const normalizedFusion = computed(() => validFusionWeights.value ? Object.values(fusionWeights.value).map(w => `${(100*w/weightSum.value).toFixed(1)}%`).join(' / ') : 'Không hợp lệ');
const requestId = ref('');
const cancelling = ref(false);
const cancelled = ref(false);
const retrievalRoot = ref<HTMLElement | null>(null);
const dragOver = ref(false);
let unlistenDrop: (() => void) | undefined;
let disposed = false;
const resolution = ref('');
const previewPath = ref('');
const previewFailed = ref(false);
const mode = ref<'combined' | 'threshold' | 'topk'>('combined');
const retrievalMode = ref<'standard' | 'multi_scale'>('standard');
const multiscale = ref(defaultMultiScale());
const preparation = ref<PreparationResponse | null>(null);
const preparing = ref(false);
const showQueryViews = ref(false);
const expandedHit = ref('');
const selectedViews = computed<ImageView[]>(() => ['global', ...(['full_image', 'upper_region', 'lower_region'] as const).filter(v => multiscale.value[v])] as ImageView[]);
const configuration = computed(() => ({ options: options.value, multiscale: retrievalMode.value === 'multi_scale' ? multiscale.value : null,
    queries: queries.value, fusion: { mode: fusionMode.value, weights: queries.value.length === 1 ? defaultFusionWeights() : fusionWeights.value } }));
const validWeights = computed(() => multiscale.value.weights.every(w => Number.isFinite(w) && w >= 0) &&
    (multiscale.value.strategy !== 'weighted_average' || multiscale.value.weights.reduce((sum, w, i) => sum + (selectedViews.value.includes((['global','full_image','upper_region','lower_region'] as ImageView[])[i]!) ? w : 0), 0) > 0));
const threshold = ref(0.70);
const limitChoice = ref('100');
const customLimit = ref(100);
const excludeQuery = ref(true);
const excludeExact = ref(false);
const busy = ref(false);
const indexing = ref(false);
const error = ref('');
const result = ref<SearchResult | null>(null);
const appliedOptions = ref('');
const progress = ref<Progress>({ phase: '', processed: 0, total: 0, failed: 0 });
const options = computed<SearchOptions>(() => ({
    threshold: mode.value === 'topk' ? null : threshold.value,
    limit: mode.value === 'threshold' ? null : limitChoice.value === 'custom' ? customLimit.value : Number(limitChoice.value),
    exclude_query: excludeQuery.value,
    exclude_exact_duplicates: excludeExact.value,
}));
const validOptions = computed(() => {
    const { threshold: t, limit: k } = options.value;
    return (queries.value.length === 1 || validFusionWeights.value) && (retrievalMode.value === 'standard' || validWeights.value) && (t === null || (Number.isFinite(t) && t >= -1 && t <= 1)) &&
        (k === null || (Number.isInteger(k) && k >= 1 && k <= 500));
});
const pending = computed(() => result.value !== null && JSON.stringify(configuration.value) !== appliedOptions.value);
const progressLabel = computed(() => ({ references: 'Xử lý ảnh mẫu', complete: 'Hoàn tất', loading_cache: 'Đọc cache', loading_model: 'Nạp model', inference: 'Tính Global', generating_views: 'Tính các view còn thiếu', similarity: 'Tính điểm tương đồng', sorting: 'Sắp xếp kết quả' }[progress.value.phase] || 'Đang xử lý'));
const cacheStatus = computed(() => !result.value ? 'Chưa kiểm tra' : result.value.query_cache_hit ? 'Đã dùng dữ liệu lưu' : 'Đã tính mới và lưu');
watch(busy, value => emit('busy-change', value), { flush: 'sync' });
let refreshId = 0;
async function refreshCollection() {
    const id = ++refreshId;
    result.value = null; previewPath.value = '';
    preparation.value = null; expandedHit.value = '';
    try {
        const info = await invoke<CollectionInfo | null>('indexed_collection');
        if (id === refreshId) collection.value = info;
    } catch (e) { if (id === refreshId) { collection.value = null; error.value = String(e); } }
}
onMounted(async () => {
    void refreshCollection();
    try {
        const stop = await getCurrentWebview().onDragDropEvent(event => {
            if (!retrievalRoot.value?.offsetParent || busy.value || selectionBusy.value) { dragOver.value = false; return; }
            dragOver.value = event.payload.type === 'over' || event.payload.type === 'enter';
            if (event.payload.type === 'drop') { dragOver.value = false; void addQueries(event.payload.paths); }
        });
        if (disposed) stop(); else unlistenDrop = stop;
    } catch { /* Native file dropping is unavailable in a plain browser preview. */ }
});
onUnmounted(() => { disposed = true; unlistenDrop?.(); });
watch(() => props.collectionVersion, refreshCollection);
watch(() => props.libraryVersion, () => { queries.value = []; query.value = ''; resolution.value = ''; error.value = ''; selectionNotice.value = ''; void refreshCollection(); });
function fileName(path: string) { return path.split(/[\\/]/).filter(Boolean).pop() || path; }
function label(score: number) {
    return score >= 0.95 ? 'Rất cao' : score >= 0.80 ? 'Cao' : score >= 0.65 ? 'Vừa' : score >= 0.50 ? 'Thấp' : 'Yếu';
}
function useQuery(path: string) {
    if (busy.value || selectionBusy.value) return;
    void addQueries([path], true);
}
function resetQueryResults() {
    result.value = null; resolution.value = ''; cancelled.value = false;
    expandedHit.value = ''; showQueryViews.value = false;
    previewPath.value = ''; previewFailed.value = false; error.value = '';
}
async function addQueries(paths: string[], replace = false) {
    if (busy.value || selectionBusy.value) return;
    selectionNotice.value = '';
    if (paths.length > 20) { selectionNotice.value = 'Chỉ có thể chọn tối đa 20 ảnh mẫu.'; return; }
    selectionBusy.value = true;
    try {
        const selected = await invoke<{ paths: string[]; warnings: string[] }>('authorize_reference_images', { imagePaths: paths });
        const next = replace ? [] : [...queries.value];
        const notices = [...selected.warnings];
        for (const path of selected.paths) {
            if (next.includes(path)) { notices.push(`Đã có ảnh mẫu: ${fileName(path)}`); continue; }
            if (next.length === 20) { notices.push('Đã đạt giới hạn 20 ảnh mẫu.'); break; }
            next.push(path);
        }
        if (next.length && (replace || next.length !== queries.value.length)) {
            queries.value = next;
            if (!next.includes(query.value)) query.value = next[0]!;
            resetQueryResults();
        }
        selectionNotice.value = notices.join('\n');
    } catch (e) { error.value = String(e); }
    finally { selectionBusy.value = false; }
}
function removeQuery(path?: string) {
    if (busy.value || selectionBusy.value) return;
    queries.value = path ? queries.value.filter(p => p !== path) : [];
    if (!queries.value.includes(query.value)) query.value = queries.value[0] || '';
    selectionNotice.value = ''; resetQueryResults();
}
function bestReference(hit: Hit) {
    const detail = result.value?.fusion_details?.[hit.image_path];
    return result.value?.multi_reference?.references.find(r => r.id === detail?.best_reference_id)?.image_path || result.value?.query_image || '';
}
function queryLoaded(event: Event) {
    const image = event.target as HTMLImageElement;
    resolution.value = `${image.naturalWidth} × ${image.naturalHeight}`;
}
async function selectQuery() {
    if (busy.value || selectionBusy.value) return;
    try {
        const selected = await open({ multiple: true, directory: false,
            filters: [{ name: 'Ảnh', extensions: ['jpg', 'jpeg', 'png', 'webp', 'bmp', 'tif', 'tiff'] }] });
        if (selected) await addQueries(typeof selected === 'string' ? [selected] : selected);
    } catch (e) { error.value = String(e); }
}
async function indexDirectory(reuse = false) {
    if (busy.value) return;
    let path: string | null = reuse ? collection.value?.directory ?? null : null;
    try {
        if (!reuse) {
            const selected = await open({ directory: true, multiple: false, recursive: true });
            path = typeof selected === 'string' ? selected : null;
        }
        if (!path) return;
        busy.value = true; indexing.value = true; error.value = '';
        ++refreshId; collection.value = null; result.value = null; previewPath.value = '';
        progress.value = { phase: '', processed: 0, total: 0, failed: 0 };
        const onProgress = new Channel<Progress>();
        onProgress.onmessage = value => { progress.value = value; };
        collection.value = await invoke<CollectionInfo>('index_image_collection', { directory: path, onProgress });
    } catch (e) { error.value = String(e); }
    finally {
        if (indexing.value) emit('indexed');
        indexing.value = false; busy.value = false;
    }
}
async function search() {
    if (!queries.value.length || !collection.value || busy.value || selectionBusy.value || !validOptions.value) return;
    busy.value = true; error.value = ''; result.value = null;
    cancelled.value = false; cancelling.value = false;
    requestId.value = crypto.randomUUID();
    const submittedId = requestId.value;
    expandedHit.value = ''; progress.value = { phase: 'loading_cache', processed: 0, total: 0, failed: 0 };
    const submitted = JSON.parse(JSON.stringify(configuration.value));
    const onProgress = new Channel<Progress>();
    onProgress.onmessage = value => { if (requestId.value === submittedId) progress.value = value; };
    try {
        result.value = await invoke<SearchResult>('retrieve_reference_images', { request: {
            request_id: submittedId, query_images: submitted.queries, options: submitted.options,
            fusion: { ...submitted.fusion, multiscale: submitted.multiscale },
        }, onProgress });
        appliedOptions.value = JSON.stringify(submitted);
        resolution.value = `${result.value.query_width} × ${result.value.query_height}`;
    } catch (e) {
        const failure = e as { code?: string; message?: string };
        if (failure?.code === 'cancelled') cancelled.value = true;
        else error.value = failure?.message || String(e);
    }
    finally { busy.value = false; requestId.value = ''; cancelling.value = false; }
}
async function cancelSearch() {
    if (!requestId.value || cancelling.value) return;
    const id = requestId.value;
    cancelling.value = true;
    try {
        const accepted = await invoke<boolean>('cancel_image_search', { requestId: id });
        if (!accepted && requestId.value === id) cancelling.value = false;
    }
    catch (e) { error.value = String(e); cancelling.value = false; }
}
async function prepareViews() {
    if (busy.value || !collection.value || !validWeights.value) return;
    busy.value = true; preparing.value = true; error.value = ''; preparation.value = null;
    progress.value = { phase: 'loading_cache', processed: 0, total: collection.value.indexed_images, failed: 0 };
    const onProgress = new Channel<Progress>();
    onProgress.onmessage = value => { progress.value = value; };
    try { preparation.value = await invoke<PreparationResponse>('prepare_multiscale_collection', { config: multiscale.value, onProgress }); }
    catch (e) { error.value = String(e); }
    finally { preparing.value = false; busy.value = false; }
}
</script>

<template>
    <section ref="retrievalRoot" class="page retrieval-page" aria-labelledby="retrieval-heading">
        <div class="page-heading"><div><h1 id="retrieval-heading">Tìm ảnh tương đồng</h1>
            <p>Tìm ảnh bằng 1–20 ảnh mẫu. Kết hợp nhiều góc nhìn bằng MAX, AVERAGE, CENTROID hoặc HYBRID.</p></div></div>
        <div class="panel retrieval-collection">
            <div><h2>Bộ ảnh đã lập chỉ mục</h2>
                <p class="selected-path">{{ collection?.directory || 'Chưa có bộ ảnh. Chọn thư mục hoặc dùng kết quả từ tab Quét thư mục.' }}</p>
                <p v-if="collection" class="field-note">{{ collection.indexed_images }} / {{ collection.total_images }} ảnh · Dùng dữ liệu lưu: {{ collection.cache_hits }} · Tính mới: {{ collection.inferred }} · Lỗi: {{ collection.failed }}</p>
                <p class="field-note">Bao gồm thư mục con · Tối đa 500 ảnh · Lập chỉ mục lại khi thêm, đổi tên hoặc sửa ảnh.</p>
            </div>
            <div class="retrieval-actions">
                <button class="button secondary" :disabled="busy" @click="indexDirectory()"><AppIcon name="folder" />Chọn thư mục và lập chỉ mục</button>
                <button v-if="collection" class="button secondary" :disabled="busy" @click="indexDirectory(true)">Lập chỉ mục lại</button>
            </div>
        </div>
        <p v-if="error" class="error-banner" role="alert">{{ error }}</p>
        <div v-if="indexing" class="panel progress-panel" role="status">
            <strong>Đang lập chỉ mục · {{ progress.processed }} / {{ progress.total }} ảnh · {{ progress.failed }} lỗi</strong>
            <progress :value="progress.processed" :max="progress.total || 1" aria-label="Tiến độ lập chỉ mục" />
        </div>
        <details v-if="collection?.warnings.length" class="panel warnings"><summary>{{ collection.warnings.length }} cảnh báo khi lập chỉ mục</summary>
            <p v-for="(warning, i) in collection.warnings" :key="i">{{ warning }}</p></details>
        <div class="retrieval-layout">
            <section :class="['panel retrieval-query', { 'reference-drop-active': dragOver }]" aria-labelledby="query-heading">
                <h2 id="query-heading">Ảnh mẫu · {{ queries.length }}/20</h2>
                <p class="field-note">Kéo thả nhiều ảnh vào trang này hoặc chọn từ máy. Tệp trùng SHA-256 chỉ đóng góp một lần khi tìm.</p>
                <button class="image-picker" :disabled="busy || selectionBusy" aria-label="Chọn ảnh mẫu" @click="selectQuery">
                    <img v-if="query && !previewFailed" :key="query" :src="convertFileSrc(query)" :alt="fileName(query)" @load="queryLoaded" @error="previewFailed = true" />
                    <span v-else>{{ previewFailed ? 'Không đọc được ảnh xem trước. Chọn lại ảnh.' : 'Chọn ảnh mẫu' }}</span>
                </button>
                <strong v-if="query" class="retrieval-file-name">{{ fileName(query) }}</strong>
                <p v-if="query" class="selected-path">{{ query }}</p>
                <p class="field-note">{{ resolution || 'Chưa có kích thước ảnh' }} · {{ cacheStatus }}</p>
                <div class="reference-actions">
                    <button class="button secondary" :disabled="busy || selectionBusy || queries.length === 20" @click="selectQuery">{{ selectionBusy ? 'Đang kiểm tra…' : queries.length ? 'Thêm ảnh mẫu' : 'Chọn ảnh mẫu' }}</button>
                    <button v-if="queries.length" class="button secondary" :disabled="busy || selectionBusy" @click="removeQuery()">Xóa tất cả ảnh mẫu</button>
                </div>
                <p v-if="selectionNotice" class="pending-banner reference-notice" role="status">{{ selectionNotice }}</p>
                <div class="reference-grid">
                    <article v-for="(path, index) in queries" :key="path" class="reference-card">
                        <button class="reference-thumb" :aria-label="`Xem ảnh mẫu ${index + 1}: ${fileName(path)}`" @click="previewPath = path"><img :src="convertFileSrc(path)" :alt="fileName(path)" loading="lazy" /></button>
                        <span :title="path">{{ index + 1 }}. {{ fileName(path) }}</span>
                        <button class="button secondary" :disabled="busy || selectionBusy" :aria-label="`Xóa ảnh mẫu ${index + 1}`" @click="removeQuery(path)">Xóa</button>
                    </article>
                </div>
                <p class="field-note">Có thể chọn ảnh nằm ngoài bộ ảnh đã lập chỉ mục.</p>
                <template v-if="query && retrievalMode === 'multi_scale'">
                    <button class="button secondary full-width" :disabled="busy" @click="showQueryViews = !showQueryViews">{{ showQueryViews ? 'Ẩn vùng ảnh mẫu' : 'Xem các vùng ảnh mẫu' }}</button>
                    <MultiScaleViews v-if="showQueryViews" :path="query" :views="selectedViews" title="Các view thực tế đưa vào model" />
                </template>
            </section>
            <section class="panel retrieval-options" aria-labelledby="search-options-heading">
                <h2 id="search-options-heading">Thiết lập tìm kiếm</h2>
                <fieldset :disabled="busy">
                    <template v-if="queries.length > 1">
                        <label>Fusion giữa các ảnh mẫu<select v-model="fusionMode"><option value="hybrid">HYBRID — kết hợp ba thành phần</option><option value="max">MAX — giống nhất một mẫu</option><option value="average">AVERAGE — trung bình các mẫu</option><option value="centroid">CENTROID — hướng Global chung</option></select></label>
                        <details class="fusion-controls" :open="!validFusionWeights">
                            <summary>Trọng số Hybrid nâng cao</summary>
                            <label v-for="field in weightFields" :key="field.key">{{ field.label }}<input v-model.number="fusionWeights[field.key]" type="number" min="0" step="0.05" /></label>
                            <p class="field-note">Sau chuẩn hóa (Max / Average / Centroid): {{ normalizedFusion }}. {{ validFusionWeights ? 'Tổng: 100%.' : 'Cần trọng số hữu hạn, không âm và tổng lớn hơn 0.' }}</p>
                            <p class="field-note">Trọng số chỉ tham gia tính điểm trong chế độ HYBRID.</p>
                            <button class="button secondary" @click="fusionWeights = defaultFusionWeights()">Đặt lại trọng số Hybrid</button>
                        </details>
                    </template>
                    <p v-else class="field-note">Một ảnh mẫu giữ nguyên cách tính Standard hoặc Multi-scale hiện tại. Fusion có hiệu lực từ hai ảnh mẫu hợp lệ.</p>
                    <label>Phương pháp tìm kiếm<select v-model="retrievalMode"><option value="standard">Standard (Global)</option><option value="multi_scale">Multi-scale</option></select></label>
                    <template v-if="retrievalMode === 'multi_scale'">
                        <p class="field-note">Global luôn được giữ làm mốc so sánh. Các view thiếu sẽ được tính khi nhấn Tìm ảnh, hoặc chuẩn bị trước bằng nút bên dưới.</p>
                        <label v-for="view in (['full_image', 'upper_region', 'lower_region'] as const)" :key="view" class="filter-toggle"><input v-model="multiscale[view]" type="checkbox" />{{ viewNames[view] }}</label>
                        <label class="filter-toggle"><input v-model="multiscale.cross_view" type="checkbox" />Cross-view (Toàn ảnh ↔ Trên/Dưới)</label>
                        <label>Cách tính điểm<select v-model="multiscale.strategy">
                            <option value="global_only">Global Only</option><option value="weighted_average">Weighted Average</option>
                            <option value="maximum_similarity">Maximum Similarity (thử nghiệm)</option><option value="balanced">Balanced Multi-scale</option>
                        </select></label>
                        <p v-if="multiscale.strategy === 'weighted_average'" class="field-note">Trung bình các điểm cùng view theo trọng số. Cross-view chỉ hiển thị để đối chiếu; chọn Balanced hoặc Maximum để dùng điểm cross-view khi xếp hạng.</p>
                        <p v-if="multiscale.strategy === 'balanced'" class="field-note">50% Global + 30% trung bình các view cùng vùng + 20% cặp vùng tốt nhất. Các trọng số tùy chỉnh bên dưới chỉ áp dụng cho Weighted Average.</p>
                        <p v-if="multiscale.strategy === 'maximum_similarity'" class="field-note">Lấy điểm cặp view cao nhất; dễ trả về ảnh chỉ giống nền hoặc một vùng nhỏ.</p>
                        <details class="weight-controls"><summary>Trọng số nâng cao (Weighted Average)</summary>
                            <label v-for="(view, index) in (['global','full_image','upper_region','lower_region'] as const)" :key="view">{{ viewNames[view] }}
                                <input v-model.number="multiscale.weights[index]" type="number" min="0" step="0.05" :disabled="!selectedViews.includes(view)" /></label>
                            <p class="field-note">Tự chuẩn hóa tổng thành 1 trên các view có dữ liệu. 0,30 / 0,30 / 0,25 / 0,15 là cấu hình thử nghiệm.</p>
                        </details>
                        <button class="button secondary" @click="multiscale = defaultMultiScale()">Đặt lại mặc định multi-scale</button>
                        <button class="button secondary" :disabled="!collection || !validWeights" @click="prepareViews">Chuẩn bị multi-scale cho bộ ảnh</button>
                        <p class="field-note">Lần đầu có thể cần thêm 3 lượt inference/ảnh. Thay trọng số, ngưỡng hoặc Top-K không tính lại các view đã lưu.</p>
                    </template>
                    <label>Chế độ tìm kiếm<select v-model="mode">
                        <option value="combined">Ngưỡng và số kết quả</option><option value="threshold">Chỉ theo ngưỡng</option><option value="topk">Chỉ theo số kết quả (Top-K)</option>
                    </select></label>
                    <template v-if="mode !== 'topk'">
                        <label for="retrieval-threshold">Ngưỡng tối thiểu</label>
                        <div class="retrieval-threshold"><input id="retrieval-threshold" v-model.number="threshold" type="range" min="-1" max="1" step="0.01" />
                            <input v-model.number="threshold" aria-label="Giá trị ngưỡng tối thiểu" type="number" min="-1" max="1" step="0.01" /></div>
                    </template>
                    <template v-if="mode !== 'threshold'">
                        <label>Số kết quả tối đa<select v-model="limitChoice">
                            <option v-for="n in [10, 20, 50, 100, 500]" :key="n" :value="String(n)">Top {{ n }}</option><option value="custom">Tùy chọn</option>
                        </select></label>
                        <label v-if="limitChoice === 'custom'">Giới hạn tùy chọn<input v-model.number="customLimit" type="number" min="1" max="500" step="1" /></label>
                    </template>
                    <label class="filter-toggle"><input v-model="excludeQuery" type="checkbox" />Bỏ chính ảnh mẫu</label>
                    <label class="filter-toggle"><input v-model="excludeExact" type="checkbox" />Bỏ các tệp trùng SHA-256 với ảnh mẫu</label>
                </fieldset>
                <p v-if="!validOptions" class="error-banner">Ngưỡng phải từ −1 đến 1; số kết quả là số nguyên 1–500. Trọng số phải không âm và tổng trọng số đang dùng phải lớn hơn 0.</p>
                <p class="field-note">Mặc định 0,70 và 100 kết quả là điểm bắt đầu, chưa được hiệu chỉnh trên bộ ảnh của bạn.</p>
                <button class="button primary full-width" :disabled="busy || selectionBusy || !collection?.indexed_images || !query || !validOptions" @click="search">
                    <span v-if="busy && !indexing" class="spinner"></span><AppIcon v-else name="search" />{{ busy && !indexing ? 'Đang tìm…' : 'Tìm ảnh' }}</button>
            </section>
        </div>
        <div v-if="busy && !indexing" class="notice-banner" role="status">{{ preparing ? 'Chuẩn bị multi-scale' : 'Tìm ảnh' }} · {{ progressLabel }} · {{ progress.processed }} / {{ progress.total }}
            <progress :value="progress.processed" :max="progress.total || 1" aria-label="Tiến độ multi-scale" />
            <button v-if="requestId" class="button secondary" :disabled="cancelling" @click="cancelSearch">{{ cancelling ? 'Đang hủy…' : 'Hủy tìm kiếm' }}</button>
            <p v-if="cancelling" class="field-note">Đang chờ bước đọc tệp hoặc suy luận hiện tại kết thúc. Embedding đã lưu vẫn được giữ lại.</p>
        </div>
        <p v-if="cancelled" class="notice-banner" role="status">Đã hủy tìm kiếm. Bạn có thể đổi ảnh mẫu hoặc tìm lại.</p>
        <div v-if="preparation" class="notice-banner" role="status">Đã chuẩn bị {{ preparation.processed }} ảnh · {{ preparation.failed }} lỗi · {{ preparation.elapsed_ms }} ms.
            Cache Global: {{ preparation.cache.global_cache_hits }} · Cache multi-scale: {{ preparation.cache.multiscale_cache_hits }} · Embedding mới: {{ preparation.cache.new_global_embeddings + preparation.cache.new_multiscale_embeddings }}
            <details v-if="preparation.warnings.length"><summary>Cảnh báo chuẩn bị</summary><p v-for="warning in preparation.warnings" :key="warning">{{ warning }}</p></details></div>
        <p v-if="pending" class="pending-banner" role="status">Thiết lập đã đổi. Nhấn Tìm ảnh để áp dụng; kết quả bên dưới vẫn dùng thiết lập trước.</p>
        <template v-if="result">
            <div v-if="result.multi_reference" class="notice-banner">
                <strong>{{ result.multi_reference.references.length }} ảnh mẫu hợp lệ · {{ result.multi_reference.single_reference_compatibility ? 'Giữ nguyên single-reference' : result.multi_reference.configuration.mode.toUpperCase() }}</strong>
                <p v-if="result.multi_reference.applied_weights">Trọng số áp dụng Max / Average / Centroid: {{ result.multi_reference.applied_weights.map(w => `${(w*100).toFixed(1)}%`).join(' / ') }}</p>
                <p>Cache Global: {{ result.multi_reference.cache.global_cache_hits }} · Cache vùng: {{ result.multi_reference.cache.multiscale_cache_hits }} · Hit RAM: {{ result.multi_reference.cache.memory_hits }} · Embedding mới: {{ result.multi_reference.cache.new_global_embeddings + result.multi_reference.cache.new_multiscale_embeddings }}</p>
                <p v-if="!result.multi_reference.single_reference_compatibility || result.multi_reference.configuration.multiscale">Xử lý đặc trưng: {{ result.multi_reference.feature_extraction_ms }} ms (suy luận và nạp model khi cần: {{ result.multi_reference.cache.inference_ms }} ms) · Tính điểm: {{ result.multi_reference.similarity_ms }} ms · Sắp xếp: {{ result.multi_reference.sort_ms }} ms · Tổng: {{ result.elapsed_ms }} ms</p>
                <p v-else>Tổng: {{ result.elapsed_ms }} ms · Suy luận và nạp model khi cần: {{ result.multi_reference.cache.inference_ms }} ms. Standard một mẫu chưa tách thời gian kiểm tra thư viện và tính điểm.</p>
                <p v-if="!result.multi_reference.centroid_available">Centroid không khả dụng; xem cảnh báo và trọng số thực dùng.</p>
            </div>
            <div v-if="result.multiscale && !result.multi_reference" class="notice-banner">
                Multi-scale · {{ result.multiscale.configuration.strategy }} · Cache Global: {{ result.multiscale.cache.global_cache_hits }} · Cache multi-scale: {{ result.multiscale.cache.multiscale_cache_hits }} (gồm {{ result.multiscale.cache.memory_hits }} hit RAM)
                · Embedding mới: {{ result.multiscale.cache.new_global_embeddings + result.multiscale.cache.new_multiscale_embeddings }} · View giống nhau dùng lại: {{ result.multiscale.cache.identical_views_reused }}
                · Xử lý đặc trưng: {{ result.multiscale.feature_extraction_ms }} ms · Tính điểm: {{ result.multiscale.similarity_ms }} ms · Sắp xếp: {{ result.multiscale.sort_ms }} ms
            </div>
            <div class="stats-grid retrieval-stats">
                <article class="stat-card"><span>Ảnh đã lập chỉ mục</span><strong>{{ result.total_indexed }}</strong></article>
                <article class="stat-card"><span>Ảnh đã so sánh</span><strong>{{ result.total_candidates }}</strong></article>
                <article class="stat-card"><span>Đạt điều kiện</span><strong>{{ result.total_matches }}</strong></article>
                <article class="stat-card"><span>Kết quả hiển thị</span><strong>{{ result.returned_results }}</strong></article>
            </div>
            <p class="field-note" role="status">Ngưỡng đã áp dụng: {{ result.threshold === null ? 'Không lọc' : result.threshold.toFixed(2) }} · Giới hạn: {{ result.limit ?? 'Tất cả kết quả đạt ngưỡng' }} · {{ result.elapsed_ms }} ms · Ảnh mẫu: {{ cacheStatus }}.</p>
            <p class="field-note">Số ảnh đã so sánh không gồm ảnh bị loại theo tùy chọn hoặc tệp bị mất/thay đổi.</p>
            <details v-if="result.warnings.length" class="panel warnings" open><summary>{{ result.warnings.length }} cảnh báo</summary>
                <p v-for="(warning, i) in result.warnings" :key="i">{{ warning }}</p></details>
            <section v-if="!result.results.length" class="panel empty-filter"><h2>Không có ảnh phù hợp</h2><p>Kiểm tra các tùy chọn loại trừ, giảm ngưỡng hoặc chọn ảnh mẫu khác.</p></section>
            <div v-else class="gallery retrieval-gallery">
                <article v-for="hit in result.results" :key="hit.image_path" class="thumbnail-card">
                    <button class="thumbnail-button" :aria-label="`Xem ảnh ${hit.file_name}`" @click="previewPath = hit.image_path">
                        <img :src="convertFileSrc(hit.image_path)" :alt="hit.file_name" loading="lazy" decoding="async" />
                        <span class="reference-badge">#{{ hit.rank }}</span>
                    </button>
                    <div class="image-details"><strong class="truncate" :title="hit.image_path">{{ hit.file_name }}</strong>
                        <p class="selected-path">{{ hit.image_path }}</p>
                        <div><span>{{ label(hit.similarity) }}</span><b class="mono">{{ hit.similarity.toFixed(4) }}</b></div>
                        <template v-if="result.fusion_details?.[hit.image_path]">
                            <p class="field-note">Max: {{ result.fusion_details[hit.image_path]!.max_similarity.toFixed(4) }} · Average: {{ result.fusion_details[hit.image_path]!.average_similarity.toFixed(4) }} · Centroid: {{ result.fusion_details[hit.image_path]!.centroid_similarity?.toFixed(4) ?? 'Không có' }}</p>
                            <p class="field-note">Mẫu khớp nhất: {{ fileName(bestReference(hit)) }}</p>
                            <p v-if="result.fusion_details[hit.image_path]!.degraded" class="pending-banner">Thiếu view ở ít nhất một phép so sánh; điểm được tính từ các view khả dụng.</p>
                            <details class="reference-score-detail"><summary>Điểm theo từng ảnh mẫu</summary>
                                <p v-for="(reference, index) in result.multi_reference?.references" :key="reference.id"><button class="reference-score-link" @click="previewPath = reference.image_path">{{ fileName(reference.image_path) }}</button>: {{ result.fusion_details[hit.image_path]!.reference_scores[index]?.toFixed(4) }}</p>
                            </details>
                        </template>
                        <span v-if="hit.is_exact_duplicate" class="badge success">Trùng SHA-256</span>
                        <template v-if="hit.multiscale">
                            <p class="field-note">Global: {{ hit.multiscale.global_similarity?.toFixed(4) ?? 'Không có' }}<br />Cặp tốt nhất: {{ viewNames[hit.multiscale.best_match.query_view] }} → {{ viewNames[hit.multiscale.best_match.candidate_view] }}</p>
                            <p v-if="hit.multiscale.degraded" class="pending-banner">Thiếu view — điểm tính từ dữ liệu chưa đầy đủ.</p>
                            <button class="button secondary full-width" :disabled="busy" @click="expandedHit = expandedHit === hit.image_path ? '' : hit.image_path">{{ expandedHit === hit.image_path ? 'Ẩn chi tiết điểm' : 'Xem chi tiết điểm và vùng' }}</button>
                        </template>
                        <button class="button secondary full-width" :disabled="busy" :aria-label="`Dùng ${hit.file_name} làm ảnh mẫu`" @click="useQuery(hit.image_path)">Dùng làm ảnh mẫu</button>
                        <button class="button secondary full-width" :disabled="busy || selectionBusy || queries.length === 20" :aria-label="`Thêm ${hit.file_name} vào ảnh mẫu`" @click="addQueries([hit.image_path])">Thêm vào ảnh mẫu</button>
                    </div>
                </article>
            </div>
            <template v-for="hit in result.results.filter(h => h.image_path === expandedHit)" :key="hit.image_path">
                <section v-if="hit.multiscale" class="panel score-detail">
                    <h2>{{ hit.file_name }} · Điểm cuối {{ hit.similarity.toFixed(4) }}</h2>
                    <p class="field-note">Các vùng có đặc trưng thị giác giống nhau có thể do nền, màu hoặc trang phục. Đây không phải xác nhận danh tính nhân vật.</p>
                    <p v-if="hit.multiscale.degraded" class="pending-banner">Thiếu ở ảnh mẫu: {{ hit.multiscale.missing_query_views.map(v => viewNames[v]).join(', ') || 'Không' }} · Thiếu ở kết quả: {{ hit.multiscale.missing_candidate_views.map(v => viewNames[v]).join(', ') || 'Không' }}</p>
                    <p class="field-note">Chi tiết multi-scale dưới đây thuộc mẫu khớp nhất: {{ fileName(bestReference(hit)) }}. Điểm cặp: {{ hit.multiscale.final_similarity.toFixed(4) }}.</p>
                    <p v-if="(result.multi_reference?.configuration.multiscale || result.multiscale?.configuration)?.strategy === 'weighted_average'" class="field-note">Trọng số thực dùng (Global / Toàn / Trên / Dưới): {{ hit.multiscale.applied_weights.map(w => w.toFixed(3)).join(' / ') }}</p>
                    <table><thead><tr><th>View ảnh mẫu</th><th>View kết quả</th><th>Cosine</th></tr></thead>
                        <tbody><tr v-for="score in hit.multiscale.comparisons" :key="`${score.query_view}-${score.candidate_view}`"><td>{{ viewNames[score.query_view] }}</td><td>{{ viewNames[score.candidate_view] }}</td><td>{{ score.similarity.toFixed(4) }}</td></tr></tbody></table>
                    <div class="view-comparison">
                        <MultiScaleViews :path="bestReference(hit)" :views="[hit.multiscale.best_match.query_view]" title="Ảnh mẫu — view có điểm cao nhất" />
                        <MultiScaleViews :path="hit.image_path" :views="[hit.multiscale.best_match.candidate_view]" title="Kết quả — view có điểm cao nhất" />
                    </div>
                    <p class="field-note">Xem trước được tạo từ tệp hiện tại; nếu tệp đã đổi sau khi tìm, hãy lập chỉ mục và tìm lại.</p>
                </section>
            </template>
        </template>
        <p v-else-if="!busy" class="field-note">{{ !collection?.indexed_images ? 'Chưa có ảnh được lập chỉ mục thành công để tìm kiếm.' : !query ? 'Chọn ảnh mẫu để tìm kiếm.' : 'Nhấn Tìm ảnh để xem kết quả.' }}</p>
        <p class="results-footnote">Điểm cuối tổng hợp độ tương đồng với các ảnh mẫu, không phải xác suất hay xác nhận cùng nhân vật. Các nhãn mức độ chỉ để tham khảo. Đổi chế độ hoặc trọng số rồi nhấn Tìm ảnh: embedding hợp lệ được tái sử dụng, nhưng tệp vẫn được kiểm tra lại. Thư viện hiện hỗ trợ tối đa 500 ảnh.</p>
        <ImagePreview :path="previewPath" @close="previewPath = ''" />
    </section>
</template>
