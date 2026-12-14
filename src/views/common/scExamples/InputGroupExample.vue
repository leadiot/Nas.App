<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScInput from "@/components/ScInput.vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
import ScButton from "@/components/ScButton.vue";

const keyword = ref("");
const scopedKeyword = ref("");
const result = ref("");

function search() {
  result.value = keyword.value ? `已搜索：${keyword.value}` : "关键字为空";
}

const code = `<script setup>
import { ref } from "vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
import ScButton from "@/components/ScButton.vue";

const keyword = ref("");
function applySearch() { /* 业务留在页面 */ }
function clearSearch() { keyword.value = ""; }
<\/script>

<template>
  <!-- 原生 input + ScButton：对齐列表页搜索框 -->
  <ScInputGroup>
    <input v-model="keyword" class="input" type="search" placeholder="输入关键字"
      @keyup.enter="applySearch" @keyup.esc="clearSearch" />
    <ScButton @click="applySearch">搜索</ScButton>
  </ScInputGroup>

  <!-- 也可以拼 ScInput（容器用 :focus-within 抬起聚焦态） -->
  <ScInputGroup>
    <ScInput v-model="keyword" placeholder="输入关键字" />
    <ScButton type="primary" @click="applySearch">搜索</ScButton>
  </ScInputGroup>
</template>`;

const propsInfo = [
  { name: "默认槽", type: "slot", default: "—", desc: "要拼合的子控件（input / ScInput / ScButton）" },
  { name: "$attrs", type: "—", default: "—", desc: "class / aria-* 等默认透传到根 div" },
  { name: "拼合规则", type: "—", default: "—", desc: "gap:0；相邻 -1px 负边距；接缝圆角裁 0；聚焦抬 z-index" },
  { name: "子元素兼容", type: "—", default: "—", desc: "原生 input 用 :focus，ScInput 这类根 div 用 :focus-within" },
  { name: "职责边界", type: "—", default: "—", desc: "只管外观，不接管 v-model / 事件 / 请求，业务留在页面" },
];
</script>

<template>
  <ScExampleBlock title="ScInputGroup" description="sc 体系拼合容器：把输入框与紧邻的按钮拼成一个视觉整体（无缝隙、接缝无圆角、聚焦时边框不被压住）。纯容器，不渲染额外 DOM 层，也不接管内部控件的绑定与事件；同时兼容原生 .input 与 ScInput。用于收敛列表页重复的 search-group 结构。"
    :code="code" :props-info="propsInfo">
    <div style="display: flex; flex-direction: column; gap: 16px; width: 100%">
      <div style="display: flex; align-items: center; gap: 16px; flex-wrap: wrap">
        <ScInputGroup>
          <input v-model="keyword" class="input" type="search" placeholder="输入关键字" style="width: 160px"
            @keyup.enter="search" />
          <ScButton type="primary" @click="search">搜索</ScButton>
        </ScInputGroup>
        <span style="font-size: var(--sc-font-sm); color: var(--sc-on-surface-variant)">
          {{ result || "原生 input + ScButton" }}
        </span>
      </div>
      <div style="display: flex; align-items: center; gap: 16px; flex-wrap: wrap">
        <ScInputGroup>
          <ScInput v-model="scopedKeyword" clearable placeholder="可清空的输入框" />
          <ScButton>搜索</ScButton>
        </ScInputGroup>
        <span style="font-size: var(--sc-font-sm); color: var(--sc-on-surface-variant)">ScInput + ScButton</span>
      </div>
      <div style="display: flex; align-items: center; gap: 16px; flex-wrap: wrap">
        <ScInputGroup>
          <input class="input" placeholder="路径或名称" style="width: 150px" />
          <ScButton>浏览</ScButton>
          <ScButton>清空</ScButton>
        </ScInputGroup>
        <span style="font-size: var(--sc-font-sm); color: var(--sc-on-surface-variant)">三段式，接缝圆角自动裁剪</span>
      </div>
    </div>
  </ScExampleBlock>
</template>
