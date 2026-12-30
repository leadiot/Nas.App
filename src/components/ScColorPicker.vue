<!--
 * ScColorPicker —— sc 体系颜色选择器（原生 input[type=color] 的统一皮肤层）。
 *
 * 与 ScInput 同尺寸基线：取色块（叠加透明原生 color 输入，点击直接唤起系统取色器，
 * 保留原生键盘操作与无障碍语义）+ 可选 Hex 文本输入 + 可选预设色块。
 * v-model 固定为小写 #rrggbb；3 位简写（#abc / abc）在提交或外部传入时自动补全为 6 位。
 * Hex 输入：满足 6 位即实时同步 v-model，失焦 / 回车时规整并触发 change，Esc 撤销本次编辑。
 * 需要保留原生交互但自定义外观（如富文本工具栏的 A / 色条按钮）时，用 trigger 插槽提供内容。
 * 外观可用 --sc-color-picker-control / --sc-color-picker-preset 覆盖取色块与预设色块边长。
-->
<script setup>
import { computed, ref, watch } from "vue";

const HEX_RE = /^#?([0-9a-f]{3}|[0-9a-f]{6})$/i;
const FULL_HEX_RE = /^#?[0-9a-f]{6}$/i;

/** 规整为小写 #rrggbb；非法输入返回空串。 */
function normalizeColor(input) {
  if (typeof input !== "string") return "";
  const text = input.trim();
  if (!HEX_RE.test(text)) return "";
  let hex = text.replace(/^#/, "").toLowerCase();
  if (hex.length === 3) {
    hex = hex
      .split("")
      .map((c) => c + c)
      .join("");
  }
  return `#${hex}`;
}

const props = defineProps({
  /** 是否显示右侧 Hex 输入框 */
  showHex: { type: Boolean, default: true },
  /** 预设色块（#rrggbb），点击即选中并触发 change */
  presets: { type: Array, default: () => [] },
  disabled: { type: Boolean, default: false },
  /** 尺寸，与 ScInput 对齐 */
  size: {
    type: String,
    default: "default",
    validator: (v) => ["default", "large", "small"].includes(v),
  },
  /** 无障碍名称，同时作为取色块 title */
  ariaLabel: { type: String, default: "" },
});

const model = defineModel({ type: String, default: "#000000" });
const emit = defineEmits(["change"]);

/** 当前生效颜色：模型非法时回退 #000000，保证原生取色输入始终合法 */
const color = computed(() => normalizeColor(model.value) || "#000000");
const presetList = computed(() => [
  ...new Set(props.presets.map(normalizeColor).filter(Boolean)),
]);

const hexDraft = ref(color.value.toUpperCase());
const hexFocused = ref(false);
let hexDirty = false;
let cancelHex = false;

// 外部（原生取色器 / 预设 / 父组件）改值时同步 Hex 输入；用户正在输入时不打断光标。
watch(color, (value) => {
  if (!hexFocused.value) {
    hexDraft.value = value.toUpperCase();
  }
});

function setColor(value, notify = false) {
  const next = normalizeColor(value);
  if (!next) return;
  if (next !== model.value) {
    model.value = next;
  }
  if (notify) {
    emit("change", next);
  }
}

/* ---------- 原生取色输入：input 实时同步，change 在关闭取色器时确认 ---------- */

function onNativeInput(event) {
  setColor(event.target.value);
}

function onNativeChange(event) {
  setColor(event.target.value, true);
}

/* ---------- Hex 文本输入 ---------- */

function onHexInput(event) {
  const raw = event.target.value;
  hexDraft.value = raw;
  hexDirty = true;
  // 输入过程中只在完整的 6 位时实时同步，避免 3 位简写提前命中又被打断
  if (!FULL_HEX_RE.test(raw.trim())) return;
  setColor(raw);
}

function onHexBlur() {
  hexFocused.value = false;
  if (cancelHex) {
    cancelHex = false;
    hexDirty = false;
    hexDraft.value = color.value.toUpperCase();
    return;
  }
  if (hexDirty) {
    hexDirty = false;
    const next = normalizeColor(hexDraft.value);
    if (next) {
      setColor(next, true);
    }
  }
  hexDraft.value = color.value.toUpperCase();
}

function cancelHexEdit(event) {
  cancelHex = true;
  hexDirty = false;
  hexDraft.value = color.value.toUpperCase();
  event.target.blur();
}
</script>

<template>
  <div
    class="sc-color-picker"
    :class="[`sc-color-picker--${props.size}`, { 'is-disabled': props.disabled }]"
  >
    <label
      class="sc-color-picker__swatch"
      :class="{ 'is-custom': Boolean($slots.trigger) }"
      :style="{ '--sc-color-picker-value': color }"
      :title="props.ariaLabel || undefined"
    >
      <slot name="trigger" :color="color" />
      <input
        class="sc-color-picker__native"
        type="color"
        :value="color"
        :disabled="props.disabled"
        :aria-label="props.ariaLabel || undefined"
        @input="onNativeInput"
        @change="onNativeChange"
      />
    </label>

    <input
      v-if="props.showHex"
      class="sc-color-picker__hex"
      type="text"
      inputmode="text"
      spellcheck="false"
      autocomplete="off"
      maxlength="7"
      :value="hexDraft"
      :disabled="props.disabled"
      :aria-label="props.ariaLabel || undefined"
      @focus="hexFocused = true"
      @blur="onHexBlur"
      @input="onHexInput"
      @keydown.enter.prevent="$event.target.blur()"
      @keydown.esc.prevent="cancelHexEdit"
    />

    <div v-if="presetList.length" class="sc-color-picker__presets" role="group">
      <button
        v-for="preset in presetList"
        :key="preset"
        type="button"
        class="sc-color-picker__preset"
        :class="{ 'is-active': preset === color }"
        :style="{ '--sc-color-picker-value': preset }"
        :aria-label="preset"
        :aria-pressed="preset === color"
        :disabled="props.disabled"
        @click="setColor(preset, true)"
      ></button>
    </div>
  </div>
</template>

<style scoped>
.sc-color-picker {
  --sc-color-picker-control: 32px;
  --sc-color-picker-preset: 20px;

  display: inline-flex;
  align-items: center;
  gap: var(--sc-space-2);
  max-width: 100%;
  color: var(--sc-on-surface);
  font-size: var(--sc-font-sm);
}
.sc-color-picker--small {
  --sc-color-picker-control: 26px;
  --sc-color-picker-preset: 16px;

  font-size: var(--sc-font-xs);
}
.sc-color-picker--large {
  --sc-color-picker-control: 40px;
  --sc-color-picker-preset: 24px;

  font-size: var(--sc-font-lg);
}
.sc-color-picker.is-disabled {
  opacity: var(--sc-disabled-opacity);
}

/* ---------- 取色块：外观显示颜色，透明原生 color 输入铺满作为点击 / 键盘入口 ---------- */
.sc-color-picker__swatch {
  position: relative;
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  box-sizing: border-box;
  width: var(--sc-color-picker-control);
  height: var(--sc-color-picker-control);
  overflow: hidden;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-sm);
  background: var(--sc-color-picker-value);
  cursor: pointer;
  transition: border-color var(--sc-motion-fast) var(--sc-ease);
}
.sc-color-picker__swatch:hover {
  border-color: var(--sc-outline-strong);
}
.sc-color-picker.is-disabled .sc-color-picker__swatch {
  cursor: not-allowed;
}
.sc-color-picker__swatch:has(.sc-color-picker__native:focus-visible) {
  outline: 2px solid var(--sc-focus-ring);
  outline-offset: 2px;
}

