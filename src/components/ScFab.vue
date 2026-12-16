<!--
 * ScFab —— sc 体系悬浮操作按钮（对齐 Nas.Android FloatingActionButton）。
 * 只负责「圆形悬浮按钮」的一致性：右下角定位（含底栏与安全区避让）、尺寸、
 * 品牌色、阴影与图标尺寸；点击行为与显隐交给页面（v-if / @click）。
 * 图标由默认槽传入（通常是 <ScIcon name="plus" />）；aria-label / disabled / 事件
 * 均经 $attrs 原生透传到根 button，不额外暴露 API（如无必要勿增实体）。
-->
<template>
  <button type="button" class="sc-fab">
    <slot />
  </button>
</template>

<style scoped>
.sc-fab {
  position: fixed;
  z-index: 60;
  right: max(16px, env(safe-area-inset-right));
  bottom: calc(78px + var(--inset-bottom));
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 56px;
  height: 56px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: var(--sc-secondary);
  color: #fff;
  box-shadow: 0 4px 12px rgba(0, 0, 0, 0.22);
  cursor: pointer;
}

.sc-fab :deep(svg) {
  width: 26px;
  height: 26px;
}

.sc-fab:disabled {
  cursor: not-allowed;
  opacity: var(--sc-disabled-opacity);
}
</style>
