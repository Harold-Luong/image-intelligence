<script setup lang="ts">
import { computed, onMounted, onUnmounted, reactive, ref, watch } from 'vue';
import { Channel, convertFileSrc, invoke } from '@tauri-apps/api/core';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { open } from '@tauri-apps/plugin-dialog';
import AppIcon from './AppIcon.vue';
import FacePreview from './FacePreview.vue';
import FaceCards from './FaceCards.vue';
import FaceFolderGroups from './FaceFolderGroups.vue';
import FaceLibrarySearch from './FaceLibrarySearch.vue';
import FaceCacheStatus from './FaceCacheStatus.vue';
import FaceSimilarityControl from './FaceSimilarityControl.vue';
import { defaultFaceConfig, fileName, type FaceResult, type ProcessedFace, type FaceComparison, type FacePair } from '../faces';
import '../faces.css';

const props = defineProps<{ active: boolean; sharedDirectory?: string }>();
const emit = defineEmits<{ 'busy-change': [value: boolean] }>();
type Slot = 'detect' | 'a' | 'b';
const tabs = [
    { id: 'search', label: 'Tìm ảnh của một người', icon: 'search', hint: 'Dùng một ảnh mẫu để tìm trong thư viện' },
    { id: 'compare', label: 'So sánh hai ảnh', icon: 'compare', hint: 'Xem các khuôn mặt giống nhau đến đâu' },
    { id: 'folder', label: 'Nhóm ảnh theo người', icon: 'folder', hint: 'Gợi ý nhóm từ các khuôn mặt giống nhau' },
    { id: 'detect', label: 'Xem mặt trong ảnh', icon: 'face', hint: 'Tìm và xem từng khuôn mặt trong một ảnh' },
    { id: 'gallery', label: 'Ảnh đã phân tích', icon: 'clock', hint: 'Dùng lại ảnh vừa xem hoặc so sánh' },
] as const;
const tab = ref<'search' | 'detect' | 'compare' | 'gallery' | 'folder'>('search');
const root = ref<HTMLElement>();
const busy = ref(false);
const folderBusy = ref(false);
const searchBusy = ref(false);
const progress = ref('');
const error = ref('');
const notice = ref('');
const requestId = ref('');
const cancelled = ref(false);
const config = reactive(defaultFaceConfig());
const threshold = ref(0.363);
const paths = reactive<Record<Slot, string>>({ detect: '', a: '', b: '' });
const resultIds = reactive<Record<Slot, string>>({ detect: '', a: '', b: '' });
const results = ref<Record<string, FaceResult>>({});
const selections = reactive<Record<Slot, string[]>>({ detect: [], a: [], b: [] });
const overlays = reactive({ boxes: true, landmarks: false, confidence: false, indexes: true });
const mode = ref('thumbnail');
const comparisonMode = ref('selected');
const comparison = ref<FaceComparison | null>(null);
const detail = ref<string>('');
const gallerySort = ref('confidence');
const gallerySelection = ref<string[]>([]);
const dragging = ref(false);
function navigateTabs(event: KeyboardEvent) {
    if (busy.value || folderBusy.value || searchBusy.value) return;
    const index = tabs.findIndex(t => t.id === tab.value);
    const next = event.key === 'ArrowRight' ? (index + 1) % tabs.length : event.key === 'ArrowLeft' ? (index + tabs.length - 1) % tabs.length : event.key === 'Home' ? 0 : event.key === 'End' ? tabs.length - 1 : -1;
    if (next < 0) return;
    event.preventDefault(); tab.value = tabs[next]!.id;
    root.value?.querySelector<HTMLButtonElement>(`#face-tab-${tab.value}`)?.focus();
}
const configValid = computed(() => Number.isFinite(config.threshold) && config.threshold >= .3 && config.threshold <= .95 && Number.isInteger(config.max_side) && config.max_side >= 32 && config.max_side <= 4096 && [config.local_nms, config.global_nms].every(v => Number.isFinite(v) && v >= 0 && v <= 1));
const allResults = computed(() => Object.values(results.value).reverse());
const allFaces = computed(() => Object.values(results.value).flatMap(r => r.faces));
const detailFace = computed(() => allFaces.value.find(f => f.id === detail.value));
const candidates = computed(() => comparison.value?.pairs.filter(p => p.score >= threshold.value) || []);
const matrixRows = computed(() => [...new Set(comparison.value?.pairs.map(p => p.a) || [])]);
const matrixCols = computed(() => [...new Set(comparison.value?.pairs.map(p => p.b) || [])]);
const matrixScores = computed(() => new Map(comparison.value?.pairs.map(p => [`${p.a}|${p.b}`, p.score]) || []));
watch(() => busy.value || folderBusy.value || searchBusy.value, value => emit('busy-change', value), { flush: 'sync' });
watch(comparisonMode, () => { comparison.value = null; });
function result(slot: Slot) { return results.value[resultIds[slot]]; }
function face(id: string) { return allFaces.value.find(f => f.id === id); }
function faceLabel(id: string) { return `#${face(id)?.index ?? '?'}`; }
function pending(slot: Slot) { const r = result(slot); return r && JSON.stringify(r.config) !== JSON.stringify(config); }
function sortedFaces(r: FaceResult) { return [...r.faces].sort((a,b) => gallerySort.value === 'confidence' ? b.confidence-a.confidence : a.index-b.index); }
function selectFace(slot: Slot, id: string) {
    if (busy.value) return;
    selections[slot] = [id]; detail.value = id;
    if (slot !== 'detect') comparison.value = null;
}
function selectGallery(id: string) { gallerySelection.value = [id]; detail.value = id; }
function chosenIds(slot: 'a' | 'b') {
    const r = result(slot);
    if (!r) return [];
    const all = comparisonMode.value === 'all' || (comparisonMode.value === 'one-all' && slot === 'b');
    return r.faces.filter(f => !f.excluded && !f.error && (all || selections[slot].includes(f.id))).map(f => f.id);
}
const canCompare = computed(() => chosenIds('a').length > 0 && chosenIds('b').length > 0 && chosenIds('a').length * chosenIds('b').length <= 2500);

