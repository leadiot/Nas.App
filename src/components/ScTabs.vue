<!--
 * ScTabs —— sc 体系页内选项卡（容器 + 行，与 ScList/ScListItem 同一边界）。
 * 只负责「显示 + 选中 + 发事件」，不承载面板内容、不发起业务请求；
 * 切换后的副作用（如重新搜索）由页面用 v-model / @change 处理。
 * 外观差异化沿用 ScPage 的 data-platform 机制：桌面带 2px 下划线，移动端纯文字变色。
 -->
<script setup>
const props = defineProps({
  /** 当前选中项的 key（配合 v-model） */
  modelValue: { type: [String, Number], default: "" },
  /** [{ key, label | labelKey, disabled? }]；labelKey 走 $t 国际化 */
  items: { type: Array, default: () => [] },
  /** tablist 的无障碍名称 */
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

/** WAI-ARIA tabs 键盘模式：←/→/Home/End 移动焦点并自动激活，跳过禁用项。 */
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
  <div class="sc-tabs" role="tablist" :aria-label="ariaLabel || undefined">
    <button
      v-for="(item, index) in items"
      :key="item.key"
      :ref="(el) => { if (el) buttons[index] = el; }"
      type="button"
      role="tab"
      class="sc-tabs__item"
      :class="{ 'sc-tabs__item--active': item.key === modelValue }"
      :aria-selected="item.key === modelValue"
      :disabled="item.disabled"
      @click="select(item)"
      @keydown="onKeydown($event, index)"
    >
      {{ item.labelKey ? $t(item.labelKey) : item.label }}
    </button>
  </div>
</template>

<style scoped>
.sc-tabs {
  display: flex;
  gap: var(--sc-space-5);
  margin-top: var(--sc-space-4);
  padding: 0 var(--sc-space-1) var(--sc-space-2);
  border-bottom: 1px solid var(--sc-outline);
}

.sc-tabs__item {
  padding: 0 0 var(--sc-space-2);
  border: none;
  border-bottom: 2px solid transparent;
  background: transparent;
  color: var(--sc-on-surface-hint);
  font-size: var(--sc-font-md);
  cursor: pointer;
}

.sc-tabs__item--active {
  border-bottom-color: var(--sc-primary);
  color: var(--sc-primary);
  font-weight: 600;
}

.sc-tabs__item:disabled {
  opacity: var(--sc-disabled-opacity);
  cursor: not-allowed;
}

.sc-tabs__item:focus-visible {
  outline: 2px solid var(--sc-focus-ring);
  outline-offset: 2px;
}
</style>

<!-- 平台差异化：属性挂在祖先壳层上，scoped 选择器无法命中，故单独用全局块。
     移动端去下划线、间距收紧，与两端原 .tabs/.tab 的视觉保持一致。 -->
<style>
[data-platform="mobile"] .sc-tabs {
  margin-top: var(--sc-space-3);
}

[data-platform="mobile"] .sc-tabs__item {
  border-bottom: none;
}
</style>
