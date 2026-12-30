<!--
 * ScSwitch —— sc 体系开关。对齐旧 .switch 的原生 checkbox + label 语义，改用 sc 令牌。
 * v-model 绑定 Boolean；$attrs（aria-label / name 等）透传到隐藏的原生 input，
 * 因此保留键盘可访问性与表单语义；role="switch" 让辅助技术按开关播报。
 *
 * 外观差异化沿用 ScCard / ScTabs 的 data-platform 机制：桌面 40x22（白点），
 * 移动端 44x26（--sc-surface 圆点），与迁移前两端各自的尺寸一致。
 -->
<script setup>
defineOptions({ inheritAttrs: false });

defineProps({
  modelValue: { type: Boolean, default: false },
  disabled: { type: Boolean, default: false },
});

const emit = defineEmits(["update:modelValue", "change"]);

function onChange(event) {
  emit("update:modelValue", event.target.checked);
  emit("change", event.target.checked);
}
</script>

<template>
  <label class="sc-switch" :class="{ 'is-disabled': disabled }">
    <input
      class="sc-switch__input"
      type="checkbox"
      role="switch"
      :checked="modelValue"
      :disabled="disabled"
      v-bind="$attrs"
      @change="onChange"
    />
    <span class="sc-switch__track" aria-hidden="true" />
  </label>
</template>

<style scoped>
.sc-switch {
  /* 几何与圆点色由平台皮肤覆盖，均为局部变量，不污染全局令牌 */
  --sc-switch-w: 40px;
  --sc-switch-h: 22px;
  --sc-switch-thumb: 16px;
  --sc-switch-thumb-color: var(--sc-thumb);
  position: relative;
  display: inline-flex;
  flex: 0 0 auto;
  width: var(--sc-switch-w);
  height: var(--sc-switch-h);
}

.sc-switch__input {
  position: absolute;
  top: 0;
  right: 0;
  bottom: 0;
  left: 0;
  width: 100%;
  height: 100%;
  margin: 0;
  opacity: 0;
  cursor: pointer;
}

.sc-switch__track {
  position: relative;
  display: block;
  width: 100%;
  height: 100%;
  border-radius: var(--sc-radius-pill);
  background: var(--sc-outline);
  transition: background-color 0.15s var(--sc-ease);
}

.sc-switch__track::after {
  content: "";
  position: absolute;
  top: 3px;
  left: 3px;
  width: var(--sc-switch-thumb);
  height: var(--sc-switch-thumb);
  border-radius: 50%;
  background: var(--sc-switch-thumb-color);
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.25);
  transition: transform 0.15s var(--sc-ease);
}

.sc-switch__input:checked + .sc-switch__track {
  background: var(--sc-primary);
}

.sc-switch__input:checked + .sc-switch__track::after {
  transform: translateX(calc(var(--sc-switch-w) - var(--sc-switch-thumb) - 6px));
}

.sc-switch__input:focus-visible + .sc-switch__track {
  outline: 2px solid var(--sc-focus-ring);
  outline-offset: 2px;
}

.sc-switch.is-disabled .sc-switch__input {
  cursor: not-allowed;
}
.sc-switch.is-disabled .sc-switch__track {
  opacity: var(--sc-disabled-opacity);
}
</style>

<!-- 平台差异化：属性挂在祖先壳层上，scoped 选择器无法命中，故单独用全局块。 -->
<style>
[data-platform="mobile"] .sc-switch.sc-switch {
  --sc-switch-w: 44px;
  --sc-switch-h: 26px;
  --sc-switch-thumb: 20px;
  --sc-switch-thumb-color: var(--sc-surface);
}
</style>
