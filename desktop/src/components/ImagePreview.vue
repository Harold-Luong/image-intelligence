<script setup lang="ts">
import { ref, watch } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import AppIcon from "./AppIcon.vue";
const props = defineProps<{ path: string }>();
const emit = defineEmits<{ close: [] }>();
const dialog = ref<HTMLDialogElement>();
watch(() => props.path, (path) => {
    if (path && !dialog.value?.open) dialog.value?.showModal();
    if (!path && dialog.value?.open) dialog.value.close();
}, { flush: "post" });
</script>
<template>
    <dialog ref="dialog" class="image-dialog" aria-label="Xem ảnh" @close="emit('close')"
        @click="($event.target === dialog) && dialog?.close()">
        <div class="preview-toolbar">
            <span :title="path">{{ path.split(/[\\/]/).pop() }}</span>
            <button class="icon-button" aria-label="Đóng ảnh" autofocus @click="dialog?.close()"><AppIcon name="close" /></button>
        </div>
        <img v-if="path" :src="convertFileSrc(path)" :alt="path.split(/[\\/]/).pop()" />
    </dialog>
</template>
