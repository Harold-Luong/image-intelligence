<script setup lang="ts">
import { computed, nextTick, reactive, ref, watch } from "vue";
import type { CollectionInfo } from './library';
import LibraryPanel from './components/LibraryPanel.vue';
import AppIcon from "./components/AppIcon.vue";
import FolderScanner from "./components/FolderScanner.vue";
import ImageCompare from "./components/ImageCompare.vue";
import DuplicateScanner from "./components/DuplicateScanner.vue";
import SearchWorkspace from "./components/SearchWorkspace.vue";
import FaceIntelligence from "./components/FaceIntelligence.vue";
import "./styles.css";
const activeView = ref<"scan" | "compare" | "duplicates" | "retrieval" | "faces">("retrieval");
const featureStates = reactive({ scan: false, compare: false, duplicates: false, retrieval: false, faces: false });
const featureBusy = computed(() => Object.values(featureStates).some(Boolean));
const faceToolsVisited = ref(false);
watch(activeView, value => { if (value === 'faces') faceToolsVisited.value = true; });
const librarySettingsOpen = ref(false);
const libraryManager = ref<HTMLElement>();
const libraryBusy = ref(true);
const libraryReady = ref(false);
const busy = computed(() => featureBusy.value || libraryBusy.value);
const collection = ref<CollectionInfo | null>(null);
const directory = ref('');
const libraryVersion = ref(0);
const collectionVersion = ref(0);
const libraryPanel = ref<InstanceType<typeof LibraryPanel>>();
const viewNames = { scan: 'Nhóm ảnh giống nhau', compare: 'So sánh ảnh', duplicates: 'Ảnh trùng lặp', retrieval: 'Tìm kiếm bằng ảnh', faces: 'Công cụ khuôn mặt' };
async function openLibrary() { librarySettingsOpen.value = true; await nextTick(); libraryManager.value?.scrollIntoView({ behavior: 'smooth', block: 'start' }); }
function current(value: { library: { directory: string } | null; collection: CollectionInfo | null }) {
    collection.value = value.collection;
    directory.value = value.library?.directory || '';
    collectionVersion.value++;
    libraryReady.value = true;
}
async function afterCleanup() {
    libraryVersion.value++;
    await nextTick();
    await libraryPanel.value?.refresh();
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
                <button :class="['nav-item', { active: activeView === 'retrieval' }]"
                    :aria-pressed="activeView === 'retrieval'" :disabled="busy" @click="activeView = 'retrieval'">
                    <AppIcon name="search" /> <span>Tìm kiếm bằng ảnh</span>
                </button>
                <button :class="['nav-item', { active: activeView === 'faces' }]" :aria-pressed="activeView === 'faces'" :disabled="busy" @click="activeView = 'faces'">
                    <AppIcon name="face" /> <span>Công cụ khuôn mặt</span>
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
            <div class="engine-label"><span class="status-dot"></span> Thư viện cục bộ <span>V1</span></div>
        </aside>
        <div class="main-shell">
            <header class="topbar">
                <span>Image Intelligence <span class="breadcrumb-divider">/</span>
                    <strong>{{ viewNames[activeView] }}</strong>
                </span>
                <span class="local-badge"><span class="status-dot"></span> Xử lý cục bộ</span>
            </header>
            <main>
                <div v-show="activeView !== 'retrieval' || librarySettingsOpen" ref="libraryManager">
                    <div v-if="activeView === 'retrieval'" class="library-manager-heading"><h2>Quản lý thư viện ảnh</h2><button class="button secondary" @click="librarySettingsOpen = false">Thu gọn</button></div>
                    <LibraryPanel ref="libraryPanel" :busy="featureBusy" @current="current" @busy-change="libraryBusy = $event" @changed="libraryVersion++" />
                </div>
                <p v-if="libraryBusy && !librarySettingsOpen && activeView === 'retrieval'" class="search-library-loading" role="status"><span class="spinner" /> Đang chuẩn bị thư viện… <button class="text-button" @click="openLibrary">Xem tiến trình</button></p>
                <div :inert="libraryBusy">
                    <FaceIntelligence v-if="libraryReady && faceToolsVisited" :key="libraryVersion" v-show="activeView === 'faces'" tools-only :active="activeView === 'faces'" :shared-directory="directory" @busy-change="featureStates.faces = $event" />
                    <FolderScanner v-show="activeView === 'scan'" :collection="collection" :collection-version="collectionVersion" @busy-change="featureStates.scan = $event" />
                    <SearchWorkspace v-show="activeView === 'retrieval'" :active="activeView === 'retrieval'" :library-busy="libraryBusy" :directory="directory" :collection="collection" :library-version="libraryVersion" :collection-version="collectionVersion" @busy-change="featureStates.retrieval = $event" @open-library="openLibrary" />
                    <ImageCompare v-show="activeView === 'compare'" :library-version="libraryVersion" @busy-change="featureStates.compare = $event" />
                    <DuplicateScanner v-show="activeView === 'duplicates'" :collection="collection" :collection-version="collectionVersion" @busy-change="featureStates.duplicates = $event" @library-changed="afterCleanup" />
                </div>
            </main>
        </div>
    </div>
</template>
