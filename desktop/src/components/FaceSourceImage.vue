<script setup lang="ts">
import { ref, watch } from 'vue';
import { convertFileSrc } from '@tauri-apps/api/core';
defineOptions({ inheritAttrs: false });
const props = defineProps<{ path: string; alt: string }>();
const failed = ref(false);
watch(() => props.path, () => { failed.value=false; });
</script>
<template>
    <img v-if="!failed" v-bind="$attrs" :src="convertFileSrc(path)" :alt="alt" @error="failed=true" />
    <span v-else class="face-source-unavailable" role="img" :aria-label="`Không mở được ảnh: ${alt}`">Không mở được ảnh gốc. Tệp có thể đã bị di chuyển, xóa hoặc thuộc định dạng trình xem chưa hỗ trợ. Hãy kiểm tra nguồn và quét lại.</span>
</template>
