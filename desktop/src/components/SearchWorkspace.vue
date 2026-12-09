<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import { convertFileSrc, invoke } from '@tauri-apps/api/core';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { open } from '@tauri-apps/plugin-dialog';
import type { CollectionInfo } from '../library';
import AppIcon from './AppIcon.vue';
import ImageRetrieval from './ImageRetrieval.vue';
import FaceLibrarySearch from './FaceLibrarySearch.vue';
import '../faces.css';
import '../search-workspace.css';

const props = defineProps<{ collection: CollectionInfo | null; collectionVersion: number; libraryVersion: number; directory: string; active: boolean; libraryBusy: boolean }>();
const emit = defineEmits<{ 'busy-change': [value: boolean]; 'open-library': [] }>();
const mode = ref<'visual' | 'face'>('visual');
const references = ref<string[]>([]);
const selecting = ref(false);
const visualBusy = ref(false);
const faceBusy = ref(false);
const faceVisited = ref(false);
const error = ref('');
const notice = ref('');
const dragging = ref(false);
const previewFailed = ref(false);
const resolution = ref('');
const root = ref<HTMLElement>();
const busy = computed(() => selecting.value || visualBusy.value || faceBusy.value);
const disabled = computed(() => busy.value || props.libraryBusy);
const query = computed(() => references.value[0] || '');
const fileName = (path: string) => path.split(/[\\/]/).pop() || path;
let stopDrop: (() => void) | undefined;
let disposed = false;
watch(busy, value => emit('busy-change', value), { flush: 'sync' });
watch(mode, value => { if (value === 'face') faceVisited.value = true; });
watch(query, () => { previewFailed.value = false; resolution.value = ''; });
function loaded(event: Event) {
    const image = event.target as HTMLImageElement;
    resolution.value = `${image.naturalWidth} × ${image.naturalHeight}`;
}
async function accept(paths: string[], append = false) {
    if (disabled.value || !paths.length) return;
    error.value = ''; notice.value = '';
    if (paths.length + (append ? references.value.length : 0) > 20) { error.value = 'Bạn có thể chọn tối đa 20 ảnh mẫu.'; return; }
    if (mode.value === 'face' && paths.length > 1) { error.value = 'Tìm khuôn mặt sử dụng một ảnh mẫu. Hãy chọn một ảnh hoặc chuyển sang Ảnh tương đồng.'; return; }
    selecting.value = true;
    try {
        const value = await invoke<{ paths: string[]; warnings: string[] }>('authorize_reference_images', { imagePaths: paths });
        if (disposed) return;
        if (value.paths.length) references.value = [...new Set([...(append ? references.value : []), ...value.paths])];
        notice.value = value.warnings.join('\n');
    } catch (e) { if (!disposed) error.value = String(e); }
    finally { selecting.value = false; }
}
async function choose(append = false) {
    if (disabled.value) return;
    try {
        const value = await open({ multiple: append, directory: false, filters: [{ name: 'Ảnh', extensions: ['jpg', 'jpeg', 'png', 'webp', 'bmp', 'tif', 'tiff'] }] });
        if (value) await accept(typeof value === 'string' ? [value] : value, append);
    } catch (e) { error.value = String(e); }
}
function remove(path?: string) {
    if (disabled.value) return;
    references.value = path ? references.value.filter(p => p !== path) : [];
    notice.value = ''; error.value = '';
}
onMounted(async () => {
    try {
        const stop = await getCurrentWebview().onDragDropEvent(event => {
            if (!props.active || disabled.value || !root.value?.offsetParent) { dragging.value = false; return; }
            dragging.value = event.payload.type === 'enter' || event.payload.type === 'over';
            if (event.payload.type === 'drop') { dragging.value = false; void accept(event.payload.paths); }
        });
        if (disposed) stop(); else stopDrop = stop;
    } catch { /* The native drop bridge is absent in browser previews. */ }
});
onUnmounted(() => { disposed = true; stopDrop?.(); });
</script>

