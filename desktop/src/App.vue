<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { Channel, invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import type { CollectionInfo, LibraryProgress } from './library';
import AppIcon from "./components/AppIcon.vue";
import FolderScanner from "./components/FolderScanner.vue";
import ImageCompare from "./components/ImageCompare.vue";
import DuplicateScanner from "./components/DuplicateScanner.vue";
import ImageRetrieval from "./components/ImageRetrieval.vue";
import FaceIntelligence from "./components/FaceIntelligence.vue";
import "./styles.css";
const activeView = ref<"scan" | "compare" | "duplicates" | "retrieval" | "faces">("scan");
const featureBusy = ref(false);
const libraryBusy = ref(true);
const busy = computed(() => featureBusy.value || libraryBusy.value);
const collection = ref<CollectionInfo | null>(null);
const directory = ref('');
const libraryError = ref('');
const libraryNotice = ref('');
const progress = ref<LibraryProgress>({ phase: '', processed: 0, total: 0, failed: 0 });
const libraryVersion = ref(0);
const collectionVersion = ref(0);
const viewNames = { scan: 'Nhóm ảnh giống nhau', compare: 'So sánh ảnh', duplicates: 'Ảnh trùng lặp', retrieval: 'Tìm ảnh giống mẫu', faces: 'Khuôn mặt' };
const libraryPhase = computed(() => ({ scanning: 'Đang tìm ảnh trong thư mục', loading_cache: 'Đang đọc dữ liệu đã lưu', loading_model: 'Đang chuẩn bị bộ phân tích', inference: 'Đang phân tích ảnh' }[progress.value.phase] || 'Đang chuẩn bị thư mục ảnh'));

onMounted(async () => {
    try {
        collection.value = await invoke<CollectionInfo | null>('indexed_collection');
        directory.value = collection.value?.directory || '';
    } catch (e) { libraryError.value = String(e); }
    finally { libraryBusy.value = false; }
});

async function prepareLibrary(path: string) {
    libraryBusy.value = true;
    directory.value = path;
    collection.value = null;
    collectionVersion.value++;
    libraryError.value = ''; libraryNotice.value = '';
    progress.value = { phase: 'scanning', processed: 0, total: 0, failed: 0 };
    const onProgress = new Channel<LibraryProgress>();
    onProgress.onmessage = value => { progress.value = value; };
    try {
        collection.value = await invoke<CollectionInfo>('index_image_collection', { directory: path, onProgress });
        directory.value = collection.value.directory;
    } catch (e) { libraryError.value = String(e); }
    finally { libraryBusy.value = false; }
}

async function selectLibrary() {
    if (busy.value) return;
    libraryBusy.value = true;
    try {
        const selected = await open({ directory: true, multiple: false, recursive: true });
        if (typeof selected === 'string') await prepareLibrary(selected);
    } catch (e) { libraryError.value = String(e); }
    finally { libraryBusy.value = false; }
}

function refreshLibrary() {
    if (!busy.value && directory.value) void prepareLibrary(directory.value);
}

async function afterCleanup() {
    libraryVersion.value++;
    // Cleanup invalidates the backend snapshot even on a partial failure.
    // Refresh the shared source once so every feature sees the remaining files.
    if (directory.value) {
        await prepareLibrary(directory.value);
        if (collection.value) libraryNotice.value = 'Đã cập nhật thư mục sau khi dọn ảnh. Các chức năng dùng danh sách ảnh còn lại.';
    }
}
</script>

<template>
    <div class="app-shell">
        <aside class="sidebar">
            <div class="brand">
                <span class="brand-mark"><AppIcon name="spark" :size="24" /></span>
                <div>Image<span>Intelligence</span></div>
            </div>
            <p class="nav-label">CHỨC NĂNG</p>
            <nav aria-label="Chức năng chính">
                <button :class="['nav-item', { active: activeView === 'faces' }]" :aria-pressed="activeView === 'faces'" :disabled="busy" @click="activeView = 'faces'">
                    <AppIcon name="face" /> <span>Khuôn mặt</span>
                </button>
                <button :class="['nav-item', { active: activeView === 'retrieval' }]"
                    :aria-pressed="activeView === 'retrieval'" :disabled="busy" @click="activeView = 'retrieval'">
                    <AppIcon name="search" /> <span>Tìm ảnh giống mẫu</span>
                </button>
                <button :class="['nav-item', { active: activeView === 'scan' }]"
                    :aria-pressed="activeView === 'scan'" :disabled="busy" @click="activeView = 'scan'">
                    <AppIcon name="grid" /> <span>Nhóm ảnh giống nhau</span>
                </button>
                <button :class="['nav-item', { active: activeView === 'compare' }]"
                    :aria-pressed="activeView === 'compare'" :disabled="busy" @click="activeView = 'compare'">
                    <AppIcon name="compare" /> <span>So sánh ảnh</span>
                </button>
                <button :class="['nav-item', { active: activeView === 'duplicates' }]"
                    :aria-pressed="activeView === 'duplicates'" :disabled="busy" @click="activeView = 'duplicates'">
                    <AppIcon name="copy" /> <span>Ảnh trùng lặp</span>
                </button>
            </nav>
            <div class="sidebar-note">
                <AppIcon name="shield" /><strong>Xử lý trên máy</strong>
                <p>Ảnh không được gửi lên dịch vụ AI đám mây.</p>
            </div>
            <div class="engine-label"><span class="status-dot"></span> {{ activeView === 'faces' ? 'YuNet + SFace' : 'DINOv2-Small' }} <span>{{ activeView === 'faces' ? '128D' : '384D' }}</span></div>
        </aside>
        <div class="main-shell">
            <header class="topbar">
                <span>Image Intelligence <span class="breadcrumb-divider">/</span>
                    <strong>{{ viewNames[activeView] }}</strong>
                </span>
                <span class="local-badge"><span class="status-dot"></span> Xử lý cục bộ</span>
            </header>
            <main>
                <section v-show="activeView !== 'compare' && activeView !== 'faces'" class="shared-library" aria-labelledby="library-heading" :aria-busy="libraryBusy">
                    <div class="panel shared-library-panel">
                        <div class="shared-library-description">
                            <h2 id="library-heading">Thư mục ảnh dùng chung</h2>
                            <p class="selected-path">{{ directory || 'Chọn và quét thư mục một lần để tìm ảnh, nhóm ảnh và kiểm tra ảnh trùng.' }}</p>
                            <p v-if="collection" class="field-note" role="status">Đã quét {{ collection.total_images }} ảnh · {{ collection.indexed_images }} ảnh sẵn sàng tìm kiếm và phân nhóm.<template v-if="collection.failed"> {{ collection.failed }} ảnh chưa phân tích được; vẫn có thể kiểm tra bản sao của các tệp này.</template></p>
                            <p class="field-note">Bao gồm thư mục con · Tối đa 500 ảnh. Khi thêm hoặc sửa ảnh bên ngoài ứng dụng, nhấn Cập nhật thư mục.</p>
                        </div>
                        <div class="shared-library-actions">
                            <button class="button primary" :disabled="busy" @click="selectLibrary"><AppIcon name="folder" />{{ directory ? 'Đổi thư mục' : 'Chọn và quét thư mục' }}</button>
                            <button v-if="directory" class="button secondary" :disabled="busy" @click="refreshLibrary">{{ collection ? 'Cập nhật thư mục' : 'Quét lại thư mục' }}</button>
                        </div>
                    </div>
                    <div v-if="libraryBusy" class="notice-banner" role="status">
                        {{ libraryPhase }}<template v-if="progress.total"> · {{ progress.processed }} / {{ progress.total }} ảnh</template>
                        <progress v-if="progress.total" :value="progress.processed" :max="progress.total" aria-label="Tiến độ quét thư mục dùng chung" />
                        <progress v-else aria-label="Đang chuẩn bị thư mục dùng chung" />
                    </div>
                    <p v-if="libraryError" class="error-banner" role="alert">Không thể chuẩn bị thư mục: {{ libraryError }}. Bạn có thể quét lại hoặc chọn thư mục khác.</p>
                    <p v-if="libraryNotice" class="notice-banner" role="status">{{ libraryNotice }}</p>
                    <details v-if="collection?.warnings.length" class="panel warnings"><summary>{{ collection.warnings.length }} lưu ý khi quét thư mục</summary><p v-for="(warning, index) in collection.warnings" :key="index">{{ warning }}</p></details>
                </section>
                <div :inert="libraryBusy">
                    <FaceIntelligence v-show="activeView === 'faces'" :active="activeView === 'faces'" :shared-directory="directory" @busy-change="featureBusy = $event" />
                    <FolderScanner v-show="activeView === 'scan'" :collection="collection" :collection-version="collectionVersion" @busy-change="featureBusy = $event" />
                    <ImageRetrieval v-show="activeView === 'retrieval'" :collection="collection" :library-version="libraryVersion" :collection-version="collectionVersion" @busy-change="featureBusy = $event" />
                    <ImageCompare v-show="activeView === 'compare'" :library-version="libraryVersion" @busy-change="featureBusy = $event" />
                    <DuplicateScanner v-show="activeView === 'duplicates'" :collection="collection" :collection-version="collectionVersion" @busy-change="featureBusy = $event" @library-changed="afterCleanup" />
                </div>
            </main>
        </div>
    </div>
</template>
