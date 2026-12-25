<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScSelect from "@/components/ScSelect.vue";

const range = ref("7");
const amount = ref(2);
const items = [
  { value: "day1", label: "1 天" },
  { value: "day7", label: "7 天" },
  { value: "forever", label: "永久" },
  { value: "custom", label: "自定义" },
];

const code = `<script setup>
import { ref } from "vue";
import ScSelect from "@/components/ScSelect.vue";

const range = ref("7");
const amount = ref(2);
const items = [
  { value: "day1", label: "1 天" },
  { value: "day7", label: "7 天" },
  { value: "forever", label: "永久" },
];
<\/script>

<template>
  <!-- items 数组，支持 labelKey 国际化与 disabled -->
  <ScSelect v-model="range" :items="items" />

  <!-- 默认插槽自定义 option -->
  <ScSelect v-model="range">
    <option value="30">最近 30 天</option>
    <option value="all">全部</option>
  </ScSelect>

  <!-- v-model.number 自动转数字 -->
  <ScSelect v-model.number="amount">
    <option :value="1">1 项</option>
    <option :value="2">2 项</option>
    <option :value="3">3 项</option>
  </ScSelect>

  <!-- 尺寸与禁用 -->
  <ScSelect size="large" :items="items" />
  <ScSelect size="small" :items="items" />
  <ScSelect disabled :items="items" />
</template>`;

const propsInfo = [
  { name: "v-model", type: "string | number | boolean", default: '""', desc: "绑定值（modelValue）" },
  { name: "modelModifiers", type: "object", default: "—", desc: "支持 .number / .trim" },
  { name: "items", type: "array", default: "[]", desc: "选项 [{ value, label | labelKey, disabled? }]，labelKey 走 $t" },
  { name: "size", type: "default | large | small", default: "default", desc: "尺寸" },
  { name: "disabled", type: "boolean", default: "false", desc: "禁用" },
  { name: "ariaLabel", type: "string", default: '""', desc: "无障碍名称" },
  { name: "default", type: "slot", default: "—", desc: "自定义 <option>，提供时优先于 items" },
  { name: "@change", type: "event", default: "—", desc: "原生 change 事件（透传 event）" },
];
</script>

<template>
  <ScExampleBlock
    title="ScSelect"
    description="sc 体系下拉选择器，支持 items 数组或默认插槽自定义 <option>、v-model（含 .number/.trim）、三种尺寸与禁用态；原生属性、class 与事件透传至 <select> 根元素。"
    :code="code"
    :props-info="propsInfo"
  >
    <ScSelect v-model="range" :items="items" />
    <ScSelect v-model="range">
      <option value="30">最近 30 天</option>
      <option value="all">全部</option>
    </ScSelect>
    <ScSelect v-model.number="amount">
      <option :value="1">1 项</option>
      <option :value="2">2 项</option>
      <option :value="3">3 项</option>
    </ScSelect>
    <ScSelect size="large" :items="items" />
    <ScSelect size="small" :items="items" />
    <ScSelect disabled :items="items" />
  </ScExampleBlock>
</template>
