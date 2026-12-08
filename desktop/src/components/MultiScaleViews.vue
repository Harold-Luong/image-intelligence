<script setup lang="ts">
import { ref, watch } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { viewNames, type ImageView } from '../multiscale';
const props = defineProps<{ path: string; views: ImageView[]; title: string }>();
interface Preview { view: ImageView; png: number[]; geometry: { source_region: number[]; resized_size: number[]; resized_crop: number[] | null; padding: number[] } }
const previews = ref<(Preview & { url: string })[]>([]);
const error = ref(''); const loading = ref(false);
let generation = 0;
watch(() => props.path, async path => {
    const id = ++generation; previews.value = []; error.value = '';
    if (!path) return;
    loading.value = true;
    try {
        const values = await invoke<Preview[]>('image_view_previews', { imagePath: path });
        if (id !== generation) return;
        previews.value = values.map(value => {
            let binary = '';
            for (let i = 0; i < value.png.length; i += 8192) binary += String.fromCharCode(...value.png.slice(i, i + 8192));
            return { ...value, url: `data:image/png;base64,${btoa(binary)}` };
        });
    } catch (e) { if (id === generation) error.value = String(e); }
    finally { if (id === generation) loading.value = false; }
}, { immediate: true });
</script>

<template>
    <section class="view-previews" :aria-label="title">
        <h3>{{ title }}</h3>
        <p v-if="loading" role="status">Đang tạo vùng xem trước…</p>
        <p v-if="error" role="alert">{{ error }}</p>
        <div class="view-preview-grid">
            <figure v-for="item in previews.filter(p => views.includes(p.view))" :key="item.view">
                <img :src="item.url" :alt="`${title}: ${viewNames[item.view]}`" width="224" height="224" />
                <figcaption><strong>{{ viewNames[item.view] }}</strong>
                    <details><summary>Thông tin vùng ảnh</summary>
                    <span>Vùng gốc x/y/w/h: {{ item.geometry.source_region.join(' / ') }}</span>
                    <span v-if="item.geometry.resized_crop">Cắt sau resize {{ item.geometry.resized_size.join(' × ') }}: {{ item.geometry.resized_crop.join(' / ') }}</span>
                    <span v-else>Resize {{ item.geometry.resized_size.join(' × ') }} · Đệm L/T/R/B: {{ item.geometry.padding.join(' / ') }}</span>
                    </details>
                </figcaption>
            </figure>
        </div>
    </section>
</template>
