<!--
 * ScSelect —— sc 体系下拉选择器。对齐旧 .select，改用 sc 令牌，统一尺寸与焦点态。
 * 支持 items 数组（{ value, label | labelKey, disabled? }）与默认插槽自定义 <option>；
 * v-model 支持 .number / .trim，其余原生属性、class 与事件通过属性透传落到 <select> 根元素。
 -->
<script setup>
const props = defineProps({
  modelValue: { type: [String, Number, Boolean], default: "" },
  /** [{ value, label | labelKey, disabled? }]；labelKey 走 $t 国际化 */
  items: { type: Array, default: () => [] },
  disabled: { type: Boolean, default: false },
  size: {
    type: String,
    default: "default",
    validator: (v) => ["default", "large", "small"].includes(v),
  },
  ariaLabel: { type: String, default: "" },
  modelModifiers: { type: Object, default: () => ({}) },
});

const emit = defineEmits(["update:modelValue", "change"]);

function onChange(event) {
  let value = event.target.value;
  if (props.modelModifiers.trim && typeof value === "string") {
    value = value.trim();
  }
  if (props.modelModifiers.number) {
    const parsed = Number(value);
    if (!Number.isNaN(parsed)) {
      value = parsed;
    }
  }
  emit("update:modelValue", value);
  emit("change", event);
}
</script>

<template>
  <select
    class="sc-select"
    :class="[`sc-select--${size}`, { 'is-disabled': disabled }]"
    :value="modelValue"
    :disabled="disabled"
    :aria-label="ariaLabel || undefined"
    @change="onChange"
  >
    <slot>
      <option
        v-for="(item, index) in items"
        :key="item.value ?? index"
        :value="item.value"
        :disabled="item.disabled"
      >
        {{ item.labelKey ? $t(item.labelKey) : item.label }}
      </option>
    </slot>
  </select>
</template>

<style scoped>
.sc-select {
  height: 32px;
  padding: 0 10px;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-sm);
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  font: inherit;
  outline: none;
  transition: border-color var(--sc-motion-fast) var(--sc-ease);
}
.sc-select:focus {
  border-color: var(--sc-focus-ring);
}
.sc-select.is-disabled {
  opacity: var(--sc-disabled-opacity);
  cursor: not-allowed;
}
.sc-select--large {
  height: 40px;
  font-size: var(--sc-font-lg);
}
.sc-select--small {
  height: 26px;
  font-size: var(--sc-font-xs);
}
</style>
