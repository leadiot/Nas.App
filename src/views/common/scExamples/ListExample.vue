<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScButton from "@/components/ScButton.vue";

const rows = [
  { id: 1, name: "项目计划书.pdf", path: "文档 / 工作", icon: "file", time: "10:24" },
  { id: 2, name: "产品截图", path: "图片 / 设计", icon: "file", time: "昨天" },
  { id: 3, name: "会议录音", path: "音频 / 归档", icon: "file", time: "周三" },
];

const state = ref("data");
const activeId = ref(1);

const code = `<script setup>
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import ScIcon from "@/components/ScIcon.vue";
<\/script>

<template>
  <!-- 容器：滚动 / 分隔 / 内建加载态与空态 -->
  <ScList :loading="loading" :empty="!rows.length" max-height="460px">
    <template #loading>{{ $t("common.loading") }}</template>
    <template #empty>{{ $t("common.empty") }}</template>

    <ScListItem v-for="row in rows" :key="row.id" @click="open(row)">
      <template #icon><ScIcon :name="fileIconName(row)" /></template>
      <span>{{ row.name }}</span>
      <span>{{ row.path }}</span>
      <template #trailing>{{ row.time }}</template>
    </ScListItem>
  </ScList>
</template>`;

const propsList = [
  { name: "loading", type: "boolean", default: "false", desc: "显示内建加载态，替代默认槽" },
  { name: "empty", type: "boolean", default: "false", desc: "显示内建空态，替代默认槽" },
  { name: "divided", type: "boolean", default: "true", desc: "相邻行之间显示分隔线" },
  { name: "maxHeight", type: "string", default: '""', desc: "最大高度，超出纵向滚动" },
  { name: "emptyIcon", type: "string", default: '"file"', desc: "空态图标名，传空串隐藏" },
  { name: "loading / empty", type: "slot", default: "—", desc: "自定义加载态 / 空态内容" },
  { name: "default", type: "slot", default: "—", desc: "列表行（通常放 ScListItem；移动端需左滑时放 ScSwipeRow 包裹 ScListItem）" },
];

const propsItem = [
  { name: "title", type: "string", default: '""', desc: "标题，默认槽内可覆盖" },
  { name: "subtitle", type: "string", default: '""', desc: "副标题，显示在标题下" },
  { name: "active", type: "boolean", default: "false", desc: "键盘 / 选中高亮态" },
  { name: "arrow", type: "boolean", default: "true", desc: "是否显示右侧箭头" },
  { name: "iconTone", type: "string", default: '"default"', desc: "图标色调：default 主色 / folder 目录金色（--sc-folder）" },
  { name: "leading / icon / trailing", type: "slot", default: "—", desc: "前置区（勾选框等）/ 图标区 / 尾部区（如时间）" },
  { name: "default", type: "slot", default: "—", desc: "文案主体，可替代 title / subtitle" },
];
</script>

<template>
  <ScExampleBlock title="ScList / ScListItem" description="列表容器与列表行：容器管滚动、分隔与内建加载/空态；行管图标 + 文案 + 尾部 + 箭头骨架。业务数据与打开逻辑留在页面。"
    :code="code" :props-info="[...propsList, ...propsItem]">
    <div style="width: 100%; max-width: 420px">
      <div style="display: flex; gap: 6px; margin-bottom: 8px">
        <ScButton :type="state === 'data' ? 'primary' : 'default'" size="small" @click="state = 'data'">数据</ScButton>
        <ScButton :type="state === 'loading' ? 'primary' : 'default'" size="small" @click="state = 'loading'">加载中</ScButton>
        <ScButton :type="state === 'empty' ? 'primary' : 'default'" size="small" @click="state = 'empty'">空态</ScButton>
      </div>
      <div style="border: 1px solid var(--sc-outline); border-radius: var(--sc-radius-md); overflow: hidden">
        <ScList :loading="state === 'loading'" :empty="state === 'empty'" max-height="240px">
          <ScListItem v-for="row in rows" :key="row.id" :active="activeId === row.id" @click="activeId = row.id">
            <template #icon><ScIcon :name="row.icon" /></template>
            <span>{{ row.name }}</span>
            <span>{{ row.path }}</span>
            <template #trailing>{{ row.time }}</template>
          </ScListItem>
        </ScList>
      </div>
    </div>
  </ScExampleBlock>
</template>
