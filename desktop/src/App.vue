<script setup lang="ts">
import { computed, nextTick, ref } from "vue";
import type { CollectionInfo } from './library';
import LibraryPanel from './components/LibraryPanel.vue';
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
const libraryReady = ref(false);
const busy = computed(() => featureBusy.value || libraryBusy.value);
const collection = ref<CollectionInfo | null>(null);
const directory = ref('');
const libraryVersion = ref(0);
const collectionVersion = ref(0);
const libraryPanel = ref<InstanceType<typeof LibraryPanel>>();
const viewNames = { scan: 'Nhóm ảnh giống nhau', compare: 'So sánh ảnh', duplicates: 'Ảnh trùng lặp', retrieval: 'Tìm ảnh giống mẫu', faces: 'Khuôn mặt' };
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
                <LibraryPanel ref="libraryPanel" :busy="featureBusy" @current="current" @busy-change="libraryBusy = $event" @changed="libraryVersion++" />
                <div :inert="libraryBusy">
                    <FaceIntelligence v-if="libraryReady" :key="libraryVersion" v-show="activeView === 'faces'" :active="activeView === 'faces'" :shared-directory="directory" @busy-change="featureBusy = $event" />
                    <FolderScanner v-show="activeView === 'scan'" :collection="collection" :collection-version="collectionVersion" @busy-change="featureBusy = $event" />
                    <ImageRetrieval v-show="activeView === 'retrieval'" :collection="collection" :library-version="libraryVersion" :collection-version="collectionVersion" @busy-change="featureBusy = $event" />
                    <ImageCompare v-show="activeView === 'compare'" :library-version="libraryVersion" @busy-change="featureBusy = $event" />
                    <DuplicateScanner v-show="activeView === 'duplicates'" :collection="collection" :collection-version="collectionVersion" @busy-change="featureBusy = $event" @library-changed="afterCleanup" />
                </div>
            </main>
        </div>
    </div>
</template>
