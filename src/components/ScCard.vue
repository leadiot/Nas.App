<!--
 * ScCard —— sc 体系卡片。对齐旧 .card，提供 #header / 默认 / #footer 槽。
 * hoverable 开启悬停抬升；clickable 由 $attrs 透传 @click 时自动加手型。
 * flush 去内边距 / gap 并裁圆角，用于「自带内边距、头部含通栏分隔线」的面板型卡片
 * （如首页快捷入口 / 最近文件），内部布局完全交给内容自身控制。
 * bare 纯外壳模式：等价于旧 .mobile-card——根不带 sc-card 类（无 display/padding/gap），
 * 默认槽不包 .sc-card__body，内容结构与直接子元素完全交给使用方。
 *
 * 外观差异化沿用 ScPage 的 data-platform 机制：移动端壳层（含 ScPage）标注
 * data-platform="mobile" 时，采用与 .mobile-card 一致的 12px 圆角、恒裁剪、
 * relative 定位与轻阴影；桌面保持 8px 圆角、无阴影。
 -->
<script setup>
defineProps({
  hoverable: { type: Boolean, default: false },
  flush: { type: Boolean, default: false },
  bare: { type: Boolean, default: false },
});
</script>

<template>
  <div
    :class="bare ? 'sc-card--bare' : ['sc-card', { 'sc-card--hoverable': hoverable, 'sc-card--flush': flush }]"
    v-bind="$attrs"
  >
    <template v-if="bare">
      <slot />
    </template>
    <template v-else>
      <header v-if="$slots.header" class="sc-card__header"><slot name="header" /></header>
      <div class="sc-card__body"><slot /></div>
      <footer v-if="$slots.footer" class="sc-card__footer"><slot name="footer" /></footer>
    </template>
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
/* 面板型：去内边距 / gap 并裁圆角，子元素的通栏分隔线与贴边列表保持不变 */
.sc-card--flush {
  gap: 0;
  padding: 0;
  overflow: hidden;
}
.sc-card--flush .sc-card__body {
  gap: 0;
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

<!-- 平台差异化与 bare 外壳：属性挂在祖先壳层上，无法用 scoped 选择器命中，
     故单独用全局块；取值与旧 .mobile-card 同源令牌，保证迁移前后外观一致。 -->
<style>
[data-platform="mobile"] .sc-card {
  position: relative;
  overflow: hidden;
  border-radius: var(--sc-radius-lg);
  box-shadow: var(--sc-shadow-sm);
}

[data-platform="mobile"] .sc-card--hoverable:hover {
  box-shadow: var(--sc-shadow-md);
}

/* bare 纯外壳：只有视觉层，不设 display/padding/gap，也不包 body。
   全局选择器（无 scoped 属性）保证使用方页面的 display 类可正常覆盖。 */
.sc-card--bare {
  position: relative;
  overflow: hidden;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-md);
  background: var(--sc-surface);
}

[data-platform="mobile"] .sc-card--bare {
  border-radius: var(--sc-radius-lg);
  box-shadow: var(--sc-shadow-sm);
}
</style>
