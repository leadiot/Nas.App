<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScTabs from "@/components/ScTabs.vue";

const tab = ref("local");
const items = [
  { key: "local", labelKey: "search.result.local" },
  { key: "remote", labelKey: "common.space.remote" },
];

const plainTab = ref("all");
const plainItems = [
  { key: "all", label: "全部" },
  { key: "image", label: "图片" },
  { key: "disabled", label: "暂不可用", disabled: true },
];

const code = `<script setup>
import { ref } from "vue";
import ScTabs from "@/components/ScTabs.vue";

const tab = ref("local");
const items = [
  { key: "local", labelKey: "search.result.local" },
  { key: "remote", labelKey: "common.space.remote" },
];

// 切换后的业务副作用（如重新请求）留在页面
function onTabChange(key) {
  if (searched.value) performSearch();
}
<\/script>

<template>
  <!-- 容器 + 行：v-model 绑定选中项，labelKey 走 $t 国际化 -->
  <ScTabs v-model="tab" :items="items" aria-label="搜索范围" @change="onTabChange" />

  <!-- 也可直接给 label 文案，disabled 项会被键盘导航跳过 -->
  <ScTabs v-model="plainTab" :items="plainItems" />
</template>`;

const propsInfo = [
  { name: "modelValue", type: "string | number", default: '""', desc: "当前选中项 key（v-model）" },
  { name: "items", type: "Array", default: "[]", desc: "[{ key, label | labelKey, disabled? }]" },
  { name: "ariaLabel", type: "string", default: '""', desc: "tablist 的无障碍名称" },
  { name: "change", type: "event", default: "—", desc: "选中项变化时触发，参数为 key" },
  { name: "键盘", type: "—", default: "—", desc: "←/→/Home/End 移动焦点并激活，跳过 disabled" },
];
</script>

<template>
  <ScExampleBlock title="ScTabs" description="sc 体系页内选项卡：容器 + 行，只负责显示、选中与发事件，不承载面板、不发起业务请求。桌面带 2px 下划线、移动端纯文字变色，由 data-platform 差异化；内建 tablist/tab ARIA 与方向键导航。"
    :code="code" :props-info="propsInfo">
    <div style="width: 100%; max-width: 420px">
      <ScTabs v-model="tab" :items="items" aria-label="搜索范围" />
      <p style="margin: 12px 4px 20px; color: var(--sc-on-surface-variant); font-size: var(--sc-font-sm)">
        当前选中：{{ tab }}（可用 ← / → 切换）
      </p>
      <ScTabs v-model="plainTab" :items="plainItems" aria-label="内容分类" />
      <p style="margin: 12px 4px 0; color: var(--sc-on-surface-variant); font-size: var(--sc-font-sm)">
        当前选中：{{ plainTab }}
      </p>
    </div>
  </ScExampleBlock>
</template>
