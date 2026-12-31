<!--
 * ScRadio —— sc 体系单选按钮，与 ScCheckbox 同构。
 * 隐藏的原生 input[type=radio] 覆盖组件区域，保留键盘、表单与无障碍语义；
 * 视觉层用 ScIcon 渲染 radio_button_checked / radio_button_unchecked，
 * 颜色统一走 --sc-primary / --sc-on-surface-hint。
 * 支持两种口径：
 *   1) v-model + 同 name 分组互斥（modelValue 为选项值，@change 发所选项的 value）；
 *   2) :checked + @change 受控（modelValue 为 Boolean 或未绑定，@change 发 Boolean）。
 * 可选默认插槽作为标签文本；$attrs（name / aria-label / @click.stop 等）透传到原生 input。
 -->
<script setup>
import { computed, useAttrs } from "vue";
import ScIcon from "./ScIcon.vue";

defineOptions({ inheritAttrs: false });

const props = defineProps({
  /** v-model 绑定的当前值；Boolean 时按布尔单选处理 */
  modelValue: { type: [String, Number, Boolean], default: null },
  /** 受控选中状态（未绑定 v-model 时生效） */
  checked: { type: Boolean, default: false },
  /** 本选项的值，配合 v-model 与同 name 分组使用 */
  value: { type: [String, Number, Boolean], default: "on" },
  disabled: { type: Boolean, default: false },
  /** 图标显示尺寸（px 或 CSS 长度），默认 20 */
  size: { type: [Number, String], default: 20 },
});

const emit = defineEmits(["update:modelValue", "change"]);
const attrs = useAttrs();

const hasModelBinding = computed(() => "onUpdate:modelValue" in attrs);
const booleanMode = computed(() => !hasModelBinding.value || typeof props.modelValue === "boolean");
const isChecked = computed(() =>
  booleanMode.value
    ? (hasModelBinding.value ? props.modelValue : props.checked)
    : props.modelValue === props.value,
);
const iconName = computed(() => isChecked.value ? "radio_button_checked" : "radio_button_unchecked");

const inputAttrs = computed(() => {
  const { "onUpdate:modelValue": _ignored, ...rest } = attrs;
  return rest;
});

function onChange() {
  const next = booleanMode.value ? true : props.value;
  emit("update:modelValue", next);
  emit("change", next);
}
</script>

<template>
  <label
    class="sc-radio"
    :class="{
      'is-checked': isChecked,
      'is-disabled': disabled,
      'has-label': $slots.default,
    }"
  >
    <input
      class="sc-radio__input"
      type="radio"
      :checked="isChecked"
      :value="value"
      :disabled="disabled"
      v-bind="inputAttrs"
      @change="onChange"
    />
    <ScIcon class="sc-radio__icon" :name="iconName" :size="size" />
    <span v-if="$slots.default" class="sc-radio__label"><slot /></span>
  </label>
</template>

<style scoped>
.sc-radio {
  position: relative;
  display: inline-flex;
  flex: none;
  align-items: center;
  gap: var(--sc-space-2);
  width: 24px;
  height: 24px;
  color: var(--sc-on-surface-hint);
  cursor: pointer;
}

.sc-radio.has-label {
  width: auto;
  min-height: 24px;
}

.sc-radio.is-checked {
  color: var(--sc-primary);
}

.sc-radio.is-disabled {
  opacity: var(--sc-disabled-opacity);
  cursor: not-allowed;
}

.sc-radio__input {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  margin: 0;
  opacity: 0;
  cursor: inherit;
}

.sc-radio__icon {
  display: block;
  flex: none;
  pointer-events: none;
}

.sc-radio__label {
  font-size: var(--sc-font-md);
  color: var(--sc-on-surface);
}

.sc-radio.is-disabled .sc-radio__label {
  color: var(--sc-on-surface-hint);
}

.sc-radio__input:focus-visible ~ .sc-radio__icon {
  outline: 2px solid var(--sc-focus-ring);
  outline-offset: 2px;
  border-radius: 50%;
}
</style>
