<!--
 * ScSlider —— sc 体系可拖动滑杆（原生 input[type=range] 的皮肤统一层）。
 *
 * 与 ScProgress 读写分离：ScProgress 是只读进度指示器（role=progressbar），
 * 本组件是输入控件（原生 slider 语义 + 键盘操作 + v-model），不要互相替代。
 * 统一桌面音频播放器（深色皮肤）与移动端音视频（浅色皮肤）四处的轨道/滑块外观。
 *
 * $attrs（@input / @change / aria-* / class / style）透传到原生 input；
 * 外观可用 --sc-slider-track / --sc-slider-fill / --sc-slider-thumb /
 * --sc-slider-track-height / --sc-slider-thumb-size / --sc-slider-height 覆盖。
-->
<script setup>
import { computed } from "vue";

const model = defineModel({ type: Number, default: 0 });

const props = defineProps({
  min: { type: Number, default: 0 },
  max: { type: Number, default: 100 },
  step: { type: Number, default: 1 },
  disabled: { type: Boolean, default: false },
  /** light：浅色 sc 令牌（默认）；dark：深色播放器皮肤（白滑块 / 半透明轨道） */
  variant: {
    type: String,
    default: "light",
    validator: (v) => ["light", "dark"].includes(v),
  },
});

const percent = computed(() => {
  const span = props.max - props.min;
  if (!Number.isFinite(span) || span <= 0) return 0;
  return Math.min(100, Math.max(0, ((model.value - props.min) / span) * 100));
});

function onInput(event) {
  model.value = Number(event.target.value);
}
</script>

<template>
  <input
    type="range"
    class="sc-slider"
    :class="`sc-slider--${variant}`"
    :min="min"
    :max="max"
    :step="step"
    :disabled="disabled"
    :value="model"
    :style="{ '--sc-slider-percent': `${percent}%` }"
    @input="onInput"
    v-bind="$attrs"
  />
</template>

<style scoped>
.sc-slider {
  width: 100%;
  min-width: 0;
  height: var(--sc-slider-height, 20px);
  margin: 0;
  padding: 0;
  border: 0;
  background: transparent;
  appearance: none;
  -webkit-appearance: none;
  cursor: pointer;
}

.sc-slider:disabled {
  opacity: var(--sc-disabled-opacity);
  cursor: not-allowed;
}

.sc-slider:focus-visible {
  outline: 2px solid var(--sc-primary);
  outline-offset: 2px;
}

/* 已填充部分用渐变画在轨道上， Firefox / WebKit 同一套变量 */
.sc-slider::-webkit-slider-runnable-track {
  height: var(--sc-slider-track-height, 6px);
  border-radius: 999px;
  background: linear-gradient(
    to right,
    var(--sc-slider-fill, var(--sc-secondary)) var(--sc-slider-percent, 0%),
    var(--sc-slider-track, var(--sc-outline)) var(--sc-slider-percent, 0%)
  );
}

.sc-slider::-webkit-slider-thumb {
  width: var(--sc-slider-thumb-size, 12px);
  height: var(--sc-slider-thumb-size, 12px);
  margin-top: calc((var(--sc-slider-track-height, 6px) - var(--sc-slider-thumb-size, 12px)) / 2);
  border: 0;
  border-radius: 50%;
  background: var(--sc-slider-thumb, var(--sc-secondary));
  appearance: none;
  -webkit-appearance: none;
}

.sc-slider::-moz-range-track {
  height: var(--sc-slider-track-height, 6px);
  border-radius: 999px;
  background: linear-gradient(
    to right,
    var(--sc-slider-fill, var(--sc-secondary)) var(--sc-slider-percent, 0%),
    var(--sc-slider-track, var(--sc-outline)) var(--sc-slider-percent, 0%)
  );
}

.sc-slider::-moz-range-thumb {
  width: var(--sc-slider-thumb-size, 12px);
  height: var(--sc-slider-thumb-size, 12px);
  border: 0;
  border-radius: 50%;
  background: var(--sc-slider-thumb, var(--sc-secondary));
}

/* 深色播放器：白色滑块 + 半透明轨道 + 主题色填充（--sc-primary 即 --accent） */
.sc-slider--dark {
  --sc-slider-track: rgba(255, 255, 255, 0.2);
  --sc-slider-fill: var(--sc-primary);
  --sc-slider-thumb: #fff;
}
</style>
