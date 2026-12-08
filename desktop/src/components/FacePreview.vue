<script setup lang="ts">
import { convertFileSrc } from '@tauri-apps/api/core';
import { ref, watch } from 'vue';
import type { FaceResult } from '../faces';
const props = defineProps<{ result: FaceResult; selected: string[]; boxes: boolean; landmarks: boolean; confidence: boolean; indexes: boolean }>();
const failed = ref(false);
watch(() => props.result.id, () => { failed.value=false; });
defineEmits<{ select: [id: string] }>();
</script>
<template>
    <p v-if="failed" class="face-source-unavailable">Không mở được ảnh gốc. Hãy kiểm tra tệp hoặc chọn ảnh có định dạng trình xem hỗ trợ.</p>
    <svg v-else class="face-source" :viewBox="`0 0 ${result.width} ${result.height}`" role="group" aria-label="Ảnh và vị trí khuôn mặt">
        <image :href="convertFileSrc(result.source_path)" :width="result.width" :height="result.height" @error="failed=true" />
        <g v-for="face in result.faces" :key="face.id" :class="['face-overlay', { chosen: selected.includes(face.id), excluded: face.excluded }]"
            role="button" tabindex="0" :aria-label="`Chọn khuôn mặt ${face.index}`" :aria-pressed="selected.includes(face.id)"
            @click="$emit('select', face.id)" @keydown.enter.prevent="$emit('select', face.id)" @keydown.space.prevent="$emit('select', face.id)">
            <rect :x="face.bbox[0]" :y="face.bbox[1]" :width="face.bbox[2]" :height="face.bbox[3]" fill="transparent" :stroke="boxes || selected.includes(face.id) ? 'currentColor' : 'transparent'" stroke-width="2" vector-effect="non-scaling-stroke" />
            <template v-if="landmarks"><circle v-for="(point, i) in face.landmarks" :key="i" :cx="point[0]" :cy="point[1]" :r="Math.max(result.width / 350, 1.5)" fill="#ffb7a5" /></template>
            <text v-if="indexes || confidence" :x="face.bbox[0] + 2" :y="Math.max(face.bbox[1] - 5, result.height / 35)" :font-size="Math.max(result.width / 55, 10)" fill="currentColor" stroke="#111516" stroke-width="2" paint-order="stroke">{{ indexes ? `#${face.index} ` : '' }}{{ confidence ? face.confidence.toFixed(3) : '' }}</text>
        </g>
    </svg>
</template>
