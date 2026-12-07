<script setup lang="ts">
import { ref } from "vue";
import AppIcon from "./components/AppIcon.vue";
import FolderScanner from "./components/FolderScanner.vue";
import ImageCompare from "./components/ImageCompare.vue";
import DuplicateScanner from "./components/DuplicateScanner.vue";
import ImageRetrieval from "./components/ImageRetrieval.vue";
import "./styles.css";
const activeView = ref<"scan" | "compare" | "duplicates" | "retrieval">("scan");
const busy = ref(false);
const libraryVersion = ref(0);
const collectionVersion = ref(0);
const retrievalIndexVersion = ref(0);
const viewNames = { scan: 'Quét thư mục', compare: 'So sánh ảnh', duplicates: 'Ảnh trùng lặp', retrieval: 'Tìm ảnh tương đồng' };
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
                    <AppIcon name="search" /> <span>Tìm ảnh tương đồng</span>
                </button>
                <button :class="['nav-item', { active: activeView === 'scan' }]"
                    :aria-pressed="activeView === 'scan'" :disabled="busy" @click="activeView = 'scan'">
                    <AppIcon name="grid" /> <span>Quét thư mục</span>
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
            <div class="engine-label"><span class="status-dot"></span> DINOv2-Small <span>384D</span></div>
        </aside>
        <div class="main-shell">
            <header class="topbar">
                <span>Image Intelligence <span class="breadcrumb-divider">/</span>
                    <strong>{{ viewNames[activeView] }}</strong>
                </span>
                <span class="local-badge"><span class="status-dot"></span> Xử lý cục bộ</span>
            </header>
            <main>
                <FolderScanner v-show="activeView === 'scan'" :library-version="libraryVersion" :collection-version="retrievalIndexVersion" @busy-change="busy = $event" @collection-changed="collectionVersion++" />
                <ImageRetrieval v-show="activeView === 'retrieval'" :library-version="libraryVersion" :collection-version="collectionVersion" @busy-change="busy = $event" @indexed="retrievalIndexVersion++" />
                <ImageCompare v-show="activeView === 'compare'" :library-version="libraryVersion" @busy-change="busy = $event" />
                <DuplicateScanner v-show="activeView === 'duplicates'" @busy-change="busy = $event" @library-changed="libraryVersion++" />
            </main>
        </div>
    </div>
</template>
