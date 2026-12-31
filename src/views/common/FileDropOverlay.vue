<!-- 拖拽投放提示层：仅桌面端有拖放能力，显示在页面顶部覆盖整个可视区。 -->
<script setup>
defineProps({
  visible: { type: Boolean, default: false },
  hint: { type: String, default: "" },
});
</script>

<template>
  <div v-if="visible" class="drop-overlay" aria-hidden="true">
    <div class="drop-overlay__card">
      <p class="drop-overlay__text">{{ hint || $t("files.upload.dropHint") }}</p>
    </div>
  </div>
</template>

<style scoped>
.drop-overlay {
  position: fixed;
  inset: 0;
  z-index: 120;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: var(--sc-space-4);
  background: color-mix(in srgb, var(--sc-overlay) 70%, transparent);
  pointer-events: none;
}

.drop-overlay__card {
  padding: var(--sc-space-5) var(--sc-space-6);
  border: 2px dashed var(--sc-primary);
  border-radius: var(--sc-radius-lg);
  background: var(--sc-surface);
  box-shadow: var(--sc-shadow-lg);
}

.drop-overlay__text {
  margin: 0;
  color: var(--sc-on-surface);
  font-size: 14px;
}
</style>
