<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScInput from "@/components/ScInput.vue";

const keyword = ref("");
const text = ref("可清空内容");
const amount = ref(30);

const code = `<script setup>
import { ref } from "vue";
import ScInput from "@/components/ScInput.vue";

const keyword = ref("");
const amount = ref(30);
<\/script>

<template>
  <!-- v-model 双向绑定 + 可清空 -->
  <ScInput v-model="keyword" clearable placeholder="输入关键字" />

  <!-- 边框内图标：props 或同名 slot -->
  <ScInput v-model="keyword" prefix-icon="search" suffix-icon="edit" placeholder="搜索" />

  <!-- 边框外前后置：props 或同名 slot -->
  <ScInput v-model.number="amount" type="number" append="天" />
  <ScInput placeholder="网址">
    <template #prepend>https://</template>
  </ScInput>

  <!-- 尺寸 -->
  <ScInput size="large" placeholder="大号" />
  <ScInput size="small" placeholder="小号" />

  <!-- 状态 -->
  <ScInput disabled value="禁用状态" />
  <ScInput readonly value="只读状态" />
</template>`;

const propsInfo = [
  { name: "v-model", type: "string | number", default: '""', desc: "绑定值（modelValue）" },
  { name: "modelModifiers", type: "object", default: "—", desc: "支持 .number / .trim" },
  { name: "type", type: "string", default: "text", desc: "原生 input 类型" },
  { name: "clearable", type: "boolean", default: "false", desc: "有值时显示清空按钮" },
  { name: "size", type: "default | large | small", default: "default", desc: "尺寸" },
  { name: "disabled / readonly", type: "boolean", default: "false", desc: "禁用 / 只读" },
  { name: "prefix / suffix", type: "slot", default: "—", desc: "边框内前后插槽" },
  { name: "prefix-icon / suffix-icon", type: "string", default: '""', desc: "边框内图标（ScIcon 名称），槽优先" },
  { name: "prepend / append", type: "string | number | slot", default: '""', desc: "边框外前后置块，同名槽优先" },
  { name: "@clear", type: "event", default: "—", desc: "点击清空时触发" },
];
</script>

<template>
  <ScExampleBlock
    title="ScInput"
    description="sc 体系输入框，支持 v-model（含 .number/.trim）、可清空、三种尺寸以及边框内外前后内容与图标。"
    :code="code"
    :props-info="propsInfo"
  >
    <ScInput v-model="keyword" clearable placeholder="输入关键字试试" />
    <ScInput v-model="text" clearable placeholder="可清空" />
    <ScInput v-model="keyword" prefix-icon="search" suffix-icon="edit" placeholder="带图标" />
    <ScInput v-model.number="amount" type="number" append="天" />
    <ScInput placeholder="网址">
      <template #prepend>https://</template>
    </ScInput>
    <ScInput size="large" placeholder="大号" />
    <ScInput size="small" placeholder="小号" />
    <ScInput disabled value="禁用状态" />
    <ScInput readonly value="只读状态" />
  </ScExampleBlock>
</template>
