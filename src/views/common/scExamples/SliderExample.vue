<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScSlider from "@/components/ScSlider.vue";

// 实时演示：一个可拖动值 + 一个深色皮肤示例
const value = ref(35);
const volume = ref(80);

const code = `<script setup>
import { ref } from "vue";
import ScSlider from "@/components/ScSlider.vue";

const seek = ref(30);
<\/script>

<template>
  <!-- 浅色：音视频进度，v-model 驱动；@input/@change 可做两阶段 seek -->
  <ScSlider v-model="seek" :max="100" @change="onCommit" />

  <!-- 深色播放器皮肤（桌面音频 / 移动视频控制条） -->
  <ScSlider v-model="seek" variant="dark" :max="100" />

  <!-- 非 0..100 区间 / 步长 / 禁用 -->
  <ScSlider :model-value="0.6" :max="1" :step="0.05" />
  <ScSlider :model-value="50" disabled />
</template>`;

const propsInfo = [
  { name: "v-model", type: "number", default: "0", desc: "当前值（min ~ max）" },
  { name: "min / max", type: "number", default: "0 / 100", desc: "取值范围" },
  { name: "step", type: "number", default: "1", desc: "步长" },
  { name: "disabled", type: "boolean", default: "false", desc: "禁用拖动" },
  {
    name: "variant",
    type: "light | dark",
    default: "light",
    desc: "浅色 sc 令牌 / 深色播放器皮肤",
  },
];
</script>

<template>
  <ScExampleBlock
    title="ScSlider"
    description="sc 体系可拖动滑杆，统一原生 input[type=range] 在桌面音频播放器与移动端音视频里的轨道 / 填充 / 滑块皮肤。与 ScProgress 读写分离：本组件是输入控件（原生 slider 语义 + 键盘操作 + v-model），@input / @change / aria-* 经 $attrs 透传；外观可用 --sc-slider-track / --sc-slider-fill / --sc-slider-thumb / --sc-slider-track-height / --sc-slider-thumb-size / --sc-slider-height 覆盖。"
    :code="code"
    :props-info="propsInfo"
  >
    <div class="slider-column">
      <div class="slider-row">
        <span class="slider-caption">浅色 · 进度 {{ value }}%</span>
        <ScSlider v-model="value" :max="100" />
      </div>
      <div class="slider-row slider-row--dark">
        <span class="slider-caption">深色 · 音量 {{ volume }}%</span>
        <ScSlider v-model="volume" variant="dark" :max="100" />
      </div>
      <div class="slider-row">
        <span class="slider-caption">步长 0.05 · 取值 0.6（0..1）</span>
        <ScSlider :model-value="0.6" :max="1" :step="0.05" />
      </div>
      <div class="slider-row">
        <span class="slider-caption">禁用</span>
        <ScSlider :model-value="40" disabled />
      </div>
    </div>
  </ScExampleBlock>
</template>

<style scoped>
/* 展示块是 flex-wrap；滑杆用单列容器承载 */
.slider-column {
  display: grid;
  width: 100%;
  gap: var(--sc-space-4);
}

.slider-row {
  display: grid;
  gap: 8px;
}

.slider-caption {
  color: var(--sc-on-surface-variant);
  font-size: var(--sc-font-sm);
}

/* 深色皮肤放在深色底上演示，模拟播放器控制条 */
.slider-row--dark {
  padding: 12px;
  border-radius: var(--sc-radius-md);
  background: #14161b;
}

.slider-row--dark .slider-caption {
  color: #e6e9ef;
}
</style>
