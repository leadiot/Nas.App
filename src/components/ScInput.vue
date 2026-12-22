<!--
 * ScInput —— sc 体系输入框。对齐旧 .input，改用 sc 令牌，支持边框内 prefix/suffix 与
 * prefix-icon/suffix-icon、边框外 prepend/append 与可清空；v-model 支持 .number/.trim，透传原生属性。
 -->
<script setup>
import { computed, useSlots } from "vue";
import ScIcon from "./ScIcon.vue";

const props = defineProps({
  modelValue: { type: [String, Number], default: "" },
  type: { type: String, default: "text" },
  clearable: { type: Boolean, default: true },
  disabled: { type: Boolean, default: false },
  readonly: { type: Boolean, default: false },
  size: {
    type: String,
    default: "default",
    validator: (v) => ["default", "large", "small"].includes(v),
  },
  // 边框内的图标快捷写法，与 prefix/suffix 槽互斥（槽优先）。
  prefixIcon: { type: String, default: "" },
  suffixIcon: { type: String, default: "" },
  // 边框外的前后置内容，与同名 slot 二选一（slot 优先）。
  prepend: { type: [String, Number], default: "" },
  append: { type: [String, Number], default: "" },
  modelModifiers: { type: Object, default: () => ({}) },
});

const emit = defineEmits(["update:modelValue", "clear", "focus", "blur"]);
const slots = useSlots();

const hasValue = computed(
  () => props.modelValue !== "" && props.modelValue !== null && props.modelValue !== undefined,
);
const hasText = (value) => value !== "" && value !== null && value !== undefined;
const hasPrepend = computed(() => Boolean(slots.prepend) || hasText(props.prepend));
const hasAppend = computed(() => Boolean(slots.append) || hasText(props.append));
const hasAffix = computed(() => hasPrepend.value || hasAppend.value);

function onInput(event) {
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
      {
        'is-disabled': disabled,
        'is-clearable': clearable && hasValue && !disabled && !readonly,
        'has-affix': hasAffix,
        'has-prepend': hasPrepend,
        'has-append': hasAppend,
      },
    ]"
  >
    <span v-if="hasPrepend" class="sc-input__prepend"><slot name="prepend">{{ prepend }}</slot></span>
    <div class="sc-input__control">
      <span v-if="$slots.prefix || prefixIcon" class="sc-input__affix">
        <slot name="prefix"><ScIcon v-if="prefixIcon" :name="prefixIcon" /></slot>
      </span>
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
      <span v-else-if="$slots.suffix || suffixIcon" class="sc-input__affix">
        <slot name="suffix"><ScIcon v-if="suffixIcon" :name="suffixIcon" /></slot>
      </span>
    </div>
    <span v-if="hasAppend" class="sc-input__append"><slot name="append">{{ append }}</slot></span>
  </div>
</template>

<style scoped>
.sc-input {
  display: inline-flex;
  align-items: center;
  gap: 0;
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

.sc-input__control {
  display: flex;
  flex: 1;
  min-width: 0;
  align-items: center;
  gap: var(--sc-space-2);
  height: 100%;
}

/* 有前后置块时把边框与内边距移到 control，三者共用同一高度与描边。 */
.sc-input.has-affix {
  padding: 0;
  border: none;
  border-radius: 0;
  background: transparent;
}
.sc-input.has-affix:focus-within {
  border-color: transparent;
}
.sc-input.has-affix .sc-input__control {
  box-sizing: border-box;
  padding: 0 10px;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-sm);
  background: var(--sc-surface);
  transition: border-color var(--sc-motion-fast) var(--sc-ease);
}
.sc-input.has-affix:focus-within .sc-input__control {
  position: relative;
  z-index: 1;
  border-color: var(--sc-focus-ring);
}
.sc-input.has-prepend .sc-input__control {
  border-left: 0;
  border-top-left-radius: 0;
  border-bottom-left-radius: 0;
}
.sc-input.has-append .sc-input__control {
  border-right: 0;
  border-top-right-radius: 0;
  border-bottom-right-radius: 0;
}

.sc-input__prepend,
.sc-input__append {
  display: inline-flex;
  flex: none;
  align-self: stretch;
  align-items: center;
  box-sizing: border-box;
  padding: 0 10px;
  border: 1px solid var(--sc-outline);
  background: var(--sc-surface-variant);
  color: var(--sc-on-surface-hint);
}
.sc-input__prepend {
  border-right: 0;
  border-top-left-radius: var(--sc-radius-sm);
  border-bottom-left-radius: var(--sc-radius-sm);
}
.sc-input__append {
  border-left: 0;
  border-top-right-radius: var(--sc-radius-sm);
  border-bottom-right-radius: var(--sc-radius-sm);
}
.sc-input__prepend :deep(svg),
.sc-input__append :deep(svg) {
  width: 16px;
  height: 16px;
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
  width: 28px;
  height: 28px;
  padding: 0;
  border: none;
  border-radius: 50%;
  background: transparent;
  color: var(--sc-on-surface-hint, var(--muted));
  cursor: pointer;
  transition: background-color var(--sc-motion-fast) var(--sc-ease),
    color var(--sc-motion-fast) var(--sc-ease);
}
.sc-input__clear:hover {
  background: var(--sc-surface-variant, var(--panel-alt));
  color: var(--sc-on-surface, var(--text));
}
.sc-input__clear svg {
  width: 16px;
  height: 16px;
}
</style>
