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
const fusionNames: Record<FusionMode, string> = { hybrid: 'Kết hợp các cách so sánh', max: 'Ưu tiên ảnh giống một mẫu nhất', average: 'Ưu tiên điểm trung bình với các mẫu', centroid: 'So sánh với đặc điểm tổng hợp của các mẫu' };
const weightFields = [{ key: 'max_weight', label: 'Giống một mẫu nhất' }, { key: 'average_weight', label: 'Trung bình với các mẫu' }, { key: 'centroid_weight', label: 'Đặc điểm tổng hợp của các mẫu' }] as const;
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
const advancedOpen = ref(false);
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
const progressLabel = computed(() => ({ references: 'Đang phân tích ảnh mẫu', complete: 'Hoàn tất', loading_cache: 'Đang đọc dữ liệu đã lưu', loading_model: 'Đang chuẩn bị tìm kiếm', inference: 'Đang phân tích ảnh', generating_views: 'Đang phân tích các vùng ảnh', similarity: 'Đang so sánh ảnh', sorting: 'Đang sắp xếp kết quả' }[progress.value.phase] || 'Đang xử lý'));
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
function resetFilter() {
    mode.value = 'combined'; threshold.value = 0.70;
}
function broadenSearch() {
    mode.value = 'topk';
    void search();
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
        <div class="page-heading"><div><h1 id="retrieval-heading">Tìm ảnh giống ảnh mẫu</h1>
            <p>Chọn ảnh mẫu để tìm những ảnh có hình dáng, màu sắc hoặc bố cục gần giống trong thư mục của bạn.</p></div></div>
        <div class="panel retrieval-collection">
            <div><div class="section-heading"><span class="step-number">01</span><h2>Chọn thư mục ảnh</h2></div>
                <p class="selected-path">{{ collection?.directory || 'Chọn nơi chứa ảnh bạn muốn tìm, hoặc dùng thư mục đã quét ở trang Quét thư mục.' }}</p>
                <p v-if="collection" class="field-note">Đã sẵn sàng tìm trong {{ collection.indexed_images }} ảnh.<template v-if="collection.failed"> Có {{ collection.failed }} ảnh không xử lý được.</template></p>
                <p class="field-note">Tìm cả trong thư mục con, tối đa 500 ảnh. Cập nhật thư mục ảnh sau khi thêm, đổi tên hoặc sửa ảnh.</p>
            </div>
            <div class="retrieval-actions">
                <button class="button secondary" :disabled="busy" @click="indexDirectory()"><AppIcon name="folder" />{{ collection ? 'Đổi thư mục ảnh' : 'Chọn thư mục ảnh' }}</button>
                <button v-if="collection" class="button secondary" :disabled="busy" @click="indexDirectory(true)">Cập nhật thư mục ảnh</button>
            </div>
        </div>
        <p v-if="error" class="error-banner" role="alert">{{ error }}</p>
        <div v-if="indexing" class="panel progress-panel" role="status">
            <strong>Đang chuẩn bị thư mục ảnh · {{ progress.processed }} / {{ progress.total }} ảnh · {{ progress.failed }} lỗi</strong>
            <progress :value="progress.processed" :max="progress.total || 1" aria-label="Tiến độ chuẩn bị thư mục ảnh" />
        </div>
        <details v-if="collection?.warnings.length" class="panel warnings"><summary>{{ collection.warnings.length }} lưu ý khi chuẩn bị thư mục ảnh</summary>
            <p v-for="(warning, i) in collection.warnings" :key="i">{{ warning }}</p></details>
        <div class="retrieval-layout">
            <section :class="['panel retrieval-query', { 'reference-drop-active': dragOver }]" aria-labelledby="query-heading">
                <div class="section-heading"><span class="step-number">02</span><h2 id="query-heading">Chọn ảnh mẫu</h2></div>
                <p class="field-note">Kéo thả ảnh vào đây hoặc chọn từ máy. Đã chọn {{ queries.length }} / 20 ảnh mẫu.</p>
                <button class="image-picker" :disabled="busy || selectionBusy" aria-label="Chọn ảnh mẫu" @click="selectQuery">
                    <img v-if="query && !previewFailed" :key="query" :src="convertFileSrc(query)" :alt="fileName(query)" @load="queryLoaded" @error="previewFailed = true" />
                    <span v-else>{{ previewFailed ? 'Không đọc được ảnh xem trước. Chọn lại ảnh.' : 'Chọn ảnh mẫu' }}</span>
                </button>
                <strong v-if="query" class="retrieval-file-name">{{ fileName(query) }}</strong>
                <p v-if="resolution" class="field-note">{{ resolution }}</p>
                <div class="reference-actions">
                    <button class="button secondary" :disabled="busy || selectionBusy || queries.length === 20" @click="selectQuery">{{ selectionBusy ? 'Đang kiểm tra…' : queries.length ? 'Thêm ảnh mẫu' : 'Chọn ảnh mẫu' }}</button>
                    <button v-if="queries.length" class="button secondary" :disabled="busy || selectionBusy" @click="removeQuery()">Bỏ chọn tất cả</button>
                </div>
                <p v-if="selectionNotice" class="pending-banner reference-notice" role="status">{{ selectionNotice }}</p>
                <div class="reference-grid">
                    <article v-for="(path, index) in queries" :key="path" class="reference-card">
                        <button class="reference-thumb" :aria-label="`Xem ảnh mẫu ${index + 1}: ${fileName(path)}`" @click="previewPath = path"><img :src="convertFileSrc(path)" :alt="fileName(path)" loading="lazy" /></button>
                        <span :title="path">{{ index + 1 }}. {{ fileName(path) }}</span>
                        <button class="button secondary" :disabled="busy || selectionBusy" :aria-label="`Bỏ chọn ảnh mẫu ${index + 1}`" @click="removeQuery(path)">Bỏ chọn</button>
                    </article>
                </div>
                <p class="field-note">Ảnh mẫu có thể nằm ngoài thư mục tìm kiếm. Các tệp y hệt nhau chỉ được tính một lần.</p>
                <template v-if="query && retrievalMode === 'multi_scale'">
                    <button class="button secondary full-width" :disabled="busy" @click="showQueryViews = !showQueryViews">{{ showQueryViews ? 'Ẩn vùng ảnh mẫu' : 'Xem các vùng ảnh mẫu' }}</button>
                    <MultiScaleViews v-if="showQueryViews" :path="query" :views="selectedViews" title="Các vùng ảnh dùng để so sánh" />
                </template>
            </section>
            <section class="panel retrieval-options" aria-labelledby="search-options-heading">
                <div class="section-heading"><span class="step-number">03</span><h2 id="search-options-heading">Chọn cách tìm</h2></div>
                <fieldset :disabled="busy">
                    <div class="search-filter-control">
                        <label for="retrieval-filter">Bạn muốn tìm rộng hay lọc kỹ?</label>
                        <input id="retrieval-filter" v-model.number="threshold" type="range" min="-1" max="1" step="0.01"
                            :disabled="mode === 'topk'" aria-describedby="retrieval-filter-note"
                            :aria-valuetext="Number.isFinite(threshold) ? (threshold === 0.70 ? 'Mức lọc mặc định' : threshold < 0.70 ? 'Rộng hơn mức mặc định' : 'Kỹ hơn mức mặc định') : 'Mức lọc không hợp lệ'" />
                        <div class="filter-endpoints" aria-hidden="true"><span>Tìm rộng hơn</span><span>Lọc kỹ hơn</span></div>
                        <p id="retrieval-filter-note" class="field-note">{{ mode === 'topk' ? 'Đang bỏ lọc theo điểm. Kết quả vẫn được xếp từ giống nhất đến ít giống hơn.' : 'Kéo sang phải để lọc bớt ảnh ít giống. Kéo sang trái để xem thêm kết quả.' }}</p>
                        <button v-if="threshold !== 0.70 || mode !== 'combined'" class="button secondary" @click="resetFilter">Về mức lọc mặc định</button>
                    </div>
                    <label v-if="mode !== 'threshold'">Số ảnh hiển thị tối đa<select v-model="limitChoice">
                        <option v-for="n in [10, 20, 50, 100, 500]" :key="n" :value="String(n)">{{ n }} ảnh</option><option value="custom">Nhập số khác</option>
                    </select></label>
                    <label v-if="mode !== 'threshold' && limitChoice === 'custom'">Số ảnh muốn xem<input v-model.number="customLimit" type="number" min="1" max="500" step="1" /></label>
                    <p v-if="mode === 'threshold'" class="field-note">Đang hiển thị tất cả ảnh đạt mức lọc. Có thể giới hạn số ảnh trong Tùy chọn nâng cao.</p>
                    <label class="filter-toggle"><input v-model="excludeQuery" type="checkbox" />Ẩn chính ảnh mẫu khỏi kết quả</label>
                    <label class="filter-toggle"><input v-model="excludeExact" type="checkbox" />Ẩn các bản sao y hệt tệp ảnh mẫu</label>
                    <details class="retrieval-advanced" :open="advancedOpen" @toggle="advancedOpen = ($event.target as HTMLDetailsElement).open">
                        <summary>Tùy chọn nâng cao</summary>
                        <div class="advanced-fields">
                            <p class="field-note">Bạn có thể giữ nguyên các thiết lập này để bắt đầu tìm.</p>
                            <label>Cách lọc kết quả<select v-model="mode">
                                <option value="combined">Lọc theo độ giống và giới hạn số ảnh</option>
                                <option value="threshold">Hiển thị tất cả ảnh đạt mức lọc</option>
                                <option value="topk">Chỉ giới hạn số ảnh, không lọc theo điểm</option>
                            </select></label>
                            <label v-if="mode !== 'topk'" for="retrieval-threshold">Điểm tối thiểu
                                <input id="retrieval-threshold" v-model.number="threshold" type="number" min="-1" max="1" step="0.01" aria-describedby="threshold-explanation" />
                            </label>
                            <p v-if="mode !== 'topk'" id="threshold-explanation" class="field-note">Chỉ giữ ảnh có điểm từ mức này trở lên (−1 đến 1). Điểm cao hơn nghĩa là hệ thống đánh giá giống hơn, không phải phần trăm giống nhau. Mức mặc định là 0,70; kết quả còn tùy bộ ảnh và cách so sánh.</p>
                            <template v-if="queries.length > 1">
                                <label>Cách kết hợp ảnh mẫu<select v-model="fusionMode"><option v-for="(name, value) in fusionNames" :key="value" :value="value">{{ name }}</option></select></label>
                                <p class="field-note">“Giống một mẫu nhất” tìm theo bất kỳ mẫu nào. “Điểm trung bình” xét mức giống với các mẫu cùng nhau.</p>
                                <details v-if="fusionMode === 'hybrid' || !validFusionWeights" class="fusion-controls" :open="!validFusionWeights">
                                    <summary>Mức ưu tiên của từng cách so sánh</summary>
                                    <label v-for="field in weightFields" :key="field.key">{{ field.label }}<input v-model.number="fusionWeights[field.key]" type="number" min="0" step="0.05" /></label>
                                    <p class="field-note">Tỷ lệ đóng góp theo thứ tự trên: {{ normalizedFusion }}. Đây là tỷ lệ kết hợp cách tính, không phải độ giống của ảnh.</p>
                                    <p v-if="fusionMode !== 'hybrid'" class="field-note">Khôi phục các giá trị hợp lệ để tiếp tục. Mức ưu tiên này chỉ ảnh hưởng kết quả khi chọn Kết hợp các cách so sánh.</p>
                                    <button class="button secondary" @click="fusionWeights = defaultFusionWeights()">Khôi phục mức ưu tiên mặc định</button>
                                </details>
                            </template>
                            <label>Phạm vi so sánh<select v-model="retrievalMode"><option value="standard">So sánh cơ bản</option><option value="multi_scale">So sánh thêm các vùng ảnh</option></select></label>
                            <p class="field-note">{{ retrievalMode === 'standard' ? 'Dùng vùng giữa ảnh để so sánh.' : 'Xét thêm toàn ảnh, phần trên hoặc phần dưới. Lần tìm đầu tiên có thể lâu hơn.' }}</p>
                            <template v-if="retrievalMode === 'multi_scale'">
                                <p class="field-note">Vùng giữa ảnh luôn được giữ làm mốc so sánh.</p>
                                <label v-for="view in (['full_image', 'upper_region', 'lower_region'] as const)" :key="view" class="filter-toggle"><input v-model="multiscale[view]" type="checkbox" />{{ viewNames[view] }}</label>
                                <label class="filter-toggle"><input v-model="multiscale.cross_view" type="checkbox" />So sánh toàn ảnh với phần trên / dưới</label>
                                <label>Cách kết hợp điểm các vùng<select v-model="multiscale.strategy">
                                    <option value="global_only">Chỉ dùng điểm vùng giữa</option><option value="weighted_average">Trung bình theo mức ưu tiên</option>
                                    <option value="maximum_similarity">Lấy cặp vùng giống nhất (thử nghiệm)</option><option value="balanced">Kết hợp điểm vùng giữa và các vùng khác</option>
                                </select></label>
                                <p v-if="multiscale.strategy === 'weighted_average'" class="field-note">Tính trung bình khi so sánh các vùng cùng vị trí. So sánh khác vùng chỉ để xem chi tiết, không ảnh hưởng thứ tự kết quả.</p>
                                <p v-if="multiscale.strategy === 'balanced'" class="field-note">Kết hợp 50% điểm vùng giữa, 30% điểm trung bình các vùng cùng vị trí và 20% điểm cặp vùng giống nhất.</p>
                                <p v-if="multiscale.strategy === 'maximum_similarity'" class="field-note">Có thể trả về ảnh chỉ giống phần nền hoặc một vùng nhỏ.</p>
                                <details v-if="multiscale.strategy === 'weighted_average' || !validWeights" class="weight-controls" :open="!validWeights"><summary>Mức ưu tiên của từng vùng</summary>
                                    <label v-for="(view, index) in (['global','full_image','upper_region','lower_region'] as const)" :key="view">{{ viewNames[view] }}
                                        <input v-model.number="multiscale.weights[index]" type="number" min="0" step="0.05" :disabled="!selectedViews.includes(view)" /></label>
                                    <p class="field-note">Số lớn hơn nghĩa là vùng đó đóng góp nhiều hơn vào điểm kết quả. Ứng dụng tự cân đối các giá trị.</p>
                                </details>
                                <button class="button secondary" @click="multiscale = defaultMultiScale()">Khôi phục cách so sánh vùng mặc định</button>
                                <button class="button secondary" :disabled="!collection || !validWeights" @click="prepareViews">Phân tích trước các vùng ảnh</button>
                                <p class="field-note">Không bắt buộc: ứng dụng sẽ tự phân tích khi tìm. Dữ liệu đã lưu được dùng lại ở những lần sau.</p>
                            </template>
                        </div>
                    </details>
                </fieldset>
                <div v-if="!validOptions" class="error-banner" role="alert">
                    <p>Kiểm tra lại thiết lập: điểm từ −1 đến 1, số ảnh từ 1 đến 500. Mức ưu tiên phải là số không âm và có ít nhất một giá trị lớn hơn 0.</p>
                    <button class="button secondary" @click="advancedOpen = true">Mở thiết lập để kiểm tra</button>
                </div>
                <p v-if="!collection?.indexed_images || !query" class="field-note">{{ !collection?.indexed_images ? 'Chọn và chuẩn bị thư mục ảnh ở bước 1 để bắt đầu.' : 'Chọn ít nhất một ảnh mẫu ở bước 2 để bắt đầu.' }}</p>
                <button class="button primary full-width" :disabled="busy || selectionBusy || !collection?.indexed_images || !query || !validOptions" @click="search">
                    <span v-if="busy && !indexing" class="spinner"></span><AppIcon v-else name="search" />{{ busy && !indexing ? 'Đang tìm…' : 'Tìm ảnh' }}</button>
            </section>
        </div>
        <div v-if="busy && !indexing" class="notice-banner" role="status">{{ preparing ? 'Phân tích các vùng ảnh' : 'Tìm ảnh' }} · {{ progressLabel }} · {{ progress.processed }} / {{ progress.total }}
            <progress :value="progress.processed" :max="progress.total || 1" aria-label="Tiến độ xử lý ảnh" />
            <button v-if="requestId" class="button secondary" :disabled="cancelling" @click="cancelSearch">{{ cancelling ? 'Đang hủy…' : 'Hủy tìm kiếm' }}</button>
            <p v-if="cancelling" class="field-note">Đang hoàn tất bước xử lý hiện tại trước khi dừng. Dữ liệu đã phân tích được giữ lại cho lần tìm sau.</p>
        </div>
        <p v-if="cancelled" class="notice-banner" role="status">Đã hủy tìm kiếm. Bạn có thể đổi ảnh mẫu hoặc tìm lại.</p>
        <div v-if="preparation" class="notice-banner" role="status">Đã chuẩn bị {{ preparation.processed }} ảnh · {{ preparation.failed }} lỗi · {{ preparation.elapsed_ms }} ms.
            <details><summary>Thông tin kỹ thuật</summary>Cache vùng giữa: {{ preparation.cache.global_cache_hits }} · Cache các vùng khác: {{ preparation.cache.multiscale_cache_hits }} · Đặc trưng mới: {{ preparation.cache.new_global_embeddings + preparation.cache.new_multiscale_embeddings }}</details>
            <details v-if="preparation.warnings.length"><summary>Cảnh báo chuẩn bị</summary><p v-for="warning in preparation.warnings" :key="warning">{{ warning }}</p></details></div>
        <p v-if="pending" class="pending-banner" role="status">Thiết lập đã đổi. Nhấn Tìm ảnh để áp dụng; kết quả bên dưới vẫn dùng thiết lập trước.</p>
        <template v-if="result">
            <div class="retrieval-result-heading" role="status">
                <h2>{{ result.returned_results }} ảnh tìm được</h2>
                <p class="field-note">Xếp từ giống nhất đến ít giống hơn trong {{ result.total_candidates }} ảnh đã so sánh.</p>
                <p v-if="result.total_matches > result.returned_results" class="field-note">Có {{ result.total_matches }} ảnh đạt mức lọc. Tăng số ảnh hiển thị nếu bạn muốn xem thêm.</p>
                <p v-if="result.threshold === null" class="field-note">Đang hiển thị kết quả không lọc theo điểm; có thể gồm cả ảnh ít giống.</p>
            </div>
            <details class="retrieval-diagnostics"><summary>Thông tin kỹ thuật của lần tìm này</summary>
            <div v-if="result.multi_reference" class="notice-banner">
                <strong>{{ result.multi_reference.references.length }} ảnh mẫu hợp lệ · {{ result.multi_reference.single_reference_compatibility ? 'So sánh với một ảnh mẫu' : fusionNames[result.multi_reference.configuration.mode] }}</strong>
                <p v-if="result.multi_reference.applied_weights">Trọng số áp dụng Max / Average / Centroid: {{ result.multi_reference.applied_weights.map(w => `${(w*100).toFixed(1)}%`).join(' / ') }}</p>
                <p>Cache Global: {{ result.multi_reference.cache.global_cache_hits }} · Cache vùng: {{ result.multi_reference.cache.multiscale_cache_hits }} · Hit RAM: {{ result.multi_reference.cache.memory_hits }} · Embedding mới: {{ result.multi_reference.cache.new_global_embeddings + result.multi_reference.cache.new_multiscale_embeddings }}</p>
                <p v-if="!result.multi_reference.single_reference_compatibility || result.multi_reference.configuration.multiscale">Xử lý đặc trưng: {{ result.multi_reference.feature_extraction_ms }} ms (suy luận và nạp model khi cần: {{ result.multi_reference.cache.inference_ms }} ms) · Tính điểm: {{ result.multi_reference.similarity_ms }} ms · Sắp xếp: {{ result.multi_reference.sort_ms }} ms · Tổng: {{ result.elapsed_ms }} ms</p>
                <p v-else>Tổng: {{ result.elapsed_ms }} ms · Suy luận và nạp model khi cần: {{ result.multi_reference.cache.inference_ms }} ms. Standard một mẫu chưa tách thời gian kiểm tra thư viện và tính điểm.</p>
                <p v-if="!result.multi_reference.centroid_available">Không dùng được đặc điểm tổng hợp của các mẫu; xem lưu ý và tỷ lệ thực dùng.</p>
            </div>
            <div v-if="result.multiscale && !result.multi_reference" class="notice-banner">
                Multi-scale · {{ result.multiscale.configuration.strategy }} · Cache Global: {{ result.multiscale.cache.global_cache_hits }} · Cache multi-scale: {{ result.multiscale.cache.multiscale_cache_hits }} (gồm {{ result.multiscale.cache.memory_hits }} hit RAM)
                · Embedding mới: {{ result.multiscale.cache.new_global_embeddings + result.multiscale.cache.new_multiscale_embeddings }} · View giống nhau dùng lại: {{ result.multiscale.cache.identical_views_reused }}
                · Xử lý đặc trưng: {{ result.multiscale.feature_extraction_ms }} ms · Tính điểm: {{ result.multiscale.similarity_ms }} ms · Sắp xếp: {{ result.multiscale.sort_ms }} ms
            </div>
            <div class="stats-grid retrieval-stats">
                <article class="stat-card"><span>Ảnh trong thư mục</span><strong>{{ result.total_indexed }}</strong></article>
                <article class="stat-card"><span>Ảnh đã so sánh</span><strong>{{ result.total_candidates }}</strong></article>
                <article class="stat-card"><span>Đạt điều kiện</span><strong>{{ result.total_matches }}</strong></article>
                <article class="stat-card"><span>Kết quả hiển thị</span><strong>{{ result.returned_results }}</strong></article>
            </div>
            <p class="field-note" role="status">Ngưỡng đã áp dụng: {{ result.threshold === null ? 'Không lọc' : result.threshold.toFixed(2) }} · Giới hạn: {{ result.limit ?? 'Tất cả kết quả đạt ngưỡng' }} · {{ result.elapsed_ms }} ms · Ảnh mẫu: {{ cacheStatus }}.</p>
            <p class="field-note">Số ảnh đã so sánh không gồm ảnh bị loại theo tùy chọn hoặc tệp bị mất/thay đổi.</p>
            </details>
            <details v-if="result.warnings.length" class="panel warnings" open><summary>{{ result.warnings.length }} cảnh báo</summary>
                <p v-for="(warning, i) in result.warnings" :key="i">{{ warning }}</p></details>
            <section v-if="!result.results.length" class="panel empty-filter"><h2>Chưa tìm thấy ảnh phù hợp</h2>
                <p>Thử kéo mức lọc về phía Tìm rộng hơn, chọn ảnh mẫu khác hoặc kiểm tra các tùy chọn ẩn ảnh.</p>
                <button v-if="result.threshold !== null" class="button secondary" :disabled="busy || selectionBusy || !validOptions" @click="broadenSearch">Tìm lại không giới hạn điểm</button>
            </section>
            <div v-else class="gallery retrieval-gallery">
                <article v-for="hit in result.results" :key="hit.image_path" class="thumbnail-card">
                    <button class="thumbnail-button" :aria-label="`Xem ảnh ${hit.file_name}`" @click="previewPath = hit.image_path">
                        <img :src="convertFileSrc(hit.image_path)" :alt="hit.file_name" loading="lazy" decoding="async" />
                        <span class="reference-badge">#{{ hit.rank }}</span>
                    </button>
                    <div class="image-details"><strong class="truncate" :title="hit.image_path">{{ hit.file_name }}</strong>
                        <span v-if="hit.is_exact_duplicate" class="badge success">Bản sao y hệt tệp ảnh mẫu</span>
                        <p v-if="hit.multiscale?.degraded || result.fusion_details?.[hit.image_path]?.degraded" class="field-note">Một số vùng ảnh chưa xử lý được. Xem chi tiết để biết thêm.</p>
                        <details class="reference-score-detail"><summary>Xem điểm và chi tiết</summary>
                        <p class="selected-path">{{ hit.image_path }}</p>
                        <p class="field-note">Điểm giống: <b class="mono">{{ hit.similarity.toFixed(4) }}</b>. Điểm cao hơn nghĩa là hệ thống đánh giá giống hơn, không phải phần trăm giống nhau.</p>
                        <template v-if="result.fusion_details?.[hit.image_path]">
                            <p class="field-note">Giống một mẫu nhất: {{ result.fusion_details[hit.image_path]!.max_similarity.toFixed(4) }} · Trung bình với các mẫu: {{ result.fusion_details[hit.image_path]!.average_similarity.toFixed(4) }} · Đặc điểm tổng hợp: {{ result.fusion_details[hit.image_path]!.centroid_similarity?.toFixed(4) ?? 'Không có' }}</p>
                            <p class="field-note">Mẫu khớp nhất: {{ fileName(bestReference(hit)) }}</p>
                            <p v-if="result.fusion_details[hit.image_path]!.degraded" class="pending-banner">Chưa phân tích đủ các vùng ảnh; kết quả dựa trên các vùng đã xử lý được.</p>
                            <details class="reference-score-detail"><summary>Điểm theo từng ảnh mẫu</summary>
                                <p v-for="(reference, index) in result.multi_reference?.references" :key="reference.id"><button class="reference-score-link" @click="previewPath = reference.image_path">{{ fileName(reference.image_path) }}</button>: {{ result.fusion_details[hit.image_path]!.reference_scores[index]?.toFixed(4) }}</p>
                            </details>
                        </template>
                        <template v-if="hit.multiscale">
                            <p class="field-note">Vùng giữa ảnh: {{ hit.multiscale.global_similarity?.toFixed(4) ?? 'Không có' }}<br />Cặp tốt nhất: {{ viewNames[hit.multiscale.best_match.query_view] }} → {{ viewNames[hit.multiscale.best_match.candidate_view] }}</p>
                            <p v-if="hit.multiscale.degraded" class="pending-banner">Chưa phân tích đủ các vùng ảnh; điểm được tính từ dữ liệu hiện có.</p>
                            <button class="button secondary full-width" :disabled="busy" @click="expandedHit = expandedHit === hit.image_path ? '' : hit.image_path">{{ expandedHit === hit.image_path ? 'Ẩn chi tiết điểm' : 'Xem chi tiết điểm và vùng' }}</button>
                        </template>
                        </details>
                        <button class="button secondary full-width" :disabled="busy || selectionBusy" :aria-label="`Dùng ${hit.file_name} làm ảnh mẫu`" @click="useQuery(hit.image_path)">Dùng làm ảnh mẫu</button>
                        <button class="button secondary full-width" :disabled="busy || selectionBusy || queries.length === 20" :aria-label="`Thêm ${hit.file_name} vào ảnh mẫu`" @click="addQueries([hit.image_path])">Thêm vào ảnh mẫu</button>
                    </div>
                </article>
            </div>
            <template v-for="hit in result.results.filter(h => h.image_path === expandedHit)" :key="hit.image_path">
                <section v-if="hit.multiscale" class="panel score-detail">
                    <h2>{{ hit.file_name }} · Điểm cuối {{ hit.similarity.toFixed(4) }}</h2>
                    <p class="field-note">Các vùng có đặc trưng thị giác giống nhau có thể do nền, màu hoặc trang phục. Đây không phải xác nhận danh tính nhân vật.</p>
                    <p v-if="hit.multiscale.degraded" class="pending-banner">Thiếu ở ảnh mẫu: {{ hit.multiscale.missing_query_views.map(v => viewNames[v]).join(', ') || 'Không' }} · Thiếu ở kết quả: {{ hit.multiscale.missing_candidate_views.map(v => viewNames[v]).join(', ') || 'Không' }}</p>
                    <p class="field-note">Chi tiết so sánh vùng dưới đây thuộc ảnh mẫu giống nhất: {{ fileName(bestReference(hit)) }}. Điểm cặp: {{ hit.multiscale.final_similarity.toFixed(4) }}.</p>
                    <p v-if="(result.multi_reference?.configuration.multiscale || result.multiscale?.configuration)?.strategy === 'weighted_average'" class="field-note">Mức ưu tiên thực dùng (Giữa / Toàn / Trên / Dưới): {{ hit.multiscale.applied_weights.map(w => w.toFixed(3)).join(' / ') }}</p>
                    <table><thead><tr><th>Vùng ảnh mẫu</th><th>Vùng ảnh kết quả</th><th>Điểm giống</th></tr></thead>
                        <tbody><tr v-for="score in hit.multiscale.comparisons" :key="`${score.query_view}-${score.candidate_view}`"><td>{{ viewNames[score.query_view] }}</td><td>{{ viewNames[score.candidate_view] }}</td><td>{{ score.similarity.toFixed(4) }}</td></tr></tbody></table>
                    <div class="view-comparison">
                        <MultiScaleViews :path="bestReference(hit)" :views="[hit.multiscale.best_match.query_view]" title="Ảnh mẫu — vùng có điểm cao nhất" />
                        <MultiScaleViews :path="hit.image_path" :views="[hit.multiscale.best_match.candidate_view]" title="Kết quả — vùng có điểm cao nhất" />
                    </div>
                    <p class="field-note">Xem trước được tạo từ tệp hiện tại; nếu tệp đã đổi sau khi tìm, hãy cập nhật thư mục ảnh và tìm lại.</p>
                </section>
            </template>
        </template>
        <p v-else-if="!busy" class="field-note">{{ !collection?.indexed_images ? 'Chưa có ảnh sẵn sàng để tìm. Hãy chọn hoặc cập nhật thư mục ảnh.' : !query ? 'Chọn ảnh mẫu để tìm kiếm.' : 'Nhấn Tìm ảnh để xem kết quả.' }}</p>
        <p class="results-footnote">Ảnh giống nhau về hình dáng, màu sắc hoặc bố cục chưa chắc là cùng người hoặc cùng vật.</p>
        <ImagePreview :path="previewPath" @close="previewPath = ''" />
    </section>
</template>
