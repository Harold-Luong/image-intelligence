<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import { Channel, convertFileSrc, invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import AppIcon from './AppIcon.vue';
import ImagePreview from './ImagePreview.vue';
import MultiScaleViews from './MultiScaleViews.vue';
import { defaultMultiScale, viewNames, type ImageView, type ScoreBreakdown, type MultiScaleMetadata, type PreparationResponse } from '../multiscale';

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
}
interface Progress { phase: string; processed: number; total: number; failed: number }
const props = defineProps<{ collectionVersion: number; libraryVersion: number }>();
const emit = defineEmits<{ 'busy-change': [busy: boolean]; indexed: [] }>();
const collection = ref<CollectionInfo | null>(null);
const query = ref('');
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
const configuration = computed(() => ({ options: options.value, multiscale: retrievalMode.value === 'multi_scale' ? multiscale.value : null }));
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
    return (retrievalMode.value === 'standard' || validWeights.value) && (t === null || (Number.isFinite(t) && t >= -1 && t <= 1)) &&
        (k === null || (Number.isInteger(k) && k >= 1 && k <= 500));
});
const pending = computed(() => result.value !== null && JSON.stringify(configuration.value) !== appliedOptions.value);
const progressLabel = computed(() => ({ loading_cache: 'Đọc cache', loading_model: 'Nạp model', inference: 'Tính Global', generating_views: 'Tính các view còn thiếu', similarity: 'Tính điểm tương đồng', sorting: 'Sắp xếp kết quả' }[progress.value.phase] || 'Đang xử lý'));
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
onMounted(refreshCollection);
watch(() => props.collectionVersion, refreshCollection);
watch(() => props.libraryVersion, () => { query.value = ''; resolution.value = ''; error.value = ''; void refreshCollection(); });
function fileName(path: string) { return path.split(/[\\/]/).filter(Boolean).pop() || path; }
function label(score: number) {
    return score >= 0.95 ? 'Rất cao' : score >= 0.80 ? 'Cao' : score >= 0.65 ? 'Vừa' : score >= 0.50 ? 'Thấp' : 'Yếu';
}
function useQuery(path: string) {
    if (busy.value) return;
    query.value = path; result.value = null; resolution.value = '';
    expandedHit.value = ''; showQueryViews.value = false;
    previewPath.value = ''; previewFailed.value = false; error.value = '';
}
function queryLoaded(event: Event) {
    const image = event.target as HTMLImageElement;
    resolution.value = `${image.naturalWidth} × ${image.naturalHeight}`;
}
async function selectQuery() {
    if (busy.value) return;
    try {
        const selected = await open({ multiple: false, directory: false,
            filters: [{ name: 'Ảnh', extensions: ['jpg', 'jpeg', 'png', 'webp', 'bmp', 'tif', 'tiff'] }] });
        if (typeof selected === 'string') useQuery(selected);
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
    if (!query.value || !collection.value || busy.value || !validOptions.value) return;
    busy.value = true; error.value = ''; result.value = null;
    expandedHit.value = ''; progress.value = { phase: 'loading_cache', processed: 0, total: 0, failed: 0 };
    const submitted = JSON.parse(JSON.stringify(configuration.value));
    const onProgress = new Channel<Progress>();
    onProgress.onmessage = value => { progress.value = value; };
    try {
        result.value = submitted.multiscale
            ? await invoke<SearchResult>('retrieve_multiscale_images', { queryImage: query.value, options: submitted.options, config: submitted.multiscale, onProgress })
            : await invoke<SearchResult>('retrieve_similar_images', { queryImage: query.value, options: submitted.options });
        appliedOptions.value = JSON.stringify(submitted);
        resolution.value = `${result.value.query_width} × ${result.value.query_height}`;
    } catch (e) { error.value = String(e); }
    finally { busy.value = false; }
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
    <section class="page retrieval-page" aria-labelledby="retrieval-heading">
        <div class="page-heading"><div><h1 id="retrieval-heading">Tìm ảnh tương đồng</h1>
            <p>So sánh từng ảnh trong bộ ảnh với ảnh mẫu. Các kết quả không cần giống nhau.</p></div></div>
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
            <section class="panel retrieval-query" aria-labelledby="query-heading">
                <h2 id="query-heading">Ảnh mẫu</h2>
                <button class="image-picker" :disabled="busy" aria-label="Chọn ảnh mẫu" @click="selectQuery">
                    <img v-if="query && !previewFailed" :key="query" :src="convertFileSrc(query)" :alt="fileName(query)" @load="queryLoaded" @error="previewFailed = true" />
                    <span v-else>{{ previewFailed ? 'Không đọc được ảnh xem trước. Chọn lại ảnh.' : 'Chọn ảnh mẫu' }}</span>
                </button>
                <strong v-if="query" class="retrieval-file-name">{{ fileName(query) }}</strong>
                <p v-if="query" class="selected-path">{{ query }}</p>
                <p class="field-note">{{ resolution || 'Chưa có kích thước ảnh' }} · {{ cacheStatus }}</p>
                <button class="button secondary full-width" :disabled="busy" @click="selectQuery">{{ query ? 'Đổi ảnh mẫu' : 'Chọn ảnh mẫu' }}</button>
                <p class="field-note">Có thể chọn ảnh nằm ngoài bộ ảnh đã lập chỉ mục.</p>
                <template v-if="query && retrievalMode === 'multi_scale'">
                    <button class="button secondary full-width" :disabled="busy" @click="showQueryViews = !showQueryViews">{{ showQueryViews ? 'Ẩn vùng ảnh mẫu' : 'Xem các vùng ảnh mẫu' }}</button>
                    <MultiScaleViews v-if="showQueryViews" :path="query" :views="selectedViews" title="Các view thực tế đưa vào model" />
                </template>
            </section>
            <section class="panel retrieval-options" aria-labelledby="search-options-heading">
                <h2 id="search-options-heading">Thiết lập tìm kiếm</h2>
                <fieldset :disabled="busy">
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
                <button class="button primary full-width" :disabled="busy || !collection?.indexed_images || !query || !validOptions" @click="search">
                    <span v-if="busy && !indexing" class="spinner"></span><AppIcon v-else name="search" />{{ busy && !indexing ? 'Đang tìm…' : 'Tìm ảnh' }}</button>
            </section>
        </div>
        <div v-if="busy && !indexing" class="notice-banner" role="status">{{ preparing ? 'Chuẩn bị multi-scale' : 'Tìm ảnh' }} · {{ progressLabel }} · {{ progress.processed }} / {{ progress.total }}
            <progress :value="progress.processed" :max="progress.total || 1" aria-label="Tiến độ multi-scale" /></div>
        <div v-if="preparation" class="notice-banner" role="status">Đã chuẩn bị {{ preparation.processed }} ảnh · {{ preparation.failed }} lỗi · {{ preparation.elapsed_ms }} ms.
            Cache Global: {{ preparation.cache.global_cache_hits }} · Cache multi-scale: {{ preparation.cache.multiscale_cache_hits }} · Embedding mới: {{ preparation.cache.new_global_embeddings + preparation.cache.new_multiscale_embeddings }}
            <details v-if="preparation.warnings.length"><summary>Cảnh báo chuẩn bị</summary><p v-for="warning in preparation.warnings" :key="warning">{{ warning }}</p></details></div>
        <p v-if="pending" class="pending-banner" role="status">Thiết lập đã đổi. Nhấn Tìm ảnh để áp dụng; kết quả bên dưới vẫn dùng thiết lập trước.</p>
        <template v-if="result">
            <div v-if="result.multiscale" class="notice-banner">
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
                        <div><span>{{ label(hit.similarity) }}</span><b class="mono">{{ hit.similarity.toFixed(4) }}</b></div>
                        <span v-if="hit.is_exact_duplicate" class="badge success">Trùng SHA-256</span>
                        <template v-if="hit.multiscale">
                            <p class="field-note">Global: {{ hit.multiscale.global_similarity?.toFixed(4) ?? 'Không có' }}<br />Cặp tốt nhất: {{ viewNames[hit.multiscale.best_match.query_view] }} → {{ viewNames[hit.multiscale.best_match.candidate_view] }}</p>
                            <p v-if="hit.multiscale.degraded" class="pending-banner">Thiếu view — điểm tính từ dữ liệu chưa đầy đủ.</p>
                            <button class="button secondary full-width" :disabled="busy" @click="expandedHit = expandedHit === hit.image_path ? '' : hit.image_path">{{ expandedHit === hit.image_path ? 'Ẩn chi tiết điểm' : 'Xem chi tiết điểm và vùng' }}</button>
                        </template>
                        <button class="button secondary full-width" :disabled="busy" :aria-label="`Dùng ${hit.file_name} làm ảnh mẫu`" @click="useQuery(hit.image_path)">Dùng làm ảnh mẫu</button>
                    </div>
                </article>
            </div>
            <template v-for="hit in result.results.filter(h => h.image_path === expandedHit)" :key="hit.image_path">
                <section v-if="hit.multiscale" class="panel score-detail">
                    <h2>{{ hit.file_name }} · Điểm cuối {{ hit.similarity.toFixed(4) }}</h2>
                    <p class="field-note">Các vùng có đặc trưng thị giác giống nhau có thể do nền, màu hoặc trang phục. Đây không phải xác nhận danh tính nhân vật.</p>
                    <p v-if="hit.multiscale.degraded" class="pending-banner">Thiếu ở ảnh mẫu: {{ hit.multiscale.missing_query_views.map(v => viewNames[v]).join(', ') || 'Không' }} · Thiếu ở kết quả: {{ hit.multiscale.missing_candidate_views.map(v => viewNames[v]).join(', ') || 'Không' }}</p>
                    <p v-if="result.multiscale?.configuration.strategy === 'weighted_average'" class="field-note">Trọng số thực dùng (Global / Toàn / Trên / Dưới): {{ hit.multiscale.applied_weights.map(w => w.toFixed(3)).join(' / ') }}</p>
                    <table><thead><tr><th>View ảnh mẫu</th><th>View kết quả</th><th>Cosine</th></tr></thead>
                        <tbody><tr v-for="score in hit.multiscale.comparisons" :key="`${score.query_view}-${score.candidate_view}`"><td>{{ viewNames[score.query_view] }}</td><td>{{ viewNames[score.candidate_view] }}</td><td>{{ score.similarity.toFixed(4) }}</td></tr></tbody></table>
                    <div class="view-comparison">
                        <MultiScaleViews :path="result.query_image" :views="[hit.multiscale.best_match.query_view]" title="Ảnh mẫu — view có điểm cao nhất" />
                        <MultiScaleViews :path="hit.image_path" :views="[hit.multiscale.best_match.candidate_view]" title="Kết quả — view có điểm cao nhất" />
                    </div>
                    <p class="field-note">Xem trước được tạo từ tệp hiện tại; nếu tệp đã đổi sau khi tìm, hãy lập chỉ mục và tìm lại.</p>
                </section>
            </template>
        </template>
        <p v-else-if="!busy" class="field-note">{{ !collection?.indexed_images ? 'Chưa có ảnh được lập chỉ mục thành công để tìm kiếm.' : !query ? 'Chọn ảnh mẫu để tìm kiếm.' : 'Nhấn Tìm ảnh để xem kết quả.' }}</p>
        <p class="results-footnote">Điểm cosine so sánh từng kết quả với ảnh mẫu. Các nhãn Rất cao / Cao / Vừa / Thấp / Yếu chỉ để tham khảo, không phải xác suất hay xác nhận cùng nhân vật. Điểm 1,0000 không chứng minh trùng tệp; bản trùng được kiểm tra bằng SHA-256.</p>
        <ImagePreview :path="previewPath" @close="previewPath = ''" />
    </section>
</template>
