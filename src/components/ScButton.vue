<!--
 * ScButton —— sc 体系按钮。对齐旧 .btn 的视觉与尺寸，改用 sc-* 令牌。
 * type: default | primary | success | warning | danger | info
 * variant: solid（默认填充）| plain（浅底描边）| text（纯文字）| link（行内链接）| on-primary（主色底透明圆形）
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
    validator: (v) => ["solid", "plain", "text", "link", "on-primary"].includes(v),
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
  /* 实心填充时的前景色：彩色类型各自覆盖为与其背景成对比的颜色 */
  --btn-on: var(--sc-on-surface);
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
    box-shadow var(--sc-motion-fast) var(--sc-ease),
    color var(--sc-motion-fast) var(--sc-ease),
    filter var(--sc-motion-fast) var(--sc-ease),
    transform 0.1s var(--sc-ease);
}

/* 描边按钮的 hover：边框与文字转主题色，底色铺一层浅主题色，反馈比单纯变灰明显 */
.sc-button:not(:disabled):hover {
  border-color: var(--sc-primary);
  color: var(--sc-primary);
  background: var(--sc-primary-soft);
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
  --btn-on: var(--sc-on-primary);
}
.sc-button--success {
  --btn-type: var(--sc-success);
  --btn-strong: var(--sc-success);
  --btn-soft: var(--sc-success-soft);
  --btn-on: var(--sc-on-success);
}
.sc-button--warning {
  --btn-type: var(--sc-warning);
  --btn-strong: var(--sc-warning);
  --btn-soft: var(--sc-warning-soft);
  --btn-on: var(--sc-on-warning);
}
.sc-button--danger {
  --btn-type: var(--sc-error);
  --btn-strong: var(--sc-error);
  --btn-soft: var(--sc-error-soft);
  --btn-on: var(--sc-on-error);
}
.sc-button--info {
  --btn-type: var(--sc-info);
  --btn-strong: var(--sc-on-surface-variant);
  --btn-soft: var(--sc-hover);
  --btn-on: var(--sc-on-info);
}

/* solid 填充 */
.sc-button--solid.sc-button--default {
  /* default 保持描边白底，与旧 .btn 一致 */
}
.sc-button--solid:not(.sc-button--default) {
  border-color: var(--btn-type);
  background: var(--btn-type);
  color: var(--btn-on);
}
/* 实心彩色按钮：文字色与填充色保持对比，鼠标经过只压暗背景 */
.sc-button--solid:not(.sc-button--default):not(:disabled):hover {
  border-color: var(--btn-type);
  background: var(--btn-type);
  color: var(--btn-on);
  filter: brightness(0.88);
}
.sc-button--solid:not(.sc-button--default):not(:disabled):active {
  border-color: var(--btn-type);
  background: var(--btn-type);
  color: var(--btn-on);
  filter: brightness(0.78);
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
  /* 浅底按钮沿用类型色浅底，靠加粗描边提高辨识度（基类的主题色底色在这里不适用） */
  background: var(--btn-soft);
  box-shadow: inset 0 0 0 1px var(--btn-strong);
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
  /* 文字按钮必须重申类型色，否则会继承基类 hover 的主题色（危险按钮会变蓝） */
  color: var(--btn-strong);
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
/* large 图标按钮与 large ScInput 等高（40px），避免同组拼合时高低不齐 */
.sc-button--icon.sc-button--large {
  width: 40px;
  min-width: 40px;
  height: 40px;
  min-height: 40px;
}
.sc-button--icon:not(:disabled):hover,
.sc-button--icon:not(:disabled):active {
  border-color: var(--sc-primary);
  color: var(--sc-on-surface);
  /* 图标按钮保持中性底色：常出现在表格行 / 深色遮罩上，避免整片泛蓝 */
  background: var(--sc-hover);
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

/* link 行内链接：协议、演示账户、外部地址等，继承周围字号，hover 下划线 */
.sc-button--link {
  display: inline;
  width: auto;
  min-width: 0;
  height: auto;
  min-height: 0;
  padding: 0;
  border: 0;
  border-radius: 0;
  background: transparent;
  color: var(--sc-primary);
  font-size: inherit;
  line-height: inherit;
  vertical-align: baseline;
}
.sc-button--link:not(:disabled):hover,
.sc-button--link:not(:disabled):active {
  border: 0;
  background: transparent;
  color: var(--sc-primary);
  text-decoration: underline;
  transform: none;
}
.sc-button--link:disabled {
  color: var(--muted);
  opacity: 1;
}

/* on-primary 主色底透明圆形按钮：移动顶栏 / ScAppBar 统一使用 */
.sc-button--on-primary,
.sc-button--on-primary.sc-button--icon {
  width: 40px;
  min-width: 40px;
  height: 40px;
  min-height: 40px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: var(--sc-on-primary);
}
.sc-button--on-primary :deep(svg) {
  width: 22px;
  height: 22px;
}
.sc-button--on-primary:not(:disabled):hover,
.sc-button--on-primary:not(:disabled):active {
  border-color: transparent;
  background: color-mix(in srgb, var(--sc-on-primary) 16%, transparent);
  color: var(--sc-on-primary);
  transform: none;
}
</style>
