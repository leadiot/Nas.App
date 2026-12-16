<script setup>
import { computed, ref } from "vue";
import ScBreadcrumb from "@/components/ScBreadcrumb.vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";

const levels = [
  { label: "根目录", index: 0 },
  { label: "照片", index: 1 },
  { label: "2026", index: 2 },
  { label: "旅行", index: 3 },
  { label: "大理", index: 4 },
];
const current = ref(4);
const items = computed(() => levels.map((item) => ({
  ...item,
  current: item.index === current.value,
})));

function select(index) {
  current.value = index;
}

const code = `<script setup>
import ScBreadcrumb from "@/components/ScBreadcrumb.vue";
<\/script>

<template>
  <!-- items: [{ label, index, current?, disabled? }]，传完整层级，无需预先折叠 -->
  <ScBreadcrumb :items="crumbs" @select="goTo" />

  <!-- 超过 4 级才折叠：5 级时仍全部显示 -->
  <ScBreadcrumb :items="crumbs" :max-items="4" @select="goTo" />

  <!-- max-items=0：永不折叠，桌面宽屏 / 需点击任意中间层级时用 -->
  <ScBreadcrumb :items="crumbs" :max-items="0" @select="goTo" />

  <!-- 自定义分隔符 / 折叠占位 / 无障碍名称 -->
  <ScBreadcrumb :items="crumbs" separator="›" gap-label="···" aria-label="文件路径" />
</template>`;

const propsInfo = [
  { name: "items", type: "Array", default: "[]", desc: "[{ label, index, current?, disabled? }] 完整层级；label 由调用方翻译好" },
  { name: "separator", type: "string", default: '"/"', desc: "层级之间的分隔符" },
  { name: "ariaLabel", type: "string", default: '""', desc: "nav 的无障碍名称" },
  { name: "maxItems", type: "number", default: "2", desc: "层级数超过该值时折叠中间，只保留首尾；传 0 表示永不折叠" },
  { name: "gapLabel", type: "string", default: '"…"', desc: "折叠占位文本" },
  { name: "@select", type: "(index) => void", default: "—", desc: "点击非当前 / 非折叠层级时回传 item.index" },
];
</script>

<template>
  <ScExampleBlock
    title="ScBreadcrumb"
    description="sc 体系路径导航（面包屑），用于文件 / 目录层级展示。层级数超过 maxItems（默认 2）时自动折叠中间层级，只保留首级与当前级，省略项不可点；阈值内全部显示。label 由调用方翻译好，current 渲染为不可点文本。$attrs 透传 class/style/aria-*，外层容器自管背景、内边距与描边。"
    :code="code"
    :props-info="propsInfo"
  >
    <div class="breadcrumb-column">
      <ScBreadcrumb :items="items" aria-label="默认折叠" @select="select" />
      <ScBreadcrumb :items="items" :max-items="0" aria-label="永不折叠" @select="select" />
      <ScBreadcrumb :items="items" separator="›" gap-label="···" aria-label="自定义分隔符" @select="select" />
    </div>
  </ScExampleBlock>
</template>

<style scoped>
.breadcrumb-column {
  display: grid;
  width: 100%;
  gap: var(--sc-space-3);
}
</style>
