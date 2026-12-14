<!--
 * ScInputGroup —— sc 体系「输入框 + 附属控件」拼合容器。
 * 纯容器边界（沿用 ScList / ScTabs 的做法）：只负责拼合外观，
 * 不接管内部控件的 v-model、事件与业务副作用，也不渲染任何额外 DOM 层。
 *
 * 作用：把相邻的 input / ScInput / ScButton 拼成一个视觉整体——
 *   gap: 0、相邻边框用 -1px 负边距压在一起、接缝处圆角裁剪为 0，
 *   聚焦时抬高层级，避免 accent 边框被后一个控件压住。
 *
 * 兼容两种子元素：原生 <input class="input"> 与 <ScInput>（其根 div 用 :focus-within 聚焦）。
 * 默认槽即容器内容；class / aria-* 等 $attrs 由 Vue 默认透传到根 div。
 * 不设颜色，结构尺寸全部对齐 --sc-radius-sm / --sc-space 体系。
-->
<template>
  <div class="sc-input-group">
    <slot />
  </div>
</template>

<style scoped>
.sc-input-group {
  display: inline-flex;
  align-items: stretch;
  gap: 0;
  min-width: 0;
  max-width: 100%;
}
</style>

<!-- 拼合规则作用于「默认槽内容」：插槽元素由使用方页面渲染，只带页面的 data-v，
     不带本组件的 scoped 属性，因此写在 scoped 块里无法命中，必须用全局块。
     .sc-input-group 前缀 + 重复类名保证规则不外溢，且稳定压过子组件自身的
     scoped 样式（同为 (0,2,0) 时会由加载顺序决定）。 -->
<style>
.sc-input-group > * {
  min-width: 0;
}

.sc-input-group.sc-input-group > :not(:last-child) {
  border-top-right-radius: 0;
  border-bottom-right-radius: 0;
}

.sc-input-group.sc-input-group > :not(:first-child) {
  margin-left: -1px;
  border-top-left-radius: 0;
  border-bottom-left-radius: 0;
}

/* 原生 input 用 :focus，ScInput 这类「根 div 包 input」的组件用 :focus-within */
.sc-input-group.sc-input-group > :focus,
.sc-input-group.sc-input-group > :focus-within {
  position: relative;
  z-index: 1;
}
</style>
