<!--
 * ScCheckbox —— sc 体系复选框，统一全应用列表多选的选择图标。
 * 隐藏的原生 input[type=checkbox] 覆盖组件区域，保留键盘、表单与无障碍语义；
 * 视觉层用 ScIcon 渲染 check_box / check_box_outline_blank /
 * indeterminate_check_box_outline，颜色统一走 --sc-primary / --sc-on-surface-hint。
 * 支持 v-model 或 :checked + @change（与 ScSwitch 同口径）；$attrs 透传到原生 input，
 * 因此 @click.stop 等事件可直接挂在组件上。
 -->
<script setup>
import { computed } from "vue";
import ScIcon from "./ScIcon.vue";

defineOptions({ inheritAttrs: false });

const props = defineProps({
  modelValue: { type: Boolean, default: false },
  checked: { type: Boolean, default: false },
  indeterminate: { type: Boolean, default: false },
  disabled: { type: Boolean, default: false },
  /** 图标显示尺寸（px 或 CSS 长度），默认 20 */
  size: { type: [Number, String], default: 20 },
});

const emit = defineEmits(["update:modelValue", "change"]);

const isChecked = computed(() => props.modelValue || props.checked);
const iconName = computed(() => {
  if (props.indeterminate) return "indeterminate_check_box_outline";
  return isChecked.value ? "check_box" : "check_box_outline_blank";
});

function onChange(event) {
  emit("update:modelValue", event.target.checked);
  emit("change", event.target.checked);
}
</script>

<template>
  <label
    class="sc-checkbox"
    :class="{ 'is-checked': isChecked || indeterminate, 'is-disabled': disabled }"
  >
    <input
      class="sc-checkbox__input"
      type="checkbox"
      :checked="isChecked"
      :indeterminate="indeterminate"
      :disabled="disabled"
      v-bind="$attrs"
      @change="onChange"
    />
    <ScIcon class="sc-checkbox__icon" :name="iconName" :size="size" />
  </label>
</template>

<style scoped>
.sc-checkbox {
  position: relative;
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  color: var(--sc-on-surface-hint);
  cursor: pointer;
}

.sc-checkbox.is-checked {
  color: var(--sc-primary);
}

.sc-checkbox.is-disabled {
  opacity: var(--sc-disabled-opacity);
  cursor: not-allowed;
}

.sc-checkbox__input {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  margin: 0;
  opacity: 0;
  cursor: inherit;
}

.sc-checkbox__icon {
  display: block;
  pointer-events: none;
}

.sc-checkbox__input:focus-visible ~ .sc-checkbox__icon {
  outline: 2px solid var(--sc-focus-ring);
  outline-offset: 2px;
  border-radius: var(--sc-radius-sm);
}
</style>