/* 自定义 trigger：不显示默认色块外观，尺寸与背景交给使用方 */
.sc-color-picker__swatch.is-custom {
  width: auto;
  height: auto;
  overflow: visible;
  border: 0;
  border-radius: 0;
  background: transparent;
}

.sc-color-picker__native {
  position: absolute;
  top: 0;
  right: 0;
  bottom: 0;
  left: 0;
  width: 100%;
  height: 100%;
  padding: 0;
  border: 0;
  opacity: 0;
  cursor: inherit;
}

/* ---------- Hex 输入 ---------- */
.sc-color-picker__hex {
  box-sizing: border-box;
  width: calc(var(--sc-color-picker-control) * 2.75);
  min-width: 0;
  height: var(--sc-color-picker-control);
  padding: 0 10px;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-sm);
  outline: none;
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: inherit;
  letter-spacing: 0.02em;
  transition: border-color var(--sc-motion-fast) var(--sc-ease);
}
.sc-color-picker__hex:hover:not(:disabled) {
  border-color: var(--sc-outline-strong);
}
.sc-color-picker__hex:focus {
  border-color: var(--sc-focus-ring);
}
.sc-color-picker__hex:disabled {
  cursor: not-allowed;
}

/* ---------- 预设色块 ---------- */
.sc-color-picker__presets {
  display: inline-flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--sc-space-1);
}
.sc-color-picker__preset {
  box-sizing: border-box;
  width: var(--sc-color-picker-preset);
  height: var(--sc-color-picker-preset);
  padding: 0;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-xs);
  background: var(--sc-color-picker-value);
  cursor: pointer;
  transition: transform var(--sc-motion-fast) var(--sc-ease),
    box-shadow var(--sc-motion-fast) var(--sc-ease);
}
.sc-color-picker__preset:hover:not(:disabled) {
  transform: scale(1.08);
}
.sc-color-picker__preset:focus-visible {
  outline: 2px solid var(--sc-focus-ring);
  outline-offset: 2px;
}
.sc-color-picker__preset.is-active {
  box-shadow: 0 0 0 2px var(--sc-surface), 0 0 0 4px var(--sc-focus-ring);
}
.sc-color-picker__preset:disabled {
  cursor: not-allowed;
}
</style>
