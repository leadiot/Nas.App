<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScSegmented from "@/components/ScSegmented.vue";

// 复刻桌面待办界面的状态筛选：key 为 null 表示「全部」，labelKey 走 $t。
const filter = ref(null);
const filters = [
  { key: null, labelKey: "common.option.all" },
  { key: 1, labelKey: "app.gtd.handleTodo" },
  { key: 2, labelKey: "app.gtd.handleDoing" },
  { key: 3, labelKey: "common.state.done" },
];

const size = ref("m");
const sizes = [
  { key: "s", label: "小" },
  { key: "m", label: "中" },
  { key: "l", label: "大" },
  { key: "xl", label: "暂不可用", disabled: true },
];

const ruleKind = ref("ext");
const ruleKinds = [
  { key: "ext", label: "排除此扩展名" },
  { key: "name", label: "排除此文件名" },
  { key: "path", label: "排除此路径" },
  { key: "dir", label: "任意层级同名目录" },
];

const fixed = ref("a");
const fixedItems = [
  { key: "a", label: "选项 A" },
  { key: "b", label: "选项 B" },
  { key: "c", label: "选项 C" },
  { key: "d", label: "选项 D" },
  { key: "e", label: "选项 E" },
  { key: "f", label: "选项 F" },
];

const code = `<script setup>
import { ref } from "vue";
import ScSegmented from "@/components/ScSegmented.vue";

const filter = ref(null);
const filters = [
  { key: null, labelKey: "common.option.all" },
  { key: 1, labelKey: "app.gtd.handleTodo" },
  { key: 2, labelKey: "app.gtd.handleDoing" },
  { key: 3, labelKey: "common.state.done" },
];

// v-model 只更新状态，重新请求等业务副作用留在 change
function onFilterChange() {
  load();
}
<\/script>

<template>
  <!-- 胶囊式单选组：v-model + items，labelKey 走 $t 国际化 -->
  <ScSegmented v-model="filter" :items="filters" aria-label="状态" @change="onFilterChange" />

  <!-- 也可直接给 label 文案，disabled 项会被键盘导航跳过 -->
  <ScSegmented v-model="size" :items="sizes" aria-label="尺寸" />

  <!-- 长文案 / 多项：wrap 按容器宽度自动分列换行，不压缩文案 -->
  <ScSegmented v-model="ruleKind" :items="ruleKinds" aria-label="规则类型" wrap />

  <!-- 固定列数：等宽网格，例如 6 项按 3 列排成两行 -->
  <ScSegmented v-model="fixed" :items="fixedItems" :columns="3" aria-label="固定三列" />
</template>`;

const propsInfo = [
  { name: "modelValue", type: "string | number | null", default: "null", desc: "当前选中项 key（v-model），null 可作「全部」等空值项" },
  { name: "items", type: "Array", default: "[]", desc: "[{ key, label | labelKey, disabled? }]" },
  { name: "ariaLabel", type: "string", default: '""', desc: "radiogroup 的无障碍名称" },
  { name: "wrap", type: "boolean", default: "false", desc: "自适应多行等宽网格，按容器宽度自动决定列数（单列最小宽度 --sc-segmented-min-col，默认 120px）" },
  { name: "columns", type: "number", default: "0", desc: "固定列数（>0 时启用等宽网格，优先于 wrap）" },
  { name: "change", type: "event", default: "—", desc: "选中项变化时触发，参数为 key" },
  { name: "键盘", type: "—", default: "—", desc: "←/→/Home/End 移动焦点并选中，跳过 disabled" },
  { name: "平台外观", type: "—", default: "—", desc: "桌面 28px 行高；data-platform=mobile 时 34px" },
];
</script>

<template>
  <ScExampleBlock title="ScSegmented" description="sc 体系分段选择器（胶囊式单选组）：用于筛选、枚举值切换，与页内选项卡 ScTabs 的下划线形态区分。只负责显示、选中与发事件，不承载面板、不发起业务请求；内建 radiogroup/radio ARIA 与方向键导航，尺寸按 data-platform 差异化。"
    :code="code" :props-info="propsInfo">
    <div style="display: flex; flex-direction: column; gap: 20px; width: 100%; max-width: 420px">
      <div>
        <ScSegmented v-model="filter" :items="filters" aria-label="状态" />
        <p style="margin: 12px 4px 0; color: var(--sc-on-surface-variant); font-size: var(--sc-font-sm)">
          当前筛选：{{ filter === null ? "全部" : filter }}（可用 ← / → 切换）
        </p>
      </div>
      <div>
        <ScSegmented v-model="size" :items="sizes" aria-label="尺寸" />
        <p style="margin: 12px 4px 0; color: var(--sc-on-surface-variant); font-size: var(--sc-font-sm)">
          当前尺寸：{{ size }}
        </p>
      </div>
      <div>
        <ScSegmented v-model="ruleKind" :items="ruleKinds" aria-label="规则类型" wrap />
        <p style="margin: 12px 4px 0; color: var(--sc-on-surface-variant); font-size: var(--sc-font-sm)">
          wrap 自适应网格（长文案 / 多项）：{{ ruleKind }}
        </p>
      </div>
      <div>
        <ScSegmented v-model="fixed" :items="fixedItems" :columns="3" aria-label="固定三列" />
        <p style="margin: 12px 4px 0; color: var(--sc-on-surface-variant); font-size: var(--sc-font-sm)">
          columns=3 固定网格：{{ fixed }}
        </p>
      </div>
    </div>
  </ScExampleBlock>
</template>
