<!--
 * ScPanel —— sc 体系的「占满 + 单一滚动层」内容容器。
 *
 * 职责：放在 ScPage（layout=fill，或 flush + fill）的 body 内，建立从外到内的高度链路，
 *   让「头部固定 / 数据区铺满并内部滚动 / 底部固定」成为默认骨架，避免每个列表页手搓
 *   flex:1 + min-height:0 + overflow。背景与边框不归 ScList，而归本容器：surface 开启
 *   白色表面（--sc-surface），供全宽列表页白底贴边；透明时可作纯布局容器。
 *
 * 槽位：
 *   #header  固定头部（面包屑 / 工具栏 / 筛选），flex:none
 *   默认槽   数据主体，flex:1 + min-height:0 + overflow-y:auto —— 唯一滚动承载层
 *   #footer  固定底部（批量操作栏 / 返回上层），flex:none
 *
 * 不自带分隔线，头部 / 底部的描边由各槽内容自管（避免与面包屑等已有边框重复）。
 -->
<script setup>
defineProps({
  /** 开启白色表面（--sc-surface），用于全宽列表页白底贴边 */
  surface: { type: Boolean, default: false },
});
</script>

<template>
  <div class="sc-panel" :class="{ 'sc-panel--surface': surface }">
    <header v-if="$slots.header" class="sc-panel__header">
      <slot name="header" />
    </header>
    <div class="sc-panel__body">
      <slot />
    </div>
    <footer v-if="$slots.footer" class="sc-panel__footer">
      <slot name="footer" />
    </footer>
  </div>
</template>

<style scoped>
.sc-panel {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-width: 0;
  min-height: 0;
}

.sc-panel--surface {
  background: var(--sc-background);
}

.sc-panel__header {
  flex: none;
  min-width: 0;
}

/* 唯一滚动承载层：占满剩余高度，超出内部滚动 */
.sc-panel__body {
  flex: 1;
  min-width: 0;
  min-height: 0;
  overflow-y: auto;
  -webkit-overflow-scrolling: touch;
}

.sc-panel__footer {
  flex: none;
  min-width: 0;
}
</style>
