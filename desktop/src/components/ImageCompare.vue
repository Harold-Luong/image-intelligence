<script setup lang="ts">
import { ref, watch } from "vue";
import { invoke, convertFileSrc } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import AppIcon from "./AppIcon.vue";
const props = defineProps<{ libraryVersion?: number }>();
const emit = defineEmits<{ 'busy-change': [busy: boolean] }>();
const images = ref({ a: "", b: "" });
const slots = [{ key: "a", label: "Ảnh A", hint: "Chọn ảnh làm mốc so sánh" },
    { key: "b", label: "Ảnh B", hint: "Chọn ảnh bạn muốn đối chiếu" }] as const;
const score = ref<number | null>(null);
const loading = ref(false);
const error = ref("");
const elapsed = ref(0);
const libraryNotice = ref(false);
watch(loading, (value) => emit('busy-change', value), { flush: 'sync' });
watch(() => props.libraryVersion, () => {
    libraryNotice.value = !!(images.value.a || images.value.b);
    images.value = { a: '', b: '' };
    score.value = null;
    error.value = '';
});

async function selectImage(target: "a" | "b") {
    if (loading.value) return;
    try {
        const selected = await open({ multiple: false, directory: false,
            filters: [{ name: "Ảnh", extensions: ["jpg", "jpeg", "png", "webp", "bmp"] }] });
        if (typeof selected !== "string") return;
        images.value[target] = selected;
        libraryNotice.value = false;
        score.value = null;
        error.value = "";
    } catch (e) { error.value = String(e); }
}

async function compareImages() {
    if (!images.value.a || !images.value.b || loading.value) return;
    loading.value = true;
    error.value = "";
    score.value = null;
    const start = performance.now();
    try {
        score.value = await invoke<number>("compare_images", { imageA: images.value.a, imageB: images.value.b });
    } catch (e) { error.value = String(e); }
    finally { elapsed.value = performance.now() - start; loading.value = false; }
}
</script>
<template>
    <section class="page compare-page" aria-labelledby="compare-heading">
        <div class="page-heading">
            <div><p class="eyebrow">ĐỐI CHIẾU TRỰC QUAN</p><h1 id="compare-heading">So sánh hai ảnh.</h1>
                <p>Đo mức độ tương đồng về nội dung và bố cục giữa hai ảnh.</p></div>
            <span class="page-number">02 / SO SÁNH</span>
        </div>
        <div class="compare-grid">
            <article v-for="slot in slots" :key="slot.key" class="panel compare-card">
                <div class="card-heading"><h2>{{ slot.label }}</h2><span class="badge">{{ slot.key.toUpperCase() }}</span></div>
                <button class="image-picker" :class="{ filled: images[slot.key] }" :disabled="loading"
                    :aria-label="`Chọn ${slot.label}`" @click="selectImage(slot.key)">
                    <img v-if="images[slot.key]" :src="convertFileSrc(images[slot.key])" :alt="slot.label" />
                    <template v-else><span class="empty-icon"><AppIcon name="image" :size="32" /></span>
                        <strong>{{ slot.hint }}</strong><span>Nhấn để chọn ảnh</span></template>
                </button>
                <div class="compare-file"><span class="truncate" :title="images[slot.key]">
                    {{ images[slot.key].split(/[\\/]/).pop() || 'JPG, PNG, WebP, BMP' }}</span>
                    <button v-if="images[slot.key]" class="text-button" :disabled="loading" @click="selectImage(slot.key)">Đổi ảnh</button>
                </div>
            </article>
        </div>
        <p v-if="libraryNotice" class="notice-banner" role="status">Hãy chọn lại ảnh sau khi dọn bản trùng để tránh dùng đường dẫn đã mất.</p>
        <div class="compare-actions"><span><AppIcon name="shield" :size="16" /> Ảnh gốc được giữ nguyên.</span>
            <button class="button primary" :disabled="!images.a || !images.b || loading" @click="compareImages">
                <span v-if="loading" class="spinner"></span><AppIcon v-else name="compare" />
                {{ loading ? 'Đang so sánh…' : 'So sánh hai ảnh' }}</button>
        </div>
        <p v-if="error" class="error-banner" role="alert">{{ error }}</p>
        <section v-if="score !== null" class="comparison-result panel" aria-live="polite">
            <div><p class="eyebrow">ĐỘ TƯƠNG ĐỒNG COSINE</p><strong class="big-score">{{ score.toFixed(6) }}</strong>
                <div class="score-track"><span :style="{ width: `${(score + 1) * 50}%` }"></span></div>
                <div class="range-labels"><span>−1</span><span>1</span></div></div>
            <div><h2>{{ score >= 0.95 ? 'Tương đồng rất cao' : score >= 0.8 ? 'Tương đồng cao' : score >= 0.65 ? 'Tương đồng vừa phải' : 'Tương đồng thấp' }}</h2>
                <p>Điểm càng gần 1, đặc trưng thị giác càng giống nhau. Đây không phải xác suất hai ảnh trùng khớp.</p>
                <span class="badge"><AppIcon name="clock" :size="14" /> {{ (elapsed / 1000).toFixed(2) }} giây</span></div>
        </section>
        <div v-else-if="!loading" class="compare-tip"><AppIcon name="spark" />
            <p>Chọn đủ hai ảnh để bắt đầu. Kết quả giúp bạn đối chiếu nhanh trước khi quét cả thư mục.</p></div>
        <p v-if="loading" class="muted" role="status">Đang phân tích hai ảnh trên máy của bạn…</p>
    </section>
</template>
