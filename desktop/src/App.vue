<script setup lang="ts">
import { ref } from "vue";
import { invoke, convertFileSrc } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import FolderScanner from "./components/FolderScanner.vue";

const imageA = ref("");
const imageB = ref("");

const score = ref<number | null>(null);
const loading = ref(false);
const error = ref("");
const elapsed = ref(0);

async function selectImage(target: "a" | "b") {
    try {
        const selected = await open({
            multiple: false,
            directory: false,
            filters: [
                {
                    name: "Images",
                    extensions: ["jpg", "jpeg", "png", "webp", "bmp"],
                },
            ],
        });

        if (typeof selected !== "string") return;

        if (target === "a") {
            imageA.value = selected;
        } else {
            imageB.value = selected;
        }

        score.value = null;
        error.value = "";
    } catch (e) {
        error.value = String(e);
    }
}

async function compareImages() {
    if (!imageA.value || !imageB.value || loading.value) {
        return;
    }

    loading.value = true;
    error.value = "";
    score.value = null;

    const start = performance.now();

    try {
        score.value = await invoke<number>("compare_images", {
            imageA: imageA.value,
            imageB: imageB.value,
        });
    } catch (e) {
        error.value = String(e);
    } finally {
        elapsed.value = performance.now() - start;
        loading.value = false;
    }
}
</script>

<template>
    <main class="container">
        <header>
            <h1>DINOv2 Image Engine</h1>
            <p>Local AI Image Similarity</p>
        </header>

        <section class="model-info">
            DINOv2-Small ONNX · 384D
        </section>

        <div class="image-grid">
            <div class="image-card">
                <h2>Image A</h2>
                <div class="preview">
                    <img v-if="imageA" :src="convertFileSrc(imageA)" alt="Image A" />
                    <span v-else>No image selected</span>
                </div>
                <button :disabled="loading" @click="selectImage('a')">
                    Select Image A
                </button>

                <p class="path">
                    {{ imageA || "No image selected" }}
                </p>
            </div>

            <div class="image-card">
                <h2>Image B</h2>
                <div class="preview">
                    <img v-if="imageB" :src="convertFileSrc(imageB)" alt="Image B" />
                    <span v-else>No image selected</span>
                </div>
                <button :disabled="loading" @click="selectImage('b')">
                    Select Image B
                </button>

                <p class="path">
                    {{ imageB || "No image selected" }}
                </p>
            </div>
        </div>

        <button class="compare-button" :disabled="!imageA || !imageB || loading" @click="compareImages">
            {{ loading ? "Processing..." : "Compare Images" }}
        </button>

        <section v-if="score !== null" class="result">
            <p>Cosine Similarity</p>

            <div class="score">
                {{ score.toFixed(6) }}
            </div>

            <progress :value="(score + 1) / 2" max="1" />

            <p>Execution time: {{ elapsed.toFixed(2) }} ms</p>
        </section>

        <p v-if="error" class="error">{{ error }}</p>
        <FolderScanner />
    </main>
</template>

<style>
* {
    box-sizing: border-box;
}

body {
    margin: 0;
    background: #111827;
    color: #f3f4f6;
    font-family: "Segoe UI", sans-serif;
}

.container {
    max-width: 1100px;
    margin: auto;
    padding: 32px;
}

header p {
    color: #9ca3af;
}

.model-info {
    padding: 16px;
    margin: 24px 0;
    background: #1f2937;
    border-radius: 10px;
    color: #93c5fd;
}

.image-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
}

.image-card {
    min-height: 180px;
    background: #1f2937;
    padding: 24px;
    border-radius: 12px;
}

.preview {
    width: 100%;
    height: 320px;
    background: #0b1220;
    border-radius: 8px;
    margin-bottom: 16px;
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
}

.preview img {
    width: 100%;
    height: 100%;
    object-fit: contain;
}

.preview span {
    color: #64748b;
    font-size: 14px;
}

.path {
    color: #9ca3af;
    font-size: 13px;
    overflow-wrap: anywhere;
}

button {
    padding: 12px 20px;
    border: none;
    border-radius: 8px;
    background: #374151;
    color: white;
    cursor: pointer;
}

button:disabled {
    opacity: 0.5;
    cursor: not-allowed;
}

.compare-button {
    width: 100%;
    background: #2563eb;
    margin-top: 20px;
}

.result {
    text-align: center;
    background: #1f2937;
    border-radius: 12px;
    margin-top: 24px;
    padding: 24px;
}

.score {
    font-size: 48px;
    font-weight: 700;
    color: #60a5fa;
}

progress {
    width: 100%;
    margin: 20px 0;
    accent-color: #60a5fa;
}

.error {
    color: #f87171;
    overflow-wrap: anywhere;
}
</style>
