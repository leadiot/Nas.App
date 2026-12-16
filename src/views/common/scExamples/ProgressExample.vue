<script setup>
import { onBeforeUnmount, onMounted, ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScProgress from "@/components/ScProgress.vue";

// 实时演示：模拟令牌页倒计时进度自动推进
const value = ref(68);
let timer = null;
onMounted(() => {
  timer = window.setInterval(() => {
    value.value = value.value >= 100 ? 0 : value.value + 1;
  }, 120);
});
onBeforeUnmount(() => {
  if (timer) window.clearInterval(timer);
});

const code = `<script setup>
import ScProgress from "@/components/ScProgress.vue";
<\/script>

<template>
  <!-- 确定性进度：value 0..max（默认 max=100） -->
  <ScProgress :value="progress" />
  <ScProgress :value="68" type="primary" />
  <ScProgress :value="92" type="success" />
  <ScProgress :value="50" type="warning" />
  <ScProgress :value="20" type="danger" />

  <!-- 非 100 满值 / 局部覆盖高度 -->
  <ScProgress :value="3" :max="5" type="primary" />
  <ScProgress :value="45" style="--sc-progress-height: 10px" />
</template>`;

const propsInfo = [
  { name: "value", type: "number", default: "0", desc: "当前进度（0 ~ max）" },
  { name: "max", type: "number", default: "100", desc: "满值，与 value 一起算百分比" },
  {
    name: "type",
    type: "secondary | primary | success | warning | danger",
    default: "secondary",
    desc: "填充语义色",
  },
];
</script>

<template>
  <ScExampleBlock
    title="ScProgress"
    description="sc 体系只读线性进度条（对齐 Nas.Android LinearProgressIndicator），用于倒计时、上传、存储用量等确定性进度。$attrs 透传 class/style/aria-*；局部可用 --sc-progress-height / --sc-progress-track / --sc-progress-fill / --sc-progress-transition 覆盖。可拖动的 range 属于表单控件，不是本组件职责。"
    :code="code"
    :props-info="propsInfo"
  >
    <div class="progress-column">
      <ScProgress :value="value" />
      <ScProgress :value="68" type="primary" />
      <ScProgress :value="92" type="success" />
      <ScProgress :value="50" type="warning" />
      <ScProgress :value="20" type="danger" />
      <ScProgress :value="3" :max="5" type="primary" />
      <ScProgress :value="45" type="success" style="--sc-progress-height: 10px" />
    </div>
  </ScExampleBlock>
</template>

<style scoped>
/* 展示块本身是 flex-wrap；进度条要占满整行，故用单列容器承载 */
.progress-column {
  display: grid;
  width: 100%;
  gap: var(--sc-space-3);
}
</style>
