<script setup lang="ts">
import { computed, nextTick, onMounted, reactive, ref, watch } from 'vue';
import { Channel, convertFileSrc, invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import AppIcon from './AppIcon.vue';
import FaceSimilarityControl from './FaceSimilarityControl.vue';
import { defaultFaceConfig, fileName, type FaceFolderResult, type FaceFolderProgress, type FolderFace } from '../faces';

const props = defineProps<{ sharedDirectory?: string }>();
const emit = defineEmits<{ 'busy-change': [value: boolean] }>();
const directory = ref(props.sharedDirectory || '');
const config = reactive(defaultFaceConfig());
const threshold = ref(0.5);
const result = ref<FaceFolderResult | null>(null);
const busy = ref(false);
const loading = ref(true);
const requestId = ref('');
const cancelling = ref(false);
const error = ref('');
const notice = ref('');
const progress = ref<FaceFolderProgress>({ phase: '', processed: 0, total: 0, faces: 0, failed: 0, current_path: null });
const showUnmatched = ref(false);
const view = ref('face');
const query = ref('');
const page = ref(1);
const expanded = ref<number[]>([]);
const selected = ref<FolderFace | null>(null);
const previewDialog = ref<HTMLDialogElement>();
watch(selected, async value => { if (value) { await nextTick(); if (previewDialog.value && !previewDialog.value.open) previewDialog.value.showModal(); } });
const faces = computed(() => new Map(result.value?.faces.map(f => [f.id,f]) || []));
const multiImageGroups = computed(() => result.value?.groups.filter(g => g.source_images >= 2) || []);
const groupedImages = computed(() => new Set(multiImageGroups.value.flatMap(g => g.face_ids.map(id => faces.value.get(id)!.source_path))).size);
const unmatchedFaces = computed(() => result.value?.groups.filter(g => g.source_images < 2).reduce((n,g) => n+g.face_ids.length, 0) || 0);
const filteredGroups = computed(() => (result.value?.groups || []).filter(g => (showUnmatched.value || g.source_images >= 2) && (!query.value.trim() || g.face_ids.some(id => faces.value.get(id)!.source_path.toLocaleLowerCase().includes(query.value.trim().toLocaleLowerCase())))));
const pages = computed(() => Math.max(1, Math.ceil(filteredGroups.value.length / 20)));
const pageGroups = computed(() => filteredGroups.value.slice((page.value-1)*20, page.value*20));
const excluded = computed(() => result.value?.excluded_ids.map(id => faces.value.get(id)!).filter(Boolean) || []);
const configValid = computed(() => Number.isFinite(config.threshold) && config.threshold >= .3 && config.threshold <= .95 && Number.isInteger(config.max_side) && config.max_side >= 32 && config.max_side <= 4096 && [config.local_nms,config.global_nms].every(n => Number.isFinite(n) && n >= 0 && n <= 1));
const thresholdValid = computed(() => Number.isFinite(threshold.value) && threshold.value >= 0 && threshold.value <= 1);
const pendingGrouping = computed(() => !!result.value && threshold.value !== result.value.threshold);
const pendingDetection = computed(() => !!result.value && JSON.stringify(config) !== JSON.stringify(result.value.config));
const phaseLabel = computed(() => ({ discovering: 'Đang tìm ảnh trong thư mục', loading_models: 'Đang chuẩn bị công cụ tìm và so sánh khuôn mặt', processing: 'Đang tìm và so sánh khuôn mặt', similarity: 'Đang tính mức giống nhau giữa các khuôn mặt', grouping: 'Đang nhóm khuôn mặt' }[progress.value.phase] || 'Đang chuẩn bị'));
watch(busy, value => emit('busy-change', value), { flush: 'sync' });
watch([showUnmatched,query], () => { page.value=1; });
function apply(value: FaceFolderResult) { result.value=value; selected.value=null; page.value=1; expanded.value=[]; }
onMounted(async () => {
    try {
        const current = await invoke<FaceFolderResult | null>('face_folder_snapshot');
        if (current) { apply(current); directory.value=current.directory; Object.assign(config,current.config); threshold.value=current.threshold; }
    } catch (e) { error.value=String(e); }
    finally { loading.value=false; }
});
async function pickDirectory() {
    if (busy.value) return;
    try { const path = await open({ directory: true, multiple: false }); if (typeof path === 'string') directory.value=path; }
    catch (e) { error.value=String(e); }
}
function begin(phase: string) {
    busy.value=true; cancelling.value=false; error.value=''; notice.value='';
    requestId.value=crypto.randomUUID();
    progress.value={ phase,processed:0,total:0,faces:0,failed:0,current_path:null };
    return requestId.value;
}
function end(id: string) { if (requestId.value === id) { requestId.value=''; busy.value=false; cancelling.value=false; } }
async function scan() {
    if (busy.value || loading.value || !directory.value.trim() || !configValid.value || !thresholdValid.value) return;
    const id=begin('discovering');
    const onProgress=new Channel<FaceFolderProgress>();
    onProgress.onmessage=value => { if (requestId.value===id) progress.value=value; };
    try {
        const value=await invoke<FaceFolderResult>('scan_face_folder',{ requestId:id,directory:directory.value.trim(),config:{...config},threshold:threshold.value,onProgress });
        if (requestId.value!==id) return;
        apply(value); directory.value=value.directory;
        if (cancelling.value) notice.value='Lượt quét đã hoàn tất trước khi nhận yêu cầu hủy; kết quả đã được giữ.';
    } catch (e) {
        if (cancelling.value) notice.value='Đã hủy. Kết quả của lần quét thành công trước vẫn được giữ.';
        else error.value=String(e);
    } finally { end(id); }
}
async function regroup(excludedIds = result.value?.excluded_ids || []) {
    if (busy.value || !result.value || !thresholdValid.value) return;
    const scanId=result.value.scan_id;
    const id=begin('grouping');
    try {
        const value=await invoke<FaceFolderResult>('regroup_face_folder',{ requestId:id,scanId,threshold:threshold.value,excludedIds });
        if (requestId.value===id) { apply(value); notice.value='Đã nhóm lại từ kết quả so sánh đã lưu, không cần quét lại ảnh.'; }
    } catch (e) { if (cancelling.value) notice.value='Đã hủy nhóm lại. Kết quả trước vẫn được giữ.'; else error.value=String(e); }
    finally { end(id); }
}
function exclude(id: string, restore=false) {
    const current=result.value?.excluded_ids || [];
    void regroup(restore ? current.filter(v => v!==id) : [...new Set([...current,id])]);
}
async function cancel() {
    if (!requestId.value) return;
    cancelling.value=true;
    try { await invoke('cancel_face_operation',{ requestId:requestId.value }); }
    catch (e) { error.value=String(e); }
}
function toggleGroup(id: number) { expanded.value=expanded.value.includes(id) ? expanded.value.filter(v => v!==id) : [...expanded.value,id]; }
function members(ids: string[], groupId: number) { return (expanded.value.includes(groupId) ? ids : ids.slice(0,12)).map(id => faces.value.get(id)!); }
</script>

<template>
    <section class="face-folder" aria-label="Nhóm khuôn mặt trong thư mục">
        <div class="panel face-folder-source">
            <div class="face-task-intro"><h2>Gom những khuôn mặt giống nhau để xem cùng nhau</h2><p>Ứng dụng gợi ý nhóm để bạn kiểm tra. Ảnh có nhiều người có thể xuất hiện trong nhiều nhóm; ảnh gốc được giữ nguyên.</p></div>
            <h2><span class="face-step-number">1</span> Chọn thư mục ảnh</h2>
            <label for="face-folder-path" class="field-note">Thư mục ảnh</label>
            <div class="face-folder-path"><input id="face-folder-path" v-model="directory" type="text" placeholder="Chọn thư viện ảnh dùng chung ở phía trên" :disabled="busy || loading || !!props.sharedDirectory" /><button v-if="!props.sharedDirectory" class="button secondary" :disabled="busy || loading" @click="pickDirectory"><AppIcon name="folder" />Chọn thư mục</button></div>
            <p v-if="props.sharedDirectory" class="field-note">Bao gồm thư mục con. Đổi thư mục tại thanh thư viện phía trên.</p>
            <h2><span class="face-step-number">2</span> {{ result ? 'Điều chỉnh nhóm nếu cần' : 'Bắt đầu nhóm ảnh' }}</h2>
            <div class="face-folder-controls">
                <FaceSimilarityControl id="face-folder-threshold" v-model="threshold" label="Gom rộng hay tách nhóm kỹ hơn?" help="Kéo sang trái nếu một người bị chia thành nhiều nhóm; sang phải nếu một nhóm lẫn nhiều người." :disabled="busy" />
                <div class="face-actions"><button :class="['button', result && !pendingDetection ? 'secondary' : 'primary']" :disabled="busy || loading || !directory.trim() || !configValid || !thresholdValid" @click="scan"><AppIcon name="search" />{{ result ? 'Tìm lại mặt và nhóm ảnh' : 'Nhóm ảnh' }}</button><button v-if="result" :class="['button', pendingDetection ? 'secondary' : 'primary']" :disabled="busy || !thresholdValid" @click="regroup()"><AppIcon name="refresh" />Cập nhật cách nhóm</button></div>
            </div>
            <p v-if="!directory.trim()" class="field-note" role="status">Chọn thư mục ảnh trước khi bắt đầu.</p>
            <p v-if="pendingGrouping" class="pending-note field-note">Mức mới chưa áp dụng. Nhấn Cập nhật cách nhóm để chia lại nhóm từ các mặt đã tìm thấy.</p>
            <p v-if="pendingDetection" class="pending-note field-note">Cách tìm mặt đã đổi. Nhấn Tìm lại mặt và nhóm ảnh để áp dụng.</p>
            <details class="face-advanced">
                <summary>Khi tìm thiếu hoặc nhầm khuôn mặt</summary>
                <label>Mức lọc khi tìm khuôn mặt<input v-model.number="config.threshold" type="number" min="0.3" max="0.95" step="0.01" :disabled="busy" aria-describedby="face-folder-detection-help" /></label>
                <p id="face-folder-detection-help" class="field-note">Giảm để tìm thêm mặt, nhưng có thể nhận nhầm đồ vật hoặc nền. Tăng để lọc kỹ hơn, nhưng có thể bỏ sót mặt. Thiết lập này quyết định vùng nào được xem là khuôn mặt, không quyết định hai mặt có giống nhau.</p>
                <details class="face-advanced"><summary>Tùy chọn nâng cao — thường có thể giữ mặc định</summary>
                    <div class="face-folder-detection"><label><input v-model="config.multiscale" type="checkbox" :disabled="busy" /> Tìm mặt ở nhiều kích thước ảnh</label><label>Kích thước ảnh dùng để tìm mặt<select v-model.number="config.max_side" :disabled="busy"><option v-for="size in [320,640,1280,1920,2560,4096]" :key="size" :value="size">Cạnh dài {{ size }} px</option></select></label><label>Lọc khung trùng ở từng kích thước<input v-model.number="config.local_nms" type="number" min="0" max="1" step="0.05" :disabled="busy" /></label><label>Lọc khung trùng khi gộp kết quả<input v-model.number="config.global_nms" type="number" min="0" max="1" step="0.05" :disabled="busy || !config.multiscale" /></label></div>
                    <p class="field-note">Tìm ở nhiều kích thước có thể giúp tìm thêm mặt nhưng mất thời gian hơn. Lọc khung trùng tránh đánh dấu một mặt nhiều lần; mặc định 0.30.</p>
                </details>
                <p class="field-note">Sau khi đổi cách tìm mặt, nhấn Tìm lại mặt và nhóm ảnh để áp dụng. Nút Cập nhật cách nhóm chỉ chia lại nhóm từ những mặt đã tìm thấy.</p>
                <p v-if="pendingDetection" class="pending-note field-note">Cách tìm mặt đã đổi và chưa được áp dụng; cần quét lại thư mục.</p>
            </details>
            <details class="face-advanced"><summary>Giới hạn xử lý</summary><p class="field-note">Tối đa 500 ảnh / 2.000 khuôn mặt mỗi lượt; mỗi ảnh tối đa 40 triệu điểm ảnh, 128 MB.</p></details>
        </div>

        <p v-if="error" class="error-banner" role="alert">{{ error }}</p><p v-if="notice" class="notice-banner" role="status">{{ notice }}</p>
        <div v-if="busy" class="panel face-folder-progress" role="status"><div class="face-panel-heading"><strong>{{ cancelling ? 'Đang dừng sau bước xử lý hiện tại…' : phaseLabel }}</strong><button class="button secondary" :disabled="cancelling" @click="cancel">Hủy</button></div><progress v-if="progress.total" :value="progress.processed" :max="progress.total" :aria-label="phaseLabel" /><progress v-else :aria-label="phaseLabel" /><p class="field-note">{{ progress.processed }} / {{ progress.total }} {{ progress.phase === 'similarity' || progress.phase === 'grouping' ? 'khuôn mặt' : 'ảnh' }} · {{ progress.faces }} mặt hợp lệ · {{ progress.failed }} ảnh lỗi</p><p v-if="progress.current_path" class="selected-path">{{ fileName(progress.current_path) }}</p></div>

        <template v-if="result">
            <h2><span class="face-step-number">3</span> Xem và kiểm tra các nhóm</h2>
            <p class="selected-path">Kết quả của: {{ result.directory }}</p>
            <div class="face-folder-stats"><div class="panel"><strong>{{ result.processed_images }} / {{ result.total_images }}</strong><span>ảnh đã xử lý</span></div><div class="panel"><strong>{{ result.faces.length }}</strong><span>khuôn mặt đã phân tích</span></div><div class="panel"><strong>{{ multiImageGroups.length }}</strong><span>nhóm từ nhiều ảnh</span></div><div class="panel"><strong>{{ groupedImages }}</strong><span>ảnh nằm trong các nhóm</span></div></div>
            <p class="field-note">Quét {{ (result.scan_elapsed_ms / 1000).toFixed(2) }} giây · Nhóm lần gần nhất {{ (result.grouping_elapsed_ms / 1000).toFixed(2) }} giây · {{ result.no_face_images.length }} ảnh không có mặt · {{ unmatchedFaces }} mặt chưa có nhóm từ ảnh khác · {{ result.failed_images }} ảnh lỗi / {{ result.failed_faces }} mặt lỗi.</p>
            <p class="field-note">Các mặt trong cùng nhóm đều đạt mức giống nhau bạn đã chọn. Nhóm có thể nhầm; bạn có thể loại mặt không phù hợp hoặc đổi mức nhóm.</p>
            <div class="face-folder-filter"><label><input v-model="showUnmatched" type="checkbox" /> Hiện cả mặt chưa có nhóm từ ảnh khác</label><input v-model="query" type="search" placeholder="Lọc theo tên ảnh hoặc đường dẫn" aria-label="Lọc nhóm theo tên ảnh" /><select v-model="view" aria-label="Kiểu ảnh trong nhóm"><option value="face">Xem khuôn mặt</option><option value="source">Xem ảnh nguồn</option></select></div>
            <div v-if="!filteredGroups.length" class="panel face-empty"><AppIcon name="face" :size="40" /><h2>{{ !result.total_images ? 'Thư mục không có ảnh được hỗ trợ' : !result.faces.length ? 'Chưa có khuôn mặt hợp lệ để nhóm' : 'Chưa có nhóm phù hợp' }}</h2><p>{{ result.faces.length ? 'Thử giảm mức giống nhau để vào cùng nhóm, bật hiển thị mặt chưa có nhóm hoặc bỏ bộ lọc tên ảnh.' : 'Kiểm tra ảnh nguồn, giảm mức lọc khi tìm khuôn mặt hoặc xem các thông báo lỗi bên dưới.' }}</p></div>
            <article v-for="group in pageGroups" :key="`${result.scan_id}-${group.id}`" class="panel face-folder-group">
                <div class="face-panel-heading"><div class="face-group-title"><img :src="convertFileSrc(faces.get(group.representative_id)!.thumbnail_path)" alt="Khuôn mặt đại diện nhóm" /><div><h2>Nhóm {{ group.id }} <span class="badge">{{ group.source_images }} ảnh · {{ group.face_ids.length }} mặt</span></h2><p class="field-note">{{ group.minimum_similarity === null ? 'Một mặt, chưa có cặp để so sánh' : `Điểm giống nhau: thấp nhất ${group.minimum_similarity.toFixed(3)} · Trung bình ${group.average_similarity!.toFixed(3)}` }}</p></div></div><span v-if="group.source_images < 2" class="badge">Chưa có ảnh khác tương đồng</span></div>
                <div class="face-folder-members"><article v-for="member in members(group.face_ids,group.id)" :key="member.id" class="face-folder-member"><button class="face-folder-thumbnail" @click="selected=member"><img :src="convertFileSrc(view === 'source' ? member.preview_path : member.thumbnail_path)" :alt="`${fileName(member.source_path)} — mặt ${member.face_index}`" loading="lazy" /><strong :title="member.source_path">{{ fileName(member.source_path) }}</strong><span>Mặt #{{ member.face_index }}</span></button><button class="text-button" :disabled="busy" @click="exclude(member.id)">Loại mặt này khỏi nhóm</button></article></div>
                <button v-if="group.face_ids.length > 12" class="button secondary" @click="toggleGroup(group.id)">{{ expanded.includes(group.id) ? 'Thu gọn' : `Xem đủ ${group.face_ids.length} khuôn mặt` }}</button>
            </article>
            <div v-if="filteredGroups.length" class="face-folder-pagination"><button class="button secondary" :disabled="page <= 1" @click="page--">Trang trước</button><span>Trang {{ page }} / {{ pages }} · {{ filteredGroups.length }} nhóm</span><button class="button secondary" :disabled="page >= pages" @click="page++">Trang sau</button></div>
            <details v-if="excluded.length" class="panel face-folder-issues"><summary>{{ excluded.length }} khuôn mặt đã loại — có thể khôi phục</summary><div class="face-folder-members"><article v-for="member in excluded" :key="member.id" class="face-folder-member"><button class="face-folder-thumbnail" @click="selected=member"><img :src="convertFileSrc(member.thumbnail_path)" alt="Khuôn mặt đã loại" loading="lazy" /><strong>{{ fileName(member.source_path) }}</strong><span>Mặt #{{ member.face_index }}</span></button><button class="text-button" :disabled="busy" @click="exclude(member.id,true)">Khôi phục và nhóm lại</button></article></div></details>
            <details v-if="result.no_face_images.length" class="panel face-folder-issues"><summary>{{ result.no_face_images.length }} ảnh không phát hiện khuôn mặt</summary><p v-for="path in result.no_face_images" :key="path" class="selected-path">{{ path }}</p></details>
            <details v-if="result.issues.length" class="panel face-folder-issues"><summary>{{ result.issues.length }} lưu ý khi quét</summary><p v-for="(issue,i) in result.issues" :key="i" class="selected-path"><strong>{{ issue.path }}</strong><br />{{ issue.message }}</p></details>
            <p class="field-note">Các nhóm được giữ trong lần mở ứng dụng này. Sau khi thêm, sửa hoặc xóa ảnh ngoài ứng dụng, cập nhật thư viện chung phía trên rồi nhóm lại.</p>
        </template>
        <div v-else-if="!busy && !loading" class="face-empty face-folder-empty"><AppIcon name="folder" :size="32" /><h2>Các nhóm sẽ xuất hiện ở đây</h2><p>Chọn thư mục rồi nhấn Nhóm ảnh. Bạn có thể xem từng ảnh và loại mặt bị ghép nhầm.</p></div>

        <dialog v-if="selected" ref="previewDialog" class="face-folder-modal" aria-label="Ảnh nguồn của khuôn mặt" @click.self="selected=null" @cancel.prevent="selected=null"><section class="panel"><div class="face-panel-heading"><h2>{{ fileName(selected.source_path) }} · Mặt #{{ selected.face_index }}</h2><button class="button secondary" autofocus @click="selected=null">Đóng</button></div><svg class="face-folder-source-preview" :viewBox="`0 0 ${selected.width} ${selected.height}`"><image :href="convertFileSrc(selected.preview_path)" :width="selected.width" :height="selected.height" /><rect :x="selected.bbox[0]" :y="selected.bbox[1]" :width="selected.bbox[2]" :height="selected.bbox[3]" fill="none" stroke="#8ce0c5" stroke-width="3" vector-effect="non-scaling-stroke" /></svg><div class="face-folder-detail"><img :src="convertFileSrc(selected.thumbnail_path)" alt="Ảnh cắt khuôn mặt" /><img :src="convertFileSrc(selected.aligned_path)" alt="Khuôn mặt căn chỉnh" /><p class="field-note">{{ selected.width }} × {{ selected.height }} px · Điểm xác định là khuôn mặt: {{ selected.confidence.toFixed(4) }} (YuNet)<br />Điểm này chỉ cho biết vùng ảnh được nhận là khuôn mặt, không đo mức giống với mặt khác.<br />Ảnh nguồn xem trước của lần quét; ảnh gốc được giữ nguyên.</p></div><p class="selected-path">{{ selected.source_path }}</p></section></dialog>
    </section>
</template>
