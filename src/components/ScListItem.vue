<!--
 * ScListItem —— sc 体系列表行。骨架为「前置 + 图标 + 文案 + 尾部 + 箭头」，
 * 前置 / 图标 / 尾部分别走 #leading / #icon / #trailing 槽，文案主体走默认槽
 * （也可用 title / subtitle prop 快速渲染两行）。#leading 无默认样式，用于勾选框、序号等。
 * 仅负责展示与点击态，图标名、打开逻辑、文案内容由页面自定。
 -->
<script setup>
import ScIcon from "./ScIcon.vue";

defineProps({
  /** 标题（默认槽内可覆盖） */
  title: { type: String, default: "" },
  /** 副标题，渲染在标题下方 */
  subtitle: { type: String, default: "" },
  /** 键盘 / 选中高亮态 */
  active: { type: Boolean, default: false },
  /** 是否显示分隔线 */
  divided: { type: Boolean, default: true },
  /** 是否显示右侧箭头 */
  arrow: { type: Boolean, default: true },
  /** 图标色调：default 用主色，folder 用目录金色（--sc-folder），底色不变 */
  iconTone: { type: String, default: "default" },
});
</script>

<template>
  <button
    type="button"
    class="sc-list-item"
    :class="{ 'sc-list-item--active': active, 'sc-list-item--divided': divided }"
    v-bind="$attrs"
  >
    <span v-if="$slots.leading" class="sc-list-item__leading"><slot name="leading" /></span>
    <span
      v-if="$slots.icon"
      class="sc-list-item__icon"
      :class="{ 'sc-list-item__icon--folder': iconTone === 'folder' }"
    ><slot name="icon" /></span>
    <span class="sc-list-item__copy">
      <slot>
        <span v-if="title" class="sc-list-item__title">{{ title }}</span>
        <span v-if="subtitle" class="sc-list-item__subtitle">{{ subtitle }}</span>
      </slot>
    </span>
    <span v-if="$slots.trailing" class="sc-list-item__trailing"><slot name="trailing" /></span>
    <ScIcon v-if="arrow" name="chevron-right" class="sc-list-item__arrow" />
  </button>
</template>

<style scoped>
.sc-list-item {
  display: flex;
  align-items: center;
  gap: var(--sc-space-3);
  width: 100%;
  min-height: 54px;
  padding: var(--sc-space-2) var(--sc-space-4);
  border: 0;
  background: transparent;
  color: var(--sc-on-surface);
  text-align: left;
  cursor: pointer;
  transition: background var(--sc-motion-fast) var(--sc-ease);
}

.sc-list-item--divided {
  border-bottom: 1px solid var(--sc-outline);
}

.sc-list-item:hover,
.sc-list-item:active,
.sc-list-item--active {
  background: var(--sc-hover);
}

.sc-list-item__icon {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  /* width: 34px;
  height: 34px;
  border-radius: var(--sc-radius-md); */
  width: 40px;
  height: 40px;
  border-radius: 50%;
  background: var(--sc-primary-soft);
  color: var(--sc-primary);
}

.sc-list-item__icon :deep(svg) {
  width: 22px;
  height: 22px;
}

.sc-list-item__icon--folder {
  color: var(--sc-folder);
}

.sc-list-item__leading {
  flex: none;
  display: inline-flex;
  align-items: center;
}

.sc-list-item__copy {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  gap: 1px;
}

.sc-list-item__title,
.sc-list-item__subtitle {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.sc-list-item__title {
  color: var(--sc-on-surface);
  font-size: var(--sc-font-md);
}

.sc-list-item--active .sc-list-item__title {
  color: var(--sc-primary);
}

.sc-list-item__subtitle {
  color: var(--sc-on-surface-variant);
  font-size: var(--sc-font-xs);
}

.sc-list-item__trailing {
  flex: none;
  color: var(--sc-on-surface-hint);
  font-size: var(--sc-font-xs);
  font-variant-numeric: tabular-nums;
}

.sc-list-item__arrow {
  flex: none;
  width: 16px;
  height: 16px;
  color: var(--sc-on-surface-hint);
}

@media (prefers-reduced-motion: reduce) {
  .sc-list-item {
    transition: none;
  }
}
</style>
