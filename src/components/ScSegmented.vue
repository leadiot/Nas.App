<!--
 * ScSegmented —— sc 体系分段选择器（Segmented Control，胶囊式单选组）。
 * 与 ScTabs（页内选项卡 / 下划线）区分：本组件是「一组互斥的分段按钮」，
 * 常用于筛选、枚举值切换；外观为带边框的胶囊容器 + 选中项抬起的表面色块。
 * 只负责「显示 + 选中 + 发事件」，不承载面板内容、不发起业务请求；
 * 切换后的副作用（重新请求、联动表单）由页面用 v-model / @change 处理。
 * 外观差异化沿用 ScPage 的 data-platform 机制：桌面 28px 行高、移动端 34px。
 -->
<script setup>
const props = defineProps({
  /** 当前选中项的 key（配合 v-model）；允许 null 表示「全部」等空值项 */
  modelValue: { type: [String, Number], default: null },
  /** [{ key, label | labelKey, disabled? }]；key 可为 null，labelKey 走 $t 国际化 */
  items: { type: Array, default: () => [] },
  /** radiogroup 的无障碍名称 */
  ariaLabel: { type: String, default: "" },
});

const emit = defineEmits(["update:modelValue", "change"]);

// 函数 ref 收集按钮 DOM，用于方向键移动焦点；不需要响应式。
const buttons = [];

function select(item) {
  if (item.disabled || item.key === props.modelValue) {
    return;
  }
  emit("update:modelValue", item.key);
  emit("change", item.key);
}

/** WAI-ARIA radiogroup 键盘模式：←/→/Home/End 移动焦点并自动选中，跳过禁用项。 */
function onKeydown(event, index) {
  const count = props.items.length;
  if (!count) {
    return;
  }
  let next = -1;
  if (event.key === "ArrowRight") next = (index + 1) % count;
  else if (event.key === "ArrowLeft") next = (index - 1 + count) % count;
  else if (event.key === "Home") next = 0;
  else if (event.key === "End") next = count - 1;
  if (next < 0) {
    return;
  }
  // 跳过禁用项（全禁用时不做任何移动）
  for (let step = 0; step < count; step += 1) {
    const candidate = (next + step) % count;
    if (!props.items[candidate].disabled) {
      next = candidate;
      break;
    }
    if (step === count - 1) {
      return;
    }
  }
  event.preventDefault();
  buttons[next]?.focus();
  select(props.items[next]);
}
</script>

<template>
  <div class="sc-segmented" role="radiogroup" :aria-label="ariaLabel || undefined">
    <button
      v-for="(item, index) in items"
      :key="item.key ?? index"
      :ref="(el) => { if (el) buttons[index] = el; }"
      type="button"
      role="radio"
      class="sc-segmented__item"
      :class="{ 'sc-segmented__item--active': item.key === modelValue }"
      :aria-checked="item.key === modelValue"
      :disabled="item.disabled"
      @click="select(item)"
      @keydown="onKeydown($event, index)"
    >
      {{ item.labelKey ? $t(item.labelKey) : item.label }}
    </button>
  </div>
</template>

<style scoped>
.sc-segmented {
  display: inline-flex;
  align-self: flex-start;
  padding: 2px;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-md);
  background: var(--sc-surface-variant);
}

.sc-segmented__item {
  height: 28px;
  padding: 0 var(--sc-space-3);
  border: none;
  border-radius: var(--sc-radius-sm);
  background: transparent;
  color: var(--sc-on-surface-variant);
  font-size: var(--sc-font-sm);
  cursor: pointer;
}

.sc-segmented__item--active {
  background: var(--sc-surface);
  color: var(--sc-primary);
  font-weight: 600;
  box-shadow: var(--sc-shadow-sm);
}

.sc-segmented__item:disabled {
  opacity: var(--sc-disabled-opacity);
  cursor: not-allowed;
}

.sc-segmented__item:focus-visible {
  outline: 2px solid var(--sc-focus-ring);
  outline-offset: 2px;
}
</style>

<!-- 平台差异化：属性挂在祖先壳层上，scoped 选择器无法命中，故单独用全局块。
     移动端加高分段按钮，与迁移前 .mobile .seg-item 的 34px 一致。 -->
<style>
/* 移动端容器为普通块级流，inline-flex 默认贴左；改成块级 + 自适应宽度 + 自动外边距，
   让胶囊条整体居中（与 ScTabs 移动端居中行为一致），不拉伸占满整行。 */
[data-platform="mobile"] .sc-segmented {
  display: flex;
  width: fit-content;
  align-self: center;
  margin-inline: auto;
}

[data-platform="mobile"] .sc-segmented__item {
  /* height: 34px; */
}
</style>
