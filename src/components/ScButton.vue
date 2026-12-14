<!--
 * ScButton —— sc 体系按钮。对齐旧 .btn 的视觉与尺寸，改用 sc-* 令牌。
 * type: default | primary | success | warning | danger | info
 * variant: solid（默认填充）| plain（浅底描边）| text（纯文字）
 * size: default | large | small ；支持 icon / round / circle / dashed / block / loading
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
    default: "solid",
    validator: (v) => ["solid", "plain", "text"].includes(v),
  },
  size: {
    type: String,
    default: "default",
    validator: (v) => ["default", "large", "small"].includes(v),
  },
  icon: { type: Boolean, default: false },
  round: { type: Boolean, default: false },
  circle: { type: Boolean, default: false },
  dashed: { type: Boolean, default: false },
  block: { type: Boolean, default: false },
  loading: { type: Boolean, default: false },
  disabled: { type: Boolean, default: false },
  nativeType: { type: String, default: "button" },
});

const classes = computed(() => [
  "sc-button",
  `sc-button--${props.type}`,
  `sc-button--${props.variant}`,
  {
    [`sc-button--${props.size}`]: props.size !== "default",
    "sc-button--icon": props.icon,
    "sc-button--round": props.round,
    "sc-button--circle": props.circle,
    "sc-button--dashed": props.dashed,
    "sc-button--block": props.block,
    "is-loading": props.loading,
  },
]);
</script>

<template>
  <button
    :type="nativeType"
    :class="classes"
    :disabled="disabled || loading"
    :aria-busy="loading || undefined"
    v-bind="$attrs"
  >
    <span v-if="loading" class="sc-button__spinner" aria-hidden="true" />
    <slot />
  </button>
</template>

<style scoped>
.sc-button {
  --btn-type: var(--sc-on-surface);
  --btn-strong: var(--sc-outline-strong);
  --btn-soft: var(--sc-hover);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: var(--sc-space-2);
  height: 32px;
  padding: 0 14px;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-sm);
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  font: inherit;
  font-size: var(--sc-font-md);
  white-space: nowrap;
  cursor: pointer;
  transition:
    background-color var(--sc-motion-fast) var(--sc-ease),
    border-color var(--sc-motion-fast) var(--sc-ease),
    color var(--sc-motion-fast) var(--sc-ease),
    filter var(--sc-motion-fast) var(--sc-ease),
    transform 0.1s var(--sc-ease);
}

.sc-button:not(:disabled):hover {
  border-color: var(--btn-strong);
  color: var(--btn-strong);
}
.sc-button:not(:disabled):active {
  border-color: var(--btn-strong);
  color: var(--btn-strong);
  transform: translateY(1px);
}

/* 类型色板 */
.sc-button--primary {
  --btn-type: var(--sc-primary);
  --btn-strong: var(--sc-primary-strong);
  --btn-soft: var(--sc-primary-soft);
}
.sc-button--success {
  --btn-type: var(--sc-success);
  --btn-strong: var(--sc-success);
  --btn-soft: var(--sc-success-soft);
}
.sc-button--warning {
  --btn-type: var(--sc-warning);
  --btn-strong: var(--sc-warning);
  --btn-soft: var(--sc-warning-soft);
}
.sc-button--danger {
  --btn-type: var(--sc-error);
  --btn-strong: var(--sc-error);
  --btn-soft: var(--sc-error-soft);
}
.sc-button--info {
  --btn-type: var(--sc-on-surface-hint);
  --btn-strong: var(--sc-on-surface-variant);
  --btn-soft: var(--sc-hover);
}

/* solid 填充 */
.sc-button--solid.sc-button--default {
  /* default 保持描边白底，与旧 .btn 一致 */
}
.sc-button--solid:not(.sc-button--default) {
  border-color: var(--btn-type);
  background: var(--btn-type);
}
.sc-button--solid.sc-button--primary {
  color: var(--sc-on-primary);
}
.sc-button--solid:not(.sc-button--default):not(.sc-button--primary):not(:disabled):hover,
.sc-button--solid:not(.sc-button--default):not(.sc-button--primary):not(:disabled):active {
  border-color: transparent;
  color: #fff;
  filter: brightness(0.9);
}

/* plain 浅底描边 */
.sc-button--plain {
  border-color: var(--btn-type);
  background: var(--btn-soft);
  color: var(--btn-type);
}
.sc-button--plain:not(:disabled):hover,
.sc-button--plain:not(:disabled):active {
  border-color: var(--btn-strong);
  color: var(--btn-strong);
  filter: none;
}

/* text 纯文字 */
.sc-button--text {
  border-color: transparent;
  background: transparent;
  color: var(--btn-type);
}
.sc-button--text:not(:disabled):hover,
.sc-button--text:not(:disabled):active {
  border-color: transparent;
  background: var(--btn-soft);
}

/* 尺寸 */
.sc-button--large {
  height: 40px;
  min-height: 40px;
  padding: 0 20px;
  font-size: var(--sc-font-lg);
}
.sc-button--small {
  height: 26px;
  min-height: 26px;
  padding: 0 10px;
  border-radius: var(--sc-radius-xs);
  font-size: var(--sc-font-xs);
}

/* 形状 */
/* 图标按钮：等宽方形、无文字内边距，对齐旧 .icon-btn 的 30px / 6px 圆角 */
.sc-button--icon {
  gap: 0;
  width: 30px;
  min-width: 30px;
  height: 30px;
  min-height: 30px;
  padding: 0;
  border-radius: var(--sc-radius-sm);
  color: var(--sc-on-surface-variant);
}
.sc-button--icon:not(:disabled):hover,
.sc-button--icon:not(:disabled):active {
  border-color: var(--sc-primary);
  color: var(--sc-on-surface);
}
/* text 变体下保持无边框，只由 --btn-soft 提供 hover 底色 */
.sc-button--icon.sc-button--text:not(:disabled):hover,
.sc-button--icon.sc-button--text:not(:disabled):active {
  border-color: transparent;
}

.sc-button--round {
  border-radius: var(--sc-radius-pill);
}
.sc-button--dashed {
  border-style: dashed;
}
.sc-button--circle {
  gap: 0;
  width: 32px;
  min-width: 32px;
  height: 32px;
  min-height: 32px;
  padding: 0;
  border-radius: 50%;
}
.sc-button--circle.sc-button--large {
  width: 40px;
  min-width: 40px;
  height: 40px;
  min-height: 40px;
}
.sc-button--circle.sc-button--small {
  width: 26px;
  min-width: 26px;
  height: 26px;
  min-height: 26px;
}
.sc-button--block {
  display: flex;
  width: 100%;
}

/* 图标尺寸 */
.sc-button :deep(svg) {
  flex: none;
  width: 16px;
  height: 16px;
}
.sc-button--large :deep(svg) {
  width: 18px;
  height: 18px;
}
.sc-button--small :deep(svg) {
  width: 14px;
  height: 14px;
}

/* 加载态 */
.sc-button.is-loading {
  cursor: wait;
  pointer-events: none;
  user-select: none;
}
.sc-button__spinner {
  display: block;
  flex: none;
  width: 1em;
  height: 1em;
  border: 2px solid currentColor;
  border-right-color: transparent;
  border-radius: 50%;
  animation: sc-button-spin 0.75s linear infinite;
}
@keyframes sc-button-spin {
  to {
    transform: rotate(360deg);
  }
}

.sc-button:disabled {
  cursor: not-allowed;
  opacity: var(--sc-disabled-opacity);
  filter: none;
}
</style>