<template>
    <section ref="root" class="page search-workspace" aria-labelledby="search-workspace-heading">
        <header class="page-heading">
            <div><h1 id="search-workspace-heading">Tìm kiếm bằng ảnh</h1><p>Chọn ảnh mẫu và chế độ, sau đó bấm Tìm kiếm.</p></div>
            <span class="badge">V1 · Tối đa 500 ảnh</span>
        </header>
        <div class="search-library-strip">
            <span class="search-library-symbol"><AppIcon name="folder" /></span>
            <div><strong>{{ directory ? fileName(directory) : 'Chưa chọn thư viện ảnh' }}</strong><p :title="directory">{{ directory || 'Chọn thư mục chứa ảnh để tìm kiếm.' }}</p></div>
            <span v-if="collection" class="search-library-count">{{ collection.indexed_images }} ảnh sẵn sàng</span>
            <button class="button secondary" :disabled="busy" @click="emit('open-library')">{{ directory ? 'Quản lý thư viện' : 'Chọn thư viện' }}</button>
        </div>
        <div class="search-workspace-grid">
            <aside class="search-source panel">
                <div class="section-heading"><span class="step-number">01</span><h2>Ảnh mẫu</h2></div>
                <button :class="['search-upload', { filled: query, dragging }]" :disabled="disabled" :aria-label="query ? 'Đổi ảnh mẫu' : 'Chọn ảnh mẫu'" @click="choose()">
                    <img v-if="query && !previewFailed" :key="query" :src="convertFileSrc(query)" :alt="fileName(query)" @load="loaded" @error="previewFailed = true" />
                    <template v-else><span class="search-upload-icon"><AppIcon name="image" :size="34" /></span><strong>{{ previewFailed ? 'Không xem trước được ảnh' : 'Thả một ảnh vào đây' }}</strong><span>{{ previewFailed ? 'Bấm để chọn lại ảnh' : 'hoặc bấm để chọn từ máy' }}</span><small>JPG, PNG, WebP, BMP, TIFF</small></template>
                    <span v-if="query && !previewFailed" class="search-upload-replace"><AppIcon name="refresh" :size="14" /> Đổi ảnh</span>
                </button>
                <div v-if="query" class="search-source-caption"><div><strong :title="query">{{ fileName(query) }}</strong><small>{{ resolution || 'Ảnh mẫu đã chọn' }}</small></div><button class="icon-button" :disabled="disabled" aria-label="Bỏ ảnh mẫu" @click="remove()"><AppIcon name="close" :size="16" /></button></div>
                <p v-if="selecting" class="field-note" role="status">Đang kiểm tra ảnh mẫu…</p>
                <p v-if="error" class="error-banner" role="alert">{{ error }}</p>
                <p v-if="notice" class="notice-banner" role="status">{{ notice }}</p>
                <div class="search-mode-heading section-heading"><span class="step-number">02</span><h2>Chế độ tìm kiếm</h2></div>
                <div class="search-mode-choices" role="group" aria-label="Chế độ tìm kiếm">
                    <button :class="['search-mode-card', { selected: mode === 'visual' }]" :aria-pressed="mode === 'visual'" :disabled="disabled" @click="mode = 'visual'"><AppIcon name="image" /><span><strong>Ảnh tương đồng</strong><small>Hình dáng, màu sắc và bố cục</small></span><span class="search-mode-dot" /></button>
                    <button :class="['search-mode-card', { selected: mode === 'face' }]" :aria-pressed="mode === 'face'" :disabled="disabled || references.length > 1" @click="mode = 'face'"><AppIcon name="face" /><span><strong>Khuôn mặt</strong><small>Tìm ảnh có mặt tương đồng</small></span><span class="search-mode-dot" /></button>
                </div>
                <p v-if="references.length > 1" class="field-note">Để tìm khuôn mặt, giữ lại một ảnh mẫu.</p>
                <details v-if="mode === 'visual'" class="search-extra-references">
                    <summary>Dùng nhiều ảnh mẫu <span v-if="references.length > 1">({{ references.length }}/20)</span></summary>
                    <p class="field-note">Tối đa 20 ảnh mẫu.</p>
                    <div v-if="references.length > 1" class="search-reference-list"><div v-for="(path, index) in references" :key="path"><img :src="convertFileSrc(path)" :alt="`Ảnh mẫu ${index + 1}`" /><span :title="path">{{ fileName(path) }}</span><button class="icon-button" :disabled="disabled" :aria-label="`Bỏ ảnh mẫu ${index + 1}`" @click="remove(path)"><AppIcon name="close" :size="14" /></button></div></div>
                    <button class="button secondary" :disabled="disabled || references.length >= 20" @click="choose(true)">Thêm ảnh mẫu</button>
                </details>
                <p class="search-private-note"><AppIcon name="shield" :size="15" /> Xử lý cục bộ.</p>
            </aside>
            <div class="search-results-workspace" :inert="selecting || libraryBusy">
                <ImageRetrieval v-show="mode === 'visual'" embedded :reference-paths="references" :collection="collection" :collection-version="collectionVersion" :library-version="libraryVersion" @busy-change="visualBusy = $event" @use-reference="accept([$event])" @add-reference="accept([$event], true)" />
                <FaceLibrarySearch v-if="faceVisited" v-show="mode === 'face'" :key="libraryVersion" embedded :reference-path="query" :shared-directory="directory" @busy-change="faceBusy = $event" />
            </div>
        </div>
    </section>
</template>
