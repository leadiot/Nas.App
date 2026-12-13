<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScInput from "@/components/ScInput.vue";

const keyword = ref("");
const text = ref("可清空内容");

const code = `<script setup>
import { ref } from "vue";
import ScInput from "@/components/ScInput.vue";

const keyword = ref("");
<\/script>

<template>
  <!-- v-model 双向绑定 + 可清空 -->
  <ScInput v-model="keyword" clearable placeholder="输入关键字" />

  <!-- 尺寸 -->
  <ScInput size="large" placeholder="大号" />
  <ScInput size="small" placeholder="小号" />

  <!-- 状态 -->
  <ScInput disabled value="禁用状态" />
  <ScInput readonly value="只读状态" />
</template>`;

const propsInfo = [
  { name: "v-model", type: "string | number", default: '""', desc: "绑定值（modelValue）" },
  { name: "type", type: "string", default: "text", desc: "原生 input 类型" },
  { name: "clearable", type: "boolean", default: "false", desc: "有值时显示清空按钮" },
  { name: "size", type: "default | large | small", default: "default", desc: "尺寸" },
  { name: "disabled / readonly", type: "boolean", default: "false", desc: "禁用 / 只读" },
  { name: "prefix / suffix", type: "slot", default: "—", desc: "输入框前后插槽" },
  { name: "@clear", type: "event", default: "—", desc: "点击清空时触发" },
];
</script>

<template>
  <ScExampleBlock
    title="ScInput"
    description="sc 体系输入框，支持 v-model、可清空、三种尺寸与前后插槽，对齐旧 .input 的视觉。"
    :code="code"
    :props-info="propsInfo"
  >
    <ScInput v-model="keyword" clearable placeholder="输入关键字试试" />
    <ScInput v-model="text" clearable placeholder="可清空" />
    <ScInput size="large" placeholder="大号" />
    <ScInput size="small" placeholder="小号" />
    <ScInput disabled value="禁用状态" />
    <ScInput readonly value="只读状态" />
  </ScExampleBlock>
</template>
