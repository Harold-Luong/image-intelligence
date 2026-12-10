<script setup lang="ts">
const value = defineModel<number>({ required: true });
defineProps<{ id: string; label: string; help: string; disabled?: boolean }>();
</script>

<template>
  <div class="face-similarity-control">
    <div class="face-panel-heading">
      <label :for="id">{{ label }}</label
      ><output :for="id" class="badge">{{ value.toFixed(3) }}</output>
    </div>
    <input
      :id="id"
      v-model.number="value"
      type="range"
      min="0"
      max="1"
      step="0.001"
      :disabled="disabled"
      :aria-describedby="`${id}-help`"
    />
    <div class="range-labels">
      <span>Tìm rộng hơn</span><span>Chỉ giữ mặt giống hơn</span>
    </div>
    <p :id="`${id}-help`" class="field-note">{{ help }}</p>
    <details class="face-score-help">
      <summary>Con số này có nghĩa gì?</summary>
      <p class="field-note">
        Đây là điểm giống nhau tối th
        không phải phần trăm hay xác nhận cùng một người.
      </p>
    </details>
  </div>
</template>
