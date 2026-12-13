<!--
 * ScCard —— sc 体系卡片。对齐旧 .card，提供 #header / 默认 / #footer 槽。
 * hoverable 开启悬停抬升；clickable 由 $attrs 透传 @click 时自动加手型。
 -->
<script setup>
defineProps({
  hoverable: { type: Boolean, default: false },
});
</script>

<template>
  <div
    class="sc-card"
    :class="{ 'sc-card--hoverable': hoverable }"
    v-bind="$attrs"
  >
    <header v-if="$slots.header" class="sc-card__header"><slot name="header" /></header>
    <div class="sc-card__body"><slot /></div>
    <footer v-if="$slots.footer" class="sc-card__footer"><slot name="footer" /></footer>
  </div>
</template>

<style scoped>
.sc-card {
  display: flex;
  flex-direction: column;
  gap: var(--sc-space-1);
  padding: var(--sc-space-4);
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-md);
  background: var(--sc-surface);
  transition: box-shadow var(--sc-motion-base) var(--sc-ease),
    border-color var(--sc-motion-base) var(--sc-ease);
}
.sc-card--hoverable:hover {
  border-color: var(--sc-primary-border);
  box-shadow: var(--sc-shadow-md);
}
.sc-card__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--sc-space-2);
}
.sc-card__body {
  display: flex;
  flex-direction: column;
  gap: var(--sc-space-1);
  min-width: 0;
}
.sc-card__footer {
  display: flex;
  align-items: center;
  gap: var(--sc-space-2);
  margin-top: var(--sc-space-1);
}
</style>
