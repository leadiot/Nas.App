<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScSwitch from "@/components/ScSwitch.vue";

const wifiOnly = ref(true);
const autoClean = ref(false);

const code = `<script setup>
import { ref } from "vue";
import ScSwitch from "@/components/ScSwitch.vue";

const wifiOnly = ref(true);
<\/script>

<template>
  <!-- v-model 绑定 Boolean，aria-label 走 $attrs 透传到原生 input -->
  <ScSwitch v-model="wifiOnly" aria-label="仅 Wi-Fi 同步" />

  <!-- 禁用态 -->
  <ScSwitch :model-value="true" disabled aria-label="不可修改" />

  <!-- 需要副作用时监听 change -->
  <ScSwitch v-model="wifiOnly" @change="onChange" />
</template>`;

const propsInfo = [
  { name: "modelValue", type: "boolean", default: "false", desc: "开关状态（v-model）" },
  { name: "disabled", type: "boolean", default: "false", desc: "禁用态，同时作用于原生 input" },
  { name: "$attrs", type: "—", default: "—", desc: "aria-label / name 等透传到隐藏的原生 checkbox" },
  { name: "change", type: "event", default: "—", desc: "状态变化时触发，参数为新状态 Boolean" },
  { name: "平台外观", type: "—", default: "—", desc: "桌面 40x22 白点；data-platform=mobile 时 44x26 表面色圆点" },
];
</script>

<template>
  <ScExampleBlock title="ScSwitch" description="sc 体系开关：保留原生 checkbox + label 语义（键盘可聚焦、role=switch），颜色与焦点环走 sc 令牌，尺寸按 data-platform 在桌面 / 移动端差异化。v-model 只负责状态，业务副作用留在页面的 change 回调。"
    :code="code" :props-info="propsInfo">
    <div style="display: flex; flex-direction: column; gap: 16px; width: 100%; max-width: 320px">
      <div style="display: flex; align-items: center; justify-content: space-between; gap: 12px">
        <span style="font-size: var(--sc-font-md); color: var(--sc-on-surface)">仅 Wi-Fi 同步</span>
        <ScSwitch v-model="wifiOnly" aria-label="仅 Wi-Fi 同步" />
      </div>
      <div style="display: flex; align-items: center; justify-content: space-between; gap: 12px">
        <span style="font-size: var(--sc-font-md); color: var(--sc-on-surface)">自动清理</span>
        <ScSwitch v-model="autoClean" aria-label="自动清理" />
      </div>
      <div style="display: flex; align-items: center; justify-content: space-between; gap: 12px">
        <span style="font-size: var(--sc-font-md); color: var(--sc-on-surface-variant)">禁用（开）</span>
        <ScSwitch :model-value="true" disabled aria-label="禁用开关" />
      </div>
      <p style="margin: 0; font-size: var(--sc-font-sm); color: var(--sc-on-surface-variant)">
        当前：仅 Wi-Fi {{ wifiOnly ? "开" : "关" }}，自动清理 {{ autoClean ? "开" : "关" }}
      </p>
    </div>
  </ScExampleBlock>
</template>
