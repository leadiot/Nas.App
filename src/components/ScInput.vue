<!--
 * ScInput —— sc 体系输入框。对齐旧 .input，改用 sc 令牌，增加前后缀槽与可清空。
 * 通过 v-model 双向绑定；透传原生属性（type/placeholder/maxlength 等）。
 -->
<script setup>
import { computed } from "vue";
import ScIcon from "./ScIcon.vue";

const props = defineProps({
  modelValue: { type: [String, Number], default: "" },
  type: { type: String, default: "text" },
  clearable: { type: Boolean, default: false },
  disabled: { type: Boolean, default: false },
  readonly: { type: Boolean, default: false },
  size: {
    type: String,
    default: "default",
    validator: (v) => ["default", "large", "small"].includes(v),
  },
});

const emit = defineEmits(["update:modelValue", "clear", "focus", "blur"]);

const hasValue = computed(
  () => props.modelValue !== "" && props.modelValue !== null && props.modelValue !== undefined,
);

function onInput(event) {
  emit("update:modelValue", event.target.value);
}
function clear() {
  emit("update:modelValue", "");
  emit("clear");
}
</script>

<template>
  <div
    class="sc-input"
    :class="[
      `sc-input--${size}`,
      { 'is-disabled': disabled, 'is-clearable': clearable && hasValue && !disabled && !readonly },
    ]"
  >
    <span v-if="$slots.prefix" class="sc-input__affix"><slot name="prefix" /></span>
    <input
      class="sc-input__inner"
      :type="type"
      :value="modelValue"
      :disabled="disabled"
      :readonly="readonly"
      v-bind="$attrs"
      @input="onInput"
      @focus="emit('focus', $event)"
      @blur="emit('blur', $event)"
    />
    <button
      v-if="clearable && hasValue && !disabled && !readonly"
      type="button"
      class="sc-input__clear"
      :aria-label="$t('common.action.clear')"
      @click="clear"
    >
      <ScIcon name="close" />
    </button>
    <span v-else-if="$slots.suffix" class="sc-input__affix"><slot name="suffix" /></span>
  </div>
</template>

<style scoped>
.sc-input {
  display: inline-flex;
  align-items: center;
  gap: var(--sc-space-2);
  height: 32px;
  padding: 0 10px;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-sm);
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  transition: border-color var(--sc-motion-fast) var(--sc-ease);
}
.sc-input:focus-within {
  border-color: var(--sc-focus-ring);
}
.sc-input.is-disabled {
  opacity: var(--sc-disabled-opacity);
  cursor: not-allowed;
}
.sc-input--large {
  height: 40px;
  font-size: var(--sc-font-lg);
}
.sc-input--small {
  height: 26px;
  font-size: var(--sc-font-xs);
}

.sc-input__inner {
  flex: 1;
  min-width: 0;
  height: 100%;
  padding: 0;
  border: none;
  outline: none;
  background: transparent;
  color: inherit;
  font: inherit;
}
.sc-input__inner::placeholder {
  color: var(--sc-on-surface-hint);
}

.sc-input__affix {
  display: inline-flex;
  flex: none;
  align-items: center;
  color: var(--sc-on-surface-hint);
}
.sc-input__affix :deep(svg) {
  width: 16px;
  height: 16px;
}

.sc-input__clear {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 18px;
  height: 18px;
  padding: 0;
  border: none;
  border-radius: 50%;
  background: var(--sc-hover);
  color: var(--sc-on-surface-hint);
  cursor: pointer;
}
.sc-input__clear svg {
  width: 12px;
  height: 12px;
}
</style>