async function setPath(slot: Slot, path: string) {
    if (busy.value) return;
    busy.value = true; error.value = ''; notice.value = '';
    try {
        paths[slot] = await invoke<string>('authorize_face_image', { path });
        resultIds[slot] = ''; selections[slot] = []; comparison.value = null;
    } catch (e) { error.value = String(e); }
    finally { busy.value = false; }
}
async function pick(slot: Slot) {
    if (busy.value) return;
    try {
        const path = await open({ directory: false, multiple: false, filters: [{ name: 'Ảnh', extensions: ['jpg','jpeg','png','webp','bmp','tif','tiff'] }] });
        if (typeof path === 'string') await setPath(slot, path);
    } catch (e) { error.value = String(e); }
}
function startRequest() {
    busy.value = true; error.value = ''; notice.value = ''; cancelled.value = false;
    const id = crypto.randomUUID(); requestId.value = id;
    const channel = new Channel<string>();
    channel.onmessage = message => { if (requestId.value === id && !cancelled.value) progress.value = message; };
    return { id, channel };
}
function endRequest(id: string) { if (requestId.value === id) { requestId.value = ''; busy.value = false; progress.value = ''; } }
async function detect(slot: Slot) {
    if (busy.value || !paths[slot] || !configValid.value) return;
    const { id, channel } = startRequest();
    const oldId = resultIds[slot];
    progress.value = 'Đang chuẩn bị phát hiện';
    try {
        const value = await invoke<FaceResult>('process_face_image', { requestId: id, path: paths[slot], config: { ...config }, onProgress: channel });
        if (cancelled.value || requestId.value !== id) {
            await invoke('release_face_processing', { processingId: value.id });
            return;
        }
        results.value[value.id] = value;
        for (const key of ['detect','a','b'] as Slot[]) {
            if (key === slot || (oldId && resultIds[key] === oldId)) {
                resultIds[key] = value.id;
                selections[key] = value.faces.filter(f => !f.excluded).slice(0,1).map(f => f.id);
            }
        }
        comparison.value = null;
        if (oldId && results.value[oldId]) {
            try { await invoke('release_face_processing', { processingId: oldId }); delete results.value[oldId]; }
            catch (e) { notice.value = `Kết quả mới đã sẵn sàng; chưa dọn được kết quả cũ: ${e}`; }
        }
    } catch (e) { if (!cancelled.value) error.value = String(e); }
    finally { endRequest(id); }
}
async function compare() {
    if (busy.value || !canCompare.value) return;
    const { id, channel } = startRequest();
    comparison.value = null; progress.value = 'Đang chuẩn bị so sánh';
    const a = { processing_id: resultIds.a, face_ids: chosenIds('a') };
    const b = { processing_id: resultIds.b, face_ids: chosenIds('b') };
    try {
        const value = await invoke<FaceComparison>('compare_face_sets', { requestId: id, a, b, onProgress: channel });
        if (cancelled.value || requestId.value !== id) return;
        comparison.value = value;
        for (const id of [...a.face_ids, ...b.face_ids]) { const f = face(id); if (f) f.embedding_ready = true; }
    } catch (e) { if (!cancelled.value) error.value = String(e); }
    finally { endRequest(id); }
}
async function cancel() {
    if (!requestId.value) return;
    const id = requestId.value;
    try {
        cancelled.value = true; progress.value = 'Đang dừng sau bước xử lý hiện tại…';
        await invoke('cancel_face_operation', { requestId: id });
        notice.value = 'Đã yêu cầu hủy. Kết quả của lượt này sẽ không được áp dụng.';
    } catch (e) { error.value = String(e); }
}
async function exclude(r: FaceResult, f: ProcessedFace) {
    if (busy.value) return;
    busy.value = true; error.value = '';
    try {
        await invoke('set_face_excluded', { processingId: r.id, faceId: f.id, excluded: !f.excluded });
        f.excluded = !f.excluded; comparison.value = null;
    } catch (e) { error.value = String(e); }
    finally { busy.value = false; }
}
async function release(r: FaceResult) {
    if (busy.value) return;
    busy.value = true; error.value = '';
    try {
        await invoke('release_face_processing', { processingId: r.id });
        delete results.value[r.id]; comparison.value = null;
        for (const slot of ['detect','a','b'] as Slot[]) if (resultIds[slot] === r.id) { resultIds[slot] = ''; selections[slot] = []; }
    } catch (e) { error.value = String(e); }
    finally { busy.value = false; }
}
function useResult(r: FaceResult, slot: 'a' | 'b') {
    paths[slot] = r.source_path; resultIds[slot] = r.id;
    selections[slot] = r.faces.filter(f => !f.excluded).slice(0,1).map(f => f.id);
    comparison.value = null; tab.value = 'compare';
}
function inspectPair(pair: FacePair) { selections.a = [pair.a]; selections.b = [pair.b]; detail.value = pair.a; }
let unlisten: (() => void) | undefined;
let disposed = false;
onMounted(async () => {
    try {
        const stop = await getCurrentWebview().onDragDropEvent(event => {
            if (!props.active || busy.value || tab.value === 'gallery' || tab.value === 'folder' || tab.value === 'search') { dragging.value = false; return; }
            dragging.value = event.payload.type === 'over' || event.payload.type === 'enter';
            if (event.payload.type !== 'drop') return;
            dragging.value = false;
            const point = event.payload.position;
            const element = document.elementFromPoint(point.x / window.devicePixelRatio, point.y / window.devicePixelRatio);
            const target = element?.closest<HTMLElement>('[data-face-slot]');
            const slot = target?.dataset.faceSlot as Slot | undefined;
            if (!slot || !root.value?.contains(target!)) { notice.value = 'Thả ảnh vào vùng chọn ảnh tương ứng.'; return; }
            if (event.payload.paths.length !== 1) { error.value = 'Mỗi vùng chỉ nhận một ảnh. Thả riêng ảnh A và B.'; return; }
            const path = event.payload.paths[0];
            if (path) void setPath(slot, path);
        });
        if (disposed) stop(); else unlisten = stop;
    } catch { /* Plain browser preview has no native drop events. */ }
});
onUnmounted(() => { disposed = true; unlisten?.(); if (requestId.value) void invoke('cancel_face_operation', { requestId: requestId.value }); });
</script>

