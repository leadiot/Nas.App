<!--
 * ScGalleryView —— sc 组件示例聚合页（应用内可达，两端共用）。
 * 左侧（桌面）/ 顶部（移动）组件列表，选中即在右侧 / 下方渲染对应独立示例。
 * 基于 ScPage：桌面用页头 + 内容，移动用 appbar + 内容，颜色令牌随主题 / 色板变化。
-->
<script setup>
import { computed, ref } from "vue";
import ScPage from "@/components/ScPage.vue";
import { exampleGroups, scExamples } from "./registry.js";

const activeKey = ref(scExamples[0].key);
const activeExample = computed(
  () => scExamples.find((item) => item.key === activeKey.value) ?? scExamples[0],
);

const grouped = computed(() =>
  exampleGroups
    .map((group) => ({
      ...group,
      items: scExamples.filter((item) => item.group === group.key),
    }))
    .filter((group) => group.items.length > 0),
);

function select(key) {
  activeKey.value = key;
}
</script>

<template>
  <ScPage
    title="Sc 组件示例"
    description="sc 设计体系的组件用法与实时预览，选择左侧组件查看说明、演示、使用代码与 Props。"
  >
    <div class="gallery">
      <!-- 桌面左侧 / 移动顶部组件列表 -->
      <aside class="gallery__nav" aria-label="组件列表">
        <div v-for="group in grouped" :key="group.key" class="gallery__group">
          <p class="gallery__group-title">{{ $t(group.titleKey) }}</p>
          <button
            v-for="item in group.items"
            :key="item.key"
            type="button"
            class="gallery__item"
            :class="{ active: activeKey === item.key }"
            @click="select(item.key)"
          >
            {{ item.name }}
          </button>
        </div>
      </aside>

      <div class="gallery__content">
        <component :is="activeExample.component" :key="activeKey" />
      </div>
    </div>
  </ScPage>
</template>

<style scoped>
.gallery {
  display: flex;
  gap: var(--sc-space-5);
  align-items: flex-start;
  width: 100%;
}
.gallery__nav {
  flex: 0 0 180px;
  position: sticky;
  top: 0;
  display: flex;
  flex-direction: column;
  gap: var(--sc-space-3);
  padding-right: var(--sc-space-3);
  border-right: 1px solid var(--sc-outline);
}
.gallery__group {
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.gallery__group-title {
  margin: 0 0 4px;
  font-size: var(--sc-font-xs);
  font-weight: 600;
  color: var(--sc-on-surface-hint);
  text-transform: uppercase;
  letter-spacing: 0.04em;
}
.gallery__item {
  padding: 8px 12px;
  border: 0;
  border-radius: var(--sc-radius-sm);
  background: transparent;
  color: var(--sc-on-surface-variant);
  font-size: var(--sc-font-sm);
  text-align: left;
  cursor: pointer;
}
.gallery__item:hover {
  background: var(--sc-hover);
  color: var(--sc-on-surface);
}
.gallery__item.active {
  background: var(--sc-primary-soft);
  color: var(--sc-primary);
  font-weight: 600;
}
.gallery__content {
  flex: 1 1 auto;
  min-width: 0;
}

/* 移动端：列表横向滚动置顶，内容在下方 */
@media (max-width: 720px) {
  .gallery {
    flex-direction: column;
    gap: var(--sc-space-3);
  }
  .gallery__nav {
    position: static;
    flex: none;
    flex-direction: row;
    width: 100%;
    padding: 0 0 var(--sc-space-2);
    border-right: 0;
    border-bottom: 1px solid var(--sc-outline);
    overflow-x: auto;
  }
  .gallery__group {
    flex-direction: row;
    flex: none;
  }
  .gallery__group-title {
    display: none;
  }
  .gallery__item {
    white-space: nowrap;
    padding: 6px 12px;
  }
  .gallery__content {
    width: 100%;
  }
}
</style>
