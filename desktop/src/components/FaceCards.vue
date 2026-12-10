<script setup lang="ts">
import { convertFileSrc } from '@tauri-apps/api/core';
import type { ProcessedFace } from '../faces';
withDefaults(defineProps<{ faces: ProcessedFace[]; selected: string[]; mode?: string; disabled?: boolean }>(), { mode: 'thumbnail', disabled: false });
defineEmits<{ select: [id: string]; exclude: [face: ProcessedFace] }>();
</script>
<template>
    <div class="face-cards">
        <article v-for="face in faces" :key="face.id" :class="['face-card', { chosen: selected.includes(face.id), excluded: face.excluded }]">
            <button class="face-card-select" :disabled="disabled" :aria-pressed="selected.includes(face.id)" @click="$emit('select', face.id)">
                <span class="face-card-images">
                    <img v-if="mode !== 'aligned' && face.thumbnail_path" :src="convertFileSrc(face.thumbnail_path)" :alt="`Khuôn mặt ${face.index}, ảnh cắt`" loading="lazy" />
                    <img v-if="mode !== 'thumbnail' && face.aligned_path" :src="convertFileSrc(face.aligned_path)" :alt="`Khuôn mặt ${face.index}, ảnh đã chỉnh thẳng`" loading="lazy" />
                </span>
                <strong>Khuôn mặt #{{ face.index }} {{ selected.includes(face.id) ? '✓' : '' }}</strong>
                <small>{{ face.excluded ? 'Đã bỏ qua khi so sánh' : selected.includes(face.id) ? 'Đang chọn' : 'Bấm để chọn' }}</small>
            </button>
            <details class="face-card-info"><summary>Thông tin khuôn mặt</summary><p>Điểm xác định là mặt: {{ face.confidence.toFixed(3) }}. Điểm này không đo mức giống với mặt khác.</p><p>{{ Math.round(face.bbox[2]) }} × {{ Math.round(face.bbox[3]) }} px · {{ face.embedding_ready ? 'Đã chuẩn bị so sánh' : 'Sẽ chuẩn bị khi so sánh' }}</p></details>
            <p v-if="face.error" class="face-card-error">{{ face.error }}</p>
            <button class="text-button" :disabled="disabled || !!face.error" @click="$emit('exclude', face)">{{ face.excluded ? 'Khôi phục' : 'Loại khỏi so sánh' }}</button>
        </article>
    </div>
</template>
