<script setup lang="ts">
import { onMounted, ref, watch } from 'vue';
import { invoke } from '@tauri-apps/api/core';
const props = defineProps<{ busy: boolean }>();
interface Status {
    candidates: number; detection_sets: number; embeddings: number; locations: number; strict_verification: boolean;
    counters: { processed_hits: number; candidate_hits: number; yunet_inferences: number; embedding_hits: number; sface_inferences: number; artifacts_written: number };
}
const status = ref<Status | null>(null);
const strict = ref(false);
const error = ref('');
const loading = ref(false);
async function refresh() {
    if (props.busy || loading.value) return;
    loading.value = true;
    try { status.value = await invoke<Status | null>('face_cache_status'); strict.value = status.value?.strict_verification ?? false; error.value = ''; }
    catch (e) { error.value = String(e); }
    finally { loading.value = false; }
}
async function verification(event: Event) {
    const checked = (event.target as HTMLInputElement).checked;
    try { await invoke('set_face_cache_verification', { strict: checked }); strict.value = checked; error.value = ''; }
    catch (e) { error.value = String(e); (event.target as HTMLInputElement).checked = strict.value; }
}
onMounted(refresh);
watch(() => props.busy, value => { if (!value) void refresh(); });
</script>

<template>
    <details class="panel face-advanced face-cache-settings">
        <summary>Dữ liệu đã lưu và kiểm tra tệp</summary>
        <p class="field-note">Ứng dụng giữ dữ liệu phân tích trên máy để những lần tìm sau nhanh hơn, kể cả khi mở lại ứng dụng.</p>
        <details class="face-advanced"><summary>Thống kê kỹ thuật về bộ nhớ đệm</summary>
        <p v-if="status" class="field-note">{{ status.locations }} vị trí ảnh · {{ status.detection_sets }} kết quả phát hiện · {{ status.embeddings }} vector khuôn mặt · {{ status.candidates }} vùng ứng viên.</p>
        <p v-if="status" class="field-note">Trong phiên này: {{ status.counters.processed_hits }} lần dùng lại kết quả ảnh, {{ status.counters.candidate_hits }} lần dùng lại ứng viên, {{ status.counters.embedding_hits }} lần dùng lại vector. Số lần chạy YuNet: {{ status.counters.yunet_inferences }}; SFace: {{ status.counters.sface_inferences }}.</p>
        </details>
        <label><input type="checkbox" :checked="strict" :disabled="busy || loading" @change="verification" /> Kiểm tra kỹ nội dung tệp mỗi lần quét</label>
        <p class="field-note">Mặc định kiểm tra kích thước và thời gian sửa file. Bật kiểm tra nội dung nếu file có thể thay đổi mà vẫn giữ các thuộc tính này. Đổi ngưỡng sẽ dùng lại dữ liệu tương thích; chỉ phân tích phần còn thiếu.</p>
        <button class="button secondary" :disabled="busy || loading" @click="refresh">Cập nhật thống kê</button>
        <p v-if="error" class="error-banner" role="alert">{{ error }}</p>
    </details>
</template>
