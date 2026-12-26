<!--
 * ScTag —— sc 体系标签/徽标。对齐旧 .chip 的视觉，语义与状态色走 sc 令牌。
 * type: default | primary | success | warning | danger | info
 * variant: soft（默认浅底）| solid（填充）| outline（描边）
 -->
<script setup>
import { computed } from "vue";

const props = defineProps({
  type: {
    type: String,
    default: "default",
    validator: (v) =>
      ["default", "primary", "success", "warning", "danger", "info"].includes(v),
  },
  variant: {
    type: String,
    default: "soft",
    validator: (v) => ["soft", "solid", "outline"].includes(v),
  },
  round: { type: Boolean, default: true },
});

const classes = computed(() => [
  "sc-tag",
  `sc-tag--${props.type}`,
  `sc-tag--${props.variant}`,
  { "sc-tag--round": props.round },
]);
</script>

<template>
  <span :class="classes">
    <slot />
  </span>
</template>

<style scoped>
.sc-tag {
  --tag-color: var(--sc-on-surface-variant);
  --tag-soft: var(--sc-hover);
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 22px;
  padding: 0 8px;
  border: 1px solid transparent;
  background: var(--tag-soft);
  color: var(--tag-color);
  font-size: var(--sc-font-xs);
  line-height: 1;
  white-space: nowrap;
}
.sc-tag--round {
  border-radius: var(--sc-radius-pill);
}

.sc-tag--primary {
  --tag-color: var(--sc-primary);
  --tag-soft: var(--sc-primary-soft);
  --tag-on: var(--sc-on-primary);
}
.sc-tag--success {
  --tag-color: var(--sc-success);
  --tag-soft: var(--sc-success-soft);
  --tag-on: var(--sc-on-success);
}
.sc-tag--warning {
  --tag-color: var(--sc-warning);
  --tag-soft: var(--sc-warning-soft);
  --tag-on: var(--sc-on-warning);
}
.sc-tag--danger {
  --tag-color: var(--sc-error);
  --tag-soft: var(--sc-error-soft);
  --tag-on: var(--sc-on-error);
}
.sc-tag--info {
  --tag-color: var(--sc-on-surface-hint);
  --tag-soft: var(--sc-hover);
  --tag-on: var(--sc-on-info);
}

.sc-tag--solid {
  background: var(--tag-color);
  color: var(--tag-on);
}
.sc-tag--outline {
  border-color: var(--tag-color);
  background: transparent;
}
</style>
