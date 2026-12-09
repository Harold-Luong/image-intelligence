<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, reactive, ref, watch } from 'vue';
import { Channel, convertFileSrc, invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import AppIcon from './AppIcon.vue';
import FacePreview from './FacePreview.vue';
import { defaultFaceConfig, fileName, type FaceFolderProgress, type FaceFolderResult, type FaceResult, type FaceSearchImage, type FaceSearchResult } from '../faces';

const props = defineProps<{ sharedDirectory?: string; embedded?: boolean; referencePath?: string }>();
const emit = defineEmits<{ 'busy-change': [value: boolean] }>();
const queryPath = ref('');
const reference = ref<FaceResult | null>(null);
const selection = ref<string[]>([]);
const directory = ref('');
const config = reactive(defaultFaceConfig());
const threshold = ref(0.5);
const excludeQuery = ref(false);
const library = ref<FaceFolderResult | null>(null);
const result = ref<FaceSearchResult | null>(null);
const busy = ref(false);
const loading = ref(true);
const cancelling = ref(false);
const requestId = ref('');
const error = ref('');
const notice = ref('');
const status = ref('');
const progress = ref<FaceFolderProgress | null>(null);
const page = ref(1);
const selectedImage = ref<FaceSearchImage | null>(null);
const showMatches = ref(false);
const dialog = ref<HTMLDialogElement>();
let disposed = false;
const validFaces = computed(() => reference.value?.faces.filter(f => !f.error && !f.excluded && f.aligned_path) || []);
const queryIds = computed(() => selection.value.length ? selection.value : validFaces.value.map(f => f.id));
const configValid = computed(() => Number.isFinite(config.threshold) && config.threshold >= .3 && config.threshold <= .95);
const thresholdValid = computed(() => Number.isFinite(threshold.value) && threshold.value >= 0 && threshold.value <= 1);
const referencePending = computed(() => !!reference.value && (queryPath.value.trim() !== reference.value.source_path || JSON.stringify(config) !== JSON.stringify(reference.value.config)));
const libraryPending = computed(() => !library.value || directory.value.trim() !== library.value.directory || JSON.stringify(config) !== JSON.stringify(library.value.config));
const canSearch = computed(() => !loading.value && !busy.value && !!reference.value && !referencePending.value && queryIds.value.length > 0 && !!directory.value.trim() && configValid.value && thresholdValid.value);
const canSubmit = computed(() => !loading.value && !busy.value && !!queryPath.value.trim() && !!directory.value.trim() && configValid.value && thresholdValid.value && (!reference.value || referencePending.value || queryIds.value.length > 0));
const resultPending = computed(() => !!result.value && (referencePending.value || libraryPending.value || result.value.query_id !== reference.value?.id || result.value.scan_id !== library.value?.scan_id || result.value.threshold !== threshold.value || result.value.exclude_query_image !== excludeQuery.value || [...result.value.query_face_ids].sort().join('|') !== [...queryIds.value].sort().join('|')));
const pages = computed(() => Math.max(1, Math.ceil((result.value?.images.length || 0) / 24)));
const images = computed(() => result.value?.images.slice((page.value-1)*24, page.value*24) || []);
watch(() => busy.value || loading.value, value => emit('busy-change', value), { flush: 'sync', immediate: true });
watch(selectedImage, async value => { showMatches.value=false; if (value) { await nextTick(); dialog.value?.showModal(); } });
watch(() => props.referencePath, path => {
    if (!props.embedded || queryPath.value === (path || '')) return;
    const previous = reference.value;
    queryPath.value = path || ''; reference.value = null; selection.value = []; result.value = null;
    error.value = ''; notice.value = ''; selectedImage.value = null;
    if (previous) void invoke('release_face_processing', { processingId: previous.id }).catch(() => {});
}, { immediate: true });
onMounted(async () => {
    try {
        library.value = await invoke<FaceFolderResult | null>('face_library_snapshot');
        if (disposed) return;
        directory.value = props.sharedDirectory || library.value?.directory || '';
        if (library.value && library.value.directory === directory.value) Object.assign(config,library.value.config);
    } catch (e) { error.value=String(e); }
    finally { loading.value=false; }
});
onUnmounted(() => {
    disposed = true;
    if (requestId.value) void invoke('cancel_face_operation',{requestId:requestId.value}).catch(() => {});
    if (reference.value) void invoke('release_face_processing', { processingId: reference.value.id }).catch(() => {});
});
function begin(message: string) {
    busy.value=true; cancelling.value=false; error.value=''; notice.value=''; progress.value=null;
    selectedImage.value=null; status.value=message; requestId.value=crypto.randomUUID(); return requestId.value;
}
function end(id: string) { if (requestId.value===id) { requestId.value=''; busy.value=false; cancelling.value=false; progress.value=null; } }
async function pickQuery() {
    try {
        const path=await open({multiple:false,directory:false,filters:[{name:'Ảnh',extensions:['jpg','jpeg','png','webp','bmp','tif','tiff']}]});
        if (typeof path==='string') { queryPath.value=path; await detectReference(); }
    } catch (e) { error.value=String(e); }
}
async function pickDirectory() {
    try { const path=await open({directory:true,multiple:false}); if (typeof path==='string') directory.value=path; }
    catch (e) { error.value=String(e); }
}
async function detectReference() {
    if (busy.value || !queryPath.value.trim() || !configValid.value) return;
    const id=begin('Đang tìm khuôn mặt trong ảnh mẫu');
    const onProgress=new Channel<string>();
    onProgress.onmessage=message => { if (requestId.value===id) status.value=message; };
    try {
        const value=await invoke<FaceResult>('process_face_image',{requestId:id,path:queryPath.value.trim(),config:{...config},onProgress});
        if (disposed || requestId.value !== id || cancelling.value) { await invoke('release_face_processing',{processingId:value.id}); notice.value='Đã hủy thay ảnh mẫu.'; return false; }
        const previous=reference.value;
        reference.value=value; queryPath.value=value.source_path; selection.value=[]; result.value=null;
        if (previous) await invoke('release_face_processing',{processingId:previous.id});
        if (!validFaces.value.length) notice.value='Không có mặt hợp lệ trong ảnh mẫu. Thử giảm mức lọc tìm mặt hoặc chọn ảnh khác.';
        return true;
    } catch (e) { if (!disposed && requestId.value === id) { if (cancelling.value) notice.value='Đã hủy. Ảnh mẫu trước vẫn được giữ.'; else error.value=String(e); } return false; }
    finally { end(id); }
}
function toggleFace(id: string) {
    if (busy.value || !validFaces.value.some(f => f.id===id)) return;
    selection.value=selection.value.includes(id) ? selection.value.filter(v=>v!==id) : [...selection.value,id];
}
function queryLabel(id: string) { return reference.value?.faces.find(f=>f.id===id)?.index ?? '?'; }
async function submitSearch() {
    if (!canSubmit.value) return;
    if (!reference.value || referencePending.value) {
        const detected = await detectReference();
        if (!detected || disposed || !validFaces.value.length) return;
        if (validFaces.value.length > 1) {
            notice.value = 'Ảnh có nhiều khuôn mặt. Chọn mặt cần tìm bên dưới, hoặc giữ tất cả, rồi bấm Tìm kiếm.';
            return;
        }
    }
    await search();
}
async function search(forceScan=false) {
    if (!canSearch.value || !reference.value) return;
    const id=begin('Đang chuẩn bị tìm ảnh');
    try {
        if (forceScan || libraryPending.value) {
            const onProgress=new Channel<FaceFolderProgress>();
            onProgress.onmessage=value => {
                if (requestId.value!==id) return;
                progress.value=value;
                status.value=value.phase==='discovering' ? 'Đang tìm ảnh trong thư viện' : value.phase==='loading_models' ? 'Đang chuẩn bị công cụ tìm mặt' : 'Đang tìm và phân tích từng khuôn mặt trong thư viện';
            };
            const scanned=await invoke<FaceFolderResult>('scan_face_library',{requestId:id,directory:directory.value.trim(),config:{...config},onProgress});
            if (disposed || requestId.value !== id) return;
            library.value=scanned; directory.value=scanned.directory;
            // New scan replaces generated previews: never retain references to the old snapshot.
            result.value=null; page.value=1;
        }
        if (cancelling.value) { notice.value='Đã dừng tìm kiếm. Lần quét thư viện vừa hoàn tất được giữ để dùng lại.'; return; }
        progress.value=null; status.value='Đang so sánh mặt mẫu với các khuôn mặt trong thư viện';
        const value=await invoke<FaceSearchResult>('search_face_library',{requestId:id,scanId:library.value!.scan_id,query:{processing_id:reference.value.id,face_ids:[...selection.value]},threshold:threshold.value,excludeQueryImage:excludeQuery.value});
        if (disposed || requestId.value !== id) return;
        if (!cancelling.value) { result.value=value; page.value=1; }
        else notice.value='Đã hủy tìm kiếm.';
    } catch (e) { if (!disposed && requestId.value === id) { if (cancelling.value) notice.value='Đã hủy. Lần quét thư viện thành công trước vẫn được giữ.'; else error.value=String(e); } }
    finally { end(id); }
}
async function cancel() {
    if (!requestId.value) return;
    cancelling.value=true;
    try { await invoke('cancel_face_operation',{requestId:requestId.value}); } catch (e) { error.value=String(e); }
}
</script>

<template>
    <section :class="['face-search', { 'search-embedded': embedded }]" aria-label="Tìm nhân vật trong thư viện">
        <div class="face-search-setup">
            <article v-if="!embedded || reference" class="panel face-image-panel face-query-selection">
                <template v-if="!embedded">
                <div class="face-panel-heading"><h2>1. Chọn ảnh mẫu có nhân vật cần tìm</h2><button class="button secondary" :disabled="busy || loading" @click="pickQuery"><AppIcon name="image" />Chọn ảnh mẫu</button></div>
                <label for="face-search-query" class="field-note">Hoặc dán đường dẫn ảnh mẫu</label>
                <input id="face-search-query" v-model="queryPath" class="face-search-path" :disabled="busy || loading" placeholder="Đường dẫn ảnh mẫu" />
                <button class="button secondary" :disabled="busy || loading || !queryPath.trim() || !configValid" @click="detectReference">{{ reference ? 'Tìm lại mặt trong ảnh mẫu' : 'Tìm mặt trong ảnh mẫu' }}</button>
                </template>
                <h2 v-if="embedded">Khuôn mặt trong ảnh mẫu</h2>
                <FacePreview v-if="reference && !embedded" :result="reference" :selected="selection" :boxes="true" :landmarks="false" :confidence="false" :indexes="true" @select="toggleFace" />
                <p v-if="referencePending" class="pending-note field-note">{{ embedded ? 'Thiết lập tìm mặt đã đổi. Bấm Tìm kiếm để phân tích lại ảnh mẫu.' : 'Ảnh mẫu hoặc cách tìm mặt đã đổi. Nhấn Tìm lại mặt trong ảnh mẫu trước khi tìm trong thư viện.' }}</p>
                <p class="field-note">Bấm một hoặc nhiều mặt để chọn nhân vật. <strong>Không chọn mặt nào = tìm tất cả nhân vật trong ảnh mẫu.</strong> Ảnh kết quả chỉ cần chứa ít nhất một nhân vật phù hợp.</p>
                <p v-if="reference" class="field-note">{{ selection.length ? `Đang chọn ${selection.length} mặt` : `Đang dùng tất cả ${validFaces.length} mặt hợp lệ` }} <button v-if="selection.length" class="text-button" :disabled="busy" @click="selection=[]">Dùng tất cả nhân vật</button></p>
                <div class="face-cards face-search-query-faces"><button v-for="face in validFaces" :key="face.id" :class="['face-card', {chosen:selection.includes(face.id)}]" :aria-label="`Mặt #${face.index}`" :aria-pressed="selection.includes(face.id)" :disabled="busy" @click="toggleFace(face.id)"><img v-if="face.thumbnail_path" :src="convertFileSrc(face.thumbnail_path)" :alt="`Mặt mẫu ${face.index}`" /><strong>Mặt #{{ face.index }} {{ selection.includes(face.id) ? '✓' : '' }}</strong></button></div>
                <p v-for="face in reference?.faces.filter(f=>f.error) || []" :key="face.id" class="field-note">Mặt #{{ face.index }} không dùng được: {{ face.error }}</p>
            </article>
            <article class="panel face-image-panel face-search-controls">
                <details class="search-settings" :open="!embedded">
                <summary v-if="embedded"><AppIcon name="face" :size="16" /> Tùy chọn tìm kiếm <span>Khuôn mặt</span></summary>
                <template v-if="!embedded">
                <h2>2. Chọn thư viện và tìm ảnh</h2>
                <label for="face-search-directory" class="field-note">Thư mục ảnh — bao gồm thư mục con</label>
                <input id="face-search-directory" v-model="directory" class="face-search-path" :disabled="busy || loading || !!props.sharedDirectory" placeholder="Chọn thư viện ảnh dùng chung ở phía trên" />
                <div v-if="!props.sharedDirectory" class="face-actions"><button class="button secondary" :disabled="busy || loading" @click="pickDirectory"><AppIcon name="folder" />Chọn thư viện</button></div>
                </template>
                <div class="threshold-value"><label for="face-search-threshold">Mức giống nhau tối thiểu</label><output>{{ threshold.toFixed(3) }}</output></div>
                <input id="face-search-threshold" v-model.number="threshold" type="range" min="0" max="1" step="0.001" :disabled="busy" aria-describedby="face-search-threshold-help" />
                <div class="range-labels"><span>Thấp: tìm rộng hơn</span><span>Cao: phải giống hơn</span></div>
                <p id="face-search-threshold-help" class="field-note">Giảm để lấy thêm ảnh; tăng nếu lẫn nhân vật khác. Mức 0.50 là điểm bắt đầu để thử. Đây là điểm so sánh, không phải tỷ lệ phần trăm.</p>
                <label class="face-search-check"><input v-model="excludeQuery" type="checkbox" :disabled="busy" /> Bỏ ảnh mẫu và các bản sao y hệt khỏi kết quả</label>
                <details class="face-advanced"><summary>Khi tìm thiếu hoặc nhầm khuôn mặt</summary>
                    <label>Mức lọc khi tìm khuôn mặt<input v-model.number="config.threshold" type="number" min="0.3" max="0.95" step="0.01" :disabled="busy" /></label>
                    <p class="field-note">Giảm để tìm thêm mặt nhưng dễ nhận nhầm nền; tăng để lọc kỹ hơn nhưng có thể bỏ sót mặt. Khác với mức giống nhau: thay đổi này cần tìm lại mặt mẫu và quét lại thư viện.</p>
                    <label><input v-model="config.multiscale" type="checkbox" :disabled="busy" /> Tìm mặt ở nhiều kích thước ảnh</label>
                    <label>Kích thước ảnh dùng để tìm mặt<select v-model.number="config.max_side" :disabled="busy"><option v-for="size in [320,640,1280,1920,2560,4096]" :key="size" :value="size">Cạnh dài {{ size }} px</option></select></label>
                    <p class="field-note">Tìm ở nhiều kích thước có thể giúp tìm thêm mặt nhỏ, nhưng mất thời gian hơn.</p>
                </details>
                <button v-if="embedded && library && !libraryPending" class="button secondary" :disabled="!canSearch" @click="search(true)">Quét lại thư viện và tìm</button>
                <p class="field-note">Tối đa 500 ảnh / 2.000 mặt. Sau khi thêm, sửa hoặc xóa ảnh, hãy cập nhật thư viện.</p>
                </details>
                <button v-if="embedded" class="button primary" :disabled="!canSubmit" @click="submitSearch"><span v-if="busy" class="spinner" /><AppIcon v-else name="search" />{{ busy ? 'Đang tìm…' : 'Tìm kiếm' }}</button>
                <div v-else class="face-actions"><button class="button primary" :disabled="!canSearch" @click="search()"><AppIcon name="search" />{{ libraryPending ? 'Quét thư viện và tìm nhân vật' : 'Tìm ảnh với các mặt đã chọn' }}</button><button v-if="library && !libraryPending" class="button secondary" :disabled="!canSearch" @click="search(true)">Quét lại thư viện và tìm</button></div>
            </article>
        </div>
        <p v-if="error" class="error-banner" role="alert">{{ error }}</p><p v-if="notice" class="notice-banner" role="status">{{ notice }}</p>
        <div v-if="busy" class="panel face-folder-progress" role="status"><div class="face-panel-heading"><strong>{{ cancelling ? 'Đang dừng sau bước xử lý hiện tại…' : status }}</strong><button class="button secondary" :disabled="cancelling" @click="cancel">Hủy</button></div><progress v-if="progress?.total" :value="progress.processed" :max="progress.total" aria-label="Tiến độ quét thư viện" /><progress v-else aria-label="Đang xử lý" /><p v-if="progress" class="field-note">{{ progress.processed }} / {{ progress.total }} ảnh · {{ progress.faces }} mặt hợp lệ · {{ progress.failed }} ảnh lỗi</p></div>
        <p v-if="library && !embedded" class="field-note">Thư viện đã quét: {{ library.directory }} · {{ library.processed_images }}/{{ library.total_images }} ảnh đã xử lý · {{ library.faces.length }} mặt · {{ library.no_face_images.length }} ảnh không có mặt · {{ library.failed_images }} ảnh lỗi / {{ library.failed_faces }} mặt lỗi.</p>
        <div v-if="embedded && !busy && !result && !reference" class="search-empty-results panel">
            <span class="search-empty-icon"><AppIcon name="face" :size="32" /></span><p class="eyebrow">TÌM THEO KHUÔN MẶT</p>
            <h2>{{ !queryPath ? 'Chưa chọn ảnh mẫu' : !directory ? 'Chưa chọn thư viện' : 'Chưa phân tích khuôn mặt' }}</h2>
            <p>{{ !queryPath ? 'Chọn một ảnh mẫu có khuôn mặt.' : !directory ? 'Chọn thư mục chứa ảnh để tìm kiếm.' : 'Bấm Tìm kiếm để phân tích ảnh mẫu. Nếu có nhiều mặt, chọn mặt rồi bấm Tìm kiếm lần nữa.' }}</p>
            <div class="search-empty-steps"><span>01 · Chọn ảnh</span><span>02 · Chọn chế độ</span><span>03 · Tìm kiếm</span></div>
        </div>
        <p v-if="resultPending" class="pending-note">Thiết lập mới chưa áp dụng. Kết quả bên dưới thuộc lần tìm trước; nhấn tìm để cập nhật.</p>
        <section v-if="result" aria-label="Kết quả tìm nhân vật">
            <div class="face-panel-heading"><h2>{{ result.images.length }} ảnh phù hợp</h2><span class="badge">So sánh {{ result.query_face_ids.length }} mặt mẫu với {{ result.compared_faces }} mặt · {{ (result.elapsed_ms/1000).toFixed(2) }} giây</span></div>
            <p class="field-note">Mức giống nhau đã dùng: {{ result.threshold.toFixed(3) }}. Ảnh giống nhất đứng trước; điểm của ảnh là điểm cao nhất giữa các mặt phù hợp. Mỗi ảnh xuất hiện một lần, dù chứa nhiều nhân vật phù hợp.</p>
            <div v-if="!result.images.length" class="panel face-empty"><AppIcon name="search" :size="36" /><h2>Chưa tìm thấy ảnh phù hợp</h2><p>Thử giảm mức giống nhau, dùng tất cả mặt mẫu hoặc chọn ảnh mẫu rõ hơn. Nếu thư viện bị bỏ sót mặt, giảm mức lọc tìm mặt rồi quét lại.</p></div>
            <div class="face-search-results"><article v-for="item in images" :key="item.source_path" class="panel face-search-result"><button class="face-search-open" @click="selectedImage=item"><img :src="convertFileSrc(item.preview_path)" :alt="fileName(item.source_path)" loading="lazy" /><strong :title="item.source_path">{{ fileName(item.source_path) }}</strong><span>Điểm giống nhau {{ item.score.toFixed(3) }} · {{ item.hits.length }} mặt phù hợp</span></button><p class="field-note">Giống mặt mẫu #{{ queryLabel(item.hits[0]!.query_face_id) }} nhất · Bấm để xem ảnh</p></article></div>
            <div v-if="result.images.length" class="face-folder-pagination"><button class="button secondary" :disabled="page<=1" @click="page--">Trang trước</button><span>Trang {{ page }} / {{ pages }}</span><button class="button secondary" :disabled="page>=pages" @click="page++">Trang sau</button></div>
        </section>
        <details v-if="library?.issues.length" class="panel face-folder-issues"><summary>{{ library.issues.length }} lưu ý khi quét thư viện</summary><p v-for="(issue,i) in library.issues" :key="i" class="selected-path">{{ issue.path }}<br />{{ issue.message }}</p></details>
        <dialog v-if="selectedImage" ref="dialog" class="face-folder-modal" aria-label="Xem ảnh kết quả" @click.self="selectedImage=null" @cancel.prevent="selectedImage=null">
            <section class="panel">
                <div class="face-panel-heading"><h2>{{ fileName(selectedImage.source_path) }}</h2><button class="button secondary" autofocus @click="selectedImage=null">Đóng</button></div>
                <label class="face-search-check"><input v-model="showMatches" type="checkbox" /> Hiện vị trí khuôn mặt phù hợp</label>
                <img v-if="!showMatches" class="face-search-source-image" :src="convertFileSrc(selectedImage.preview_path)" :alt="fileName(selectedImage.source_path)" />
                <template v-else>
                    <svg class="face-folder-source-preview" :viewBox="`0 0 ${selectedImage.width} ${selectedImage.height}`" preserveAspectRatio="xMidYMid meet"><image :href="convertFileSrc(selectedImage.preview_path)" :width="selectedImage.width" :height="selectedImage.height" preserveAspectRatio="xMidYMid meet" /><rect v-for="hit in selectedImage.hits" :key="hit.face.id" :x="hit.face.bbox[0]" :y="hit.face.bbox[1]" :width="hit.face.bbox[2]" :height="hit.face.bbox[3]" fill="none" stroke="#8ce0c5" stroke-width="3" vector-effect="non-scaling-stroke" /></svg>
                    <div class="face-folder-members"><div v-for="hit in selectedImage.hits" :key="hit.face.id" class="face-folder-member"><img class="face-search-hit" :src="convertFileSrc(hit.face.thumbnail_path)" :alt="`Mặt ${hit.face.face_index}`" /><p class="field-note">Mặt #{{ hit.face.face_index }} · giống mặt mẫu #{{ queryLabel(hit.query_face_id) }} nhất<br />Điểm giống nhau {{ hit.score.toFixed(3) }}</p></div></div>
                </template>
                <p class="selected-path">{{ selectedImage.source_path }}</p><p class="field-note">Đang xem ảnh lưu tại lần quét. Bật hiển thị vị trí khuôn mặt nếu muốn kiểm tra kết quả so sánh.</p>
            </section>
        </dialog>
    </section>
</template>