<template>
    <section ref="root" class="page face-page" :class="{ 'face-dragging': dragging }" aria-labelledby="face-heading">
        <div class="page-heading"><div><h1 id="face-heading">Khuôn mặt</h1></div><span class="badge"><AppIcon name="shield" :size="14" /> Ảnh được xử lý trên máy</span></div>
        <div class="face-tabs face-task-nav" role="tablist" aria-label="Chức năng khuôn mặt" @keydown="navigateTabs"><button v-for="t in tabs" :id="`face-tab-${t.id}`" :key="t.id" role="tab" :aria-selected="tab === t.id" aria-controls="face-task-panel" :tabindex="tab === t.id ? 0 : -1" :class="{ active: tab === t.id }" :disabled="busy || folderBusy || searchBusy" @click="tab = t.id"><AppIcon :name="t.icon" :size="22" /><strong>{{ t.label }}</strong><span>{{ t.hint }}</span></button></div>
        <div id="face-task-panel" role="tabpanel" :aria-labelledby="`face-tab-${tab}`">
        <p v-if="error" class="error-banner" role="alert">{{ error }}</p>
        <p v-if="notice" class="notice-banner" role="status">{{ notice }}</p>
        <div v-if="busy" class="notice-banner face-progress" role="status"><span class="spinner"></span><span>{{ progress || 'Đang xử lý…' }}</span><button v-if="requestId" class="button secondary" :disabled="cancelled" @click="cancel">Hủy</button></div>

        <div v-if="tab === 'detect' || tab === 'compare'" class="face-layout">
            <div class="face-workspace">
                <template v-if="tab === 'detect'">
                    <div class="face-task-intro"><h2>Xem mặt trong một ảnh</h2><p>Chọn ảnh → tìm khuôn mặt → bấm một mặt để xem hoặc dùng khi so sánh.</p></div>
                    <article class="panel face-image-panel" data-face-slot="detect">
                        <div class="face-panel-heading"><h2><span class="face-step-number">1</span> Chọn ảnh muốn xem</h2><button class="button secondary" :disabled="busy" @click="pick('detect')"><AppIcon name="image" />{{ paths.detect ? 'Đổi ảnh' : 'Chọn ảnh' }}</button></div>
                        <FacePreview v-if="result('detect')" :result="result('detect')!" :selected="selections.detect" v-bind="overlays" @select="selectFace('detect', $event)" />
                        <button v-else class="face-picker" :disabled="busy" @click="pick('detect')"><img v-if="paths.detect" :src="convertFileSrc(paths.detect)" alt="Ảnh đã chọn" /><template v-else><AppIcon name="image" :size="42" /><strong>Chọn hoặc thả một ảnh vào đây</strong><span>JPG, PNG, WebP, BMP, TIFF · Tối đa 40 MP / 128 MB</span></template></button>
                        <p class="selected-path">{{ paths.detect ? fileName(paths.detect) : 'Ảnh gốc được giữ nguyên.' }}</p>
                        <div v-if="result('detect')" class="face-meta"><span>{{ result('detect')!.width }} × {{ result('detect')!.height }} px</span><span>{{ result('detect')!.faces.length }} khuôn mặt</span><span>{{ (result('detect')!.elapsed_ms / 1000).toFixed(2) }} giây</span></div>
                        <p v-if="pending('detect')" class="pending-note field-note">Thiết lập đã đổi. Nhấn Tìm lại khuôn mặt để áp dụng.</p>
                        <button class="button primary full-width" :disabled="busy || !paths.detect || !configValid" @click="detect('detect')"><AppIcon name="face" />{{ result('detect') ? 'Tìm lại khuôn mặt' : 'Tìm khuôn mặt trong ảnh' }}</button>
                    </article>
                    <template v-if="result('detect')"><div class="face-panel-heading"><h2><span class="face-step-number">2</span> {{ result('detect')!.faces.length }} khuôn mặt tìm thấy</h2><button class="button secondary" :disabled="busy || !result('detect')!.faces.length" @click="useResult(result('detect')!, 'a')">So sánh với ảnh khác</button></div>
                        <p v-if="!result('detect')!.faces.length" class="notice-banner">Không tìm thấy khuôn mặt. Bạn có thể giảm mức lọc khi tìm khuôn mặt hoặc chọn ảnh khác.</p>
                        <FaceCards :faces="result('detect')!.faces" :selected="selections.detect" :mode="mode" :disabled="busy" @select="selectFace('detect', $event)" @exclude="exclude(result('detect')!, $event)" />
                    </template>
                </template>

                <template v-else>
                    <div class="face-task-intro"><h2>Hai khuôn mặt giống nhau đến đâu?</h2><p>Chọn hai ảnh và tìm khuôn mặt trong mỗi ảnh. Sau đó chọn mặt muốn đối chiếu rồi nhấn So sánh.</p></div>
                    <div class="face-compare-grid"><article v-for="slot in (['a','b'] as const)" :key="slot" class="panel face-image-panel" :data-face-slot="slot">
                        <div class="face-panel-heading"><h2><span class="face-step-number">{{ slot === 'a' ? '1' : '2' }}</span> {{ slot === 'a' ? 'Ảnh A' : 'Ảnh B' }}</h2><button class="button secondary" :disabled="busy" @click="pick(slot)">{{ paths[slot] ? 'Đổi ảnh' : 'Chọn ảnh' }}</button></div>
                        <FacePreview v-if="result(slot)" :result="result(slot)!" :selected="selections[slot]" v-bind="overlays" @select="selectFace(slot, $event)" />
                        <button v-else class="face-picker" :disabled="busy" @click="pick(slot)"><img v-if="paths[slot]" :src="convertFileSrc(paths[slot])" :alt="`Ảnh ${slot.toUpperCase()}`" /><template v-else><AppIcon name="image" :size="32" /><strong>Chọn hoặc thả ảnh {{ slot.toUpperCase() }}</strong></template></button>
                        <p class="selected-path">{{ paths[slot] ? fileName(paths[slot]) : 'Chưa chọn ảnh' }}</p>
                        <p v-if="result(slot)" class="field-note">{{ result(slot)!.width }} × {{ result(slot)!.height }} px · {{ result(slot)!.faces.length }} khuôn mặt · {{ (result(slot)!.elapsed_ms / 1000).toFixed(2) }} giây</p>
                        <p v-if="pending(slot)" class="pending-note field-note">Chưa áp dụng thiết lập mới.</p>
                        <button class="button secondary full-width" :disabled="busy || !paths[slot] || !configValid" @click="detect(slot)">{{ result(slot) ? 'Tìm lại khuôn mặt' : 'Tìm khuôn mặt trong ảnh' }}</button>
                        <p v-if="result(slot)?.faces.length" class="field-note">{{ comparisonMode === 'all' || (comparisonMode === 'one-all' && slot === 'b') ? 'Sẽ dùng mọi mặt chưa bị loại trong ảnh này. Dấu ✓ chỉ mặt đang xem.' : 'Bấm khuôn mặt bên dưới để chọn. Mặt có dấu ✓ sẽ được dùng để so sánh.' }}</p>
                        <p v-if="result(slot) && !result(slot)!.faces.length" class="field-note">Không tìm thấy khuôn mặt.</p>
                        <FaceCards v-if="result(slot)" :faces="result(slot)!.faces" :selected="selections[slot]" :mode="mode" :disabled="busy" @select="selectFace(slot, $event)" @exclude="exclude(result(slot)!, $event)" />
                    </article></div>
                    <section class="panel face-recognition"><div><h2><span class="face-step-number">3</span> Chọn cách so sánh</h2><p class="field-note">Có thể so sánh một người hoặc mọi khuôn mặt trong hai ảnh.</p></div>
                        <label>Phạm vi<select v-model="comparisonMode" :disabled="busy"><option value="selected">Hai mặt đang chọn</option><option value="one-all">Mặt đã chọn ở A với mọi mặt ở B</option><option value="all">Mọi mặt ở A với mọi mặt ở B</option></select></label>
                        <details class="face-advanced"><summary>Điều chỉnh mức giống nhau</summary><FaceSimilarityControl id="face-recognition-threshold" v-model="threshold" label="Giữ những cặp giống nhau đến mức nào?" help="Tăng nếu có cặp nhận nhầm; giảm nếu bỏ sót. Kết quả đã so sánh sẽ cập nhật ngay khi kéo thanh này." :disabled="busy" /></details>
                        <button class="button primary" :disabled="busy || !canCompare" @click="compare"><AppIcon name="compare" />So sánh khuôn mặt</button>
                        <p class="field-note" role="status">{{ canCompare ? `Sẵn sàng so sánh ${chosenIds('a').length * chosenIds('b').length} cặp mặt.` : 'Cần tìm và chọn ít nhất một khuôn mặt dùng được trong mỗi ảnh.' }}</p>
                        <p v-if="chosenIds('a').length * chosenIds('b').length > 2500" class="error-banner">Tối đa 2.500 cặp mỗi lượt. Chọn phạm vi nhỏ hơn.</p>
                    </section>
                    <section v-if="comparison" class="panel face-matrix-panel">
                        <div class="face-panel-heading"><h2>Kết quả so sánh</h2><span class="badge">{{ candidates.length }} / {{ comparison.pairs.length }} cặp đạt mức giống nhau đã chọn · {{ (comparison.elapsed_ms / 1000).toFixed(2) }} giây</span></div>
                        <div v-if="comparison.pairs[0]" class="face-best"><strong>Cặp giống nhau nhất: A{{ faceLabel(comparison.pairs[0].a) }} ↔ B{{ faceLabel(comparison.pairs[0].b) }}</strong><span class="face-score">{{ comparison.pairs[0].score.toFixed(4) }}</span><span :class="['badge', { success: comparison.pairs[0].score >= threshold }]">{{ comparison.pairs[0].score >= threshold ? 'Giống nhau theo mức đã chọn' : 'Chưa đủ giống theo mức đã chọn' }}</span></div>
                        <details><summary>Xem bảng điểm của tất cả các cặp</summary><div class="face-matrix-scroll"><table class="face-matrix"><thead><tr><th>A / B</th><th v-for="id in matrixCols" :key="id"><img v-if="face(id)?.thumbnail_path" :src="convertFileSrc(face(id)!.thumbnail_path!)" alt="Mặt B" /><span>B{{ faceLabel(id) }}</span></th></tr></thead><tbody><tr v-for="a in matrixRows" :key="a"><th><img v-if="face(a)?.thumbnail_path" :src="convertFileSrc(face(a)!.thumbnail_path!)" alt="Mặt A" /><span>A{{ faceLabel(a) }}</span></th><td v-for="b in matrixCols" :key="b"><button :class="{ match: (matrixScores.get(`${a}|${b}`) ?? -1) >= threshold, best: comparison.pairs[0]?.a === a && comparison.pairs[0]?.b === b }" @click="inspectPair({ a, b, score: matrixScores.get(`${a}|${b}`)! })">{{ matrixScores.get(`${a}|${b}`)?.toFixed(4) }}</button></td></tr></tbody></table></div></details>
                        <p class="field-note">Mỗi ô là điểm giống nhau giữa một mặt A và một mặt B; điểm càng cao thì càng giống. Bấm ô để xem hai mặt. Kết quả có thể nhầm và chưa xác nhận cùng một người.</p>
                        <div v-if="selections.a[0] && selections.b[0]" class="face-pair-preview"><div v-for="slot in (['a','b'] as const)" :key="slot"><img v-if="face(selections[slot][0]!)?.thumbnail_path" :src="convertFileSrc(face(selections[slot][0]!)!.thumbnail_path!)" :alt="`Mặt ${slot}`" /><span>{{ slot.toUpperCase() }}{{ faceLabel(selections[slot][0]!) }} · Điểm xác định là mặt {{ face(selections[slot][0]!)?.confidence.toFixed(3) }}</span></div></div>
                        <details v-if="candidates.length"><summary>Các cặp giống nhau nhất ({{ Math.min(100, candidates.length) }} cặp đầu)</summary><button v-for="pair in candidates.slice(0,100)" :key="`${pair.a}|${pair.b}`" class="face-candidate" @click="inspectPair(pair)">A{{ faceLabel(pair.a) }} ↔ B{{ faceLabel(pair.b) }} <strong>{{ pair.score.toFixed(4) }}</strong></button></details>
                    </section>
                </template>
            </div>
            <details class="panel face-settings face-advanced">
                <summary>Tùy chỉnh cách tìm mặt và hiển thị</summary>
                <div class="face-settings-grid"><section>
                <h2>Khi tìm thiếu hoặc nhầm khuôn mặt</h2><p class="field-note">Có thể giữ thiết lập mặc định để bắt đầu.</p>
                <div class="threshold-value"><label for="face-detection-threshold">Mức lọc khi tìm khuôn mặt</label><output>{{ config.threshold.toFixed(2) }}</output></div>
                <input id="face-detection-threshold" v-model.number="config.threshold" type="range" min="0.3" max="0.95" step="0.01" :disabled="busy" aria-describedby="face-detection-help" />
                <div class="range-labels"><span>Tìm nhiều hơn</span><span>Lọc kỹ hơn</span></div>
                <p id="face-detection-help" class="field-note">Giảm để tìm thêm mặt; tăng nếu nhận nhầm nền hoặc đồ vật. Sau khi đổi, nhấn Tìm lại khuôn mặt ở ảnh cần áp dụng.</p>
                <details class="face-advanced"><summary>Tùy chọn nâng cao</summary>
                    <label><input v-model="config.multiscale" type="checkbox" :disabled="busy" /> Tìm mặt ở nhiều kích thước ảnh</label>
                    <label>Kích thước ảnh dùng để tìm mặt<select v-model.number="config.max_side" :disabled="busy"><option v-for="size in [320,640,1280,1920,2560,4096]" :key="size" :value="size">{{ size }} px</option></select></label>
                    <label>Lọc khung trùng ở từng kích thước<input v-model.number="config.local_nms" type="number" min="0" max="1" step="0.05" :disabled="busy" /></label>
                    <label>Lọc khung trùng khi gộp kết quả<input v-model.number="config.global_nms" type="number" min="0" max="1" step="0.05" :disabled="busy || !config.multiscale" /></label>
                    <p class="field-note">Tránh đánh dấu một khuôn mặt nhiều lần. Thường có thể giữ mặc định 0.30.</p>
                </details>
                <button class="button secondary full-width" :disabled="busy" @click="Object.assign(config, defaultFaceConfig()); threshold = 0.363">Đặt lại thiết lập</button>
                </section><section><h2>Hiển thị trên ảnh</h2>
                <div class="face-checks"><label><input v-model="overlays.boxes" type="checkbox" /> Khung khuôn mặt</label><label><input v-model="overlays.landmarks" type="checkbox" /> Vị trí mắt, mũi, khóe miệng</label><label><input v-model="overlays.confidence" type="checkbox" /> Điểm xác định là mặt</label><label><input v-model="overlays.indexes" type="checkbox" /> Số thứ tự</label></div>
                <p class="field-note">Điểm xác định là mặt cho biết vùng ảnh được nhận là khuôn mặt, không đo mức giống với mặt khác.</p>
                <label class="face-view-label">Ảnh chi tiết<select v-model="mode"><option value="thumbnail">Ảnh cắt khuôn mặt</option><option value="aligned">Ảnh đã chỉnh thẳng để so sánh</option><option value="both">Cả hai</option></select></label>
                </section></div>
            </details>

        </div>

        <template v-else-if="tab === 'gallery'">
            <div class="face-gallery-toolbar"><p class="field-note">{{ allResults.length }} / 24 ảnh từ mục xem mặt và so sánh trong lần mở ứng dụng này. Xóa kết quả không xóa ảnh gốc.</p><select v-model="mode" aria-label="Kiểu ảnh"><option value="thumbnail">Ảnh cắt khuôn mặt</option><option value="aligned">Ảnh đã chỉnh thẳng</option><option value="both">Cả hai</option></select><select v-model="gallerySort" aria-label="Sắp xếp"><option value="confidence">Điểm xác định là mặt giảm dần</option><option value="index">Số thứ tự</option></select></div>
            <div v-if="!allResults.length" class="panel face-empty"><AppIcon name="face" :size="48" /><h2>Chưa có ảnh đã phân tích</h2><p>Ảnh từ mục Xem mặt trong ảnh và So sánh hai ảnh sẽ xuất hiện ở đây trong lần mở ứng dụng này.</p><button class="button primary" @click="tab = 'detect'">Chọn ảnh để bắt đầu</button></div>
            <article v-for="r in allResults" :key="r.id" class="panel face-gallery-result"><div class="face-panel-heading"><div><h2>{{ fileName(r.source_path) }}</h2><p class="field-note">{{ r.width }} × {{ r.height }} px · {{ r.faces.length }} mặt · Mức lọc tìm mặt {{ r.config.threshold.toFixed(2) }}</p></div><div class="face-actions"><button class="button secondary" :disabled="busy" @click="useResult(r, 'a')">Dùng làm A</button><button class="button secondary" :disabled="busy" @click="useResult(r, 'b')">Dùng làm B</button><button class="text-button" :disabled="busy" @click="release(r)">Xóa kết quả</button></div></div><p v-if="!r.faces.length" class="field-note">Không tìm thấy khuôn mặt.</p><FaceCards :faces="sortedFaces(r)" :selected="gallerySelection" :mode="mode" :disabled="busy" @select="selectGallery" @exclude="exclude(r, $event)" /></article>
            <section v-if="detailFace" class="panel face-detail"><h2>Chi tiết khuôn mặt #{{ detailFace.index }}</h2><div class="face-pair-preview"><div v-if="detailFace.thumbnail_path"><img :src="convertFileSrc(detailFace.thumbnail_path)" alt="Ảnh cắt khuôn mặt" /><span>Ảnh cắt khuôn mặt</span></div><div v-if="detailFace.aligned_path"><img :src="convertFileSrc(detailFace.aligned_path)" alt="Khuôn mặt căn chỉnh" /><span>Ảnh đã chỉnh thẳng để so sánh</span></div></div><p class="field-note">Điểm xác định là mặt {{ detailFace.confidence.toFixed(4) }} · {{ detailFace.excluded ? 'Đã loại khỏi so sánh' : 'Có thể so sánh' }}</p></section>
        </template>
        <FaceFolderGroups v-show="tab === 'folder'" :shared-directory="sharedDirectory" @busy-change="folderBusy=$event" />
        <FaceLibrarySearch v-show="tab === 'search'" :shared-directory="sharedDirectory" @busy-change="searchBusy=$event" />
        </div>
        <FaceCacheStatus :busy="busy || folderBusy || searchBusy" />
    </section>
</template>
