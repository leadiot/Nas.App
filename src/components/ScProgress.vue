<!--
 * ScProgress —— sc 体系只读线性进度条（对齐 Nas.Android LinearProgressIndicator）。
 *
 * 只做「确定性进度」的只读指示：value / max 算出百分比，type 走语义色令牌。
 * 不含交互（可拖动的 range 属于表单控件，不是本组件职责，如桌面音频播放器的 .au-progress）。
 * $attrs（class / style / aria-label 等）透传到根元素；局部外观可用 CSS 变量覆盖：
 *   --sc-progress-height / --sc-progress-track / --sc-progress-fill / --sc-progress-transition
-->
<script setup>
import { computed } from "vue";

const props = defineProps({
  /** 当前进度（0 ~ max） */
  value: { type: Number, default: 0 },
  /** 满值，与 value 一起算百分比 */
  max: { type: Number, default: 100 },
  /** 填充语义色：secondary（默认）/ primary / success / warning / danger */
  type: {
    type: String,
    default: "secondary",
    validator: (v) => ["secondary", "primary", "success", "warning", "danger"].includes(v),
  },
});

const percent = computed(() => {
  if (!Number.isFinite(props.max) || props.max <= 0) return 0;
  return Math.min(100, Math.max(0, (props.value / props.max) * 100));
});
</script>

<template>
  <div
    class="sc-progress"
    :class="`sc-progress--${type}`"
    role="progressbar"
    aria-valuemin="0"
    :aria-valuemax="max"
    :aria-valuenow="value"
    v-bind="$attrs"
  >
    <i class="sc-progress__fill" :style="{ width: `${percent}%` }"></i>
  </div>
</template>

<style scoped>
.sc-progress {
  width: 100%;
  height: var(--sc-progress-height, 6px);
  overflow: hidden;
  border-radius: 999px;
  background: var(--sc-progress-track, var(--sc-outline));
}

.sc-progress__fill {
  display: block;
  height: 100%;
  background: var(--sc-progress-fill, var(--sc-secondary));
  transition: width var(--sc-progress-transition, 0.9s linear);
}

.sc-progress--primary {
  --sc-progress-fill: var(--sc-primary);
}

.sc-progress--success {
  --sc-progress-fill: var(--sc-success);
}

.sc-progress--warning {
  --sc-progress-fill: var(--sc-warning);
}

.sc-progress--danger {
  --sc-progress-fill: var(--sc-error);
}
</style>
