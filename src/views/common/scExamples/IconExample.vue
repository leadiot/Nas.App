<script setup>
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScIcon from "@/components/ScIcon.vue";

const ICON_SAMPLES = [
  "folder", "file", "search", "refresh", "plus", "close", "check", "download",
  "edit", "trash", "share", "lock", "image", "music", "play", "phone",
  "calendar", "users", "globe", "app-notes", "game", "scan", "github", "gitee",
];

const code = `<script setup>
import ScIcon from "@/components/ScIcon.vue";
<\/script>

<template>
  <!-- name 为图标名，与 AppIcon 完全一致；颜色继承 currentColor -->
  <ScIcon name="folder" />
  <ScIcon name="search" />
  <ScIcon name="refresh" />

  <!-- 可通过 class / style 控制尺寸与颜色 -->
  <ScIcon name="plus" style="width: 24px; height: 24px; color: var(--sc-primary)" />
</template>`;

const propsInfo = [
  { name: "name", type: "string", default: "必填", desc: "图标名（与旧 AppIcon 一致）" },
  { name: "class / style", type: "—", default: "—", desc: "控制尺寸与颜色（继承 currentColor）" },
];
</script>

<template>
  <ScExampleBlock
    title="ScIcon"
    description="sc 体系图标，由 AppIcon 更名而来，图标名保持不变（52 个文件已全量替换）。SVG 内联，颜色继承 currentColor。"
    :code="code"
    :props-info="propsInfo"
  >
    <div class="icon-grid">
      <div v-for="name in ICON_SAMPLES" :key="name" class="icon-cell">
        <ScIcon :name="name" />
        <span>{{ name }}</span>
      </div>
    </div>
  </ScExampleBlock>
</template>

<style scoped>
.icon-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(84px, 1fr));
  gap: 10px;
  width: 100%;
}
.icon-cell {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
  padding: 10px 4px;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-sm);
  font-size: 11px;
  color: var(--sc-on-surface-variant);
}
.icon-cell svg {
  width: 22px;
  height: 22px;
  color: var(--sc-primary);
}
</style>
