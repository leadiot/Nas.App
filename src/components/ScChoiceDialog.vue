<!--
 * ScChoiceDialog —— sc 体系单选弹层（对齐 Android AlertDialog.setSingleChoiceItems
 * / Material simple dialog），用于「模态 + 标题 + 显示当前值 + 点击即选」的值选择。
 * 与相邻组件分工：
 *   - ScSegmented：内联胶囊单选组，无遮罩 / 无标题，适合 2~4 项常驻筛选；
 *   - ScPopupMenu：锚定动作菜单，无遮罩 / 无标题 / 不显示当前值，选中即收起；
 *   - ScDialog：纯弹层壳，内容由页面填。
 * 职责边界：只负责「显示选项 + 标出当前值 + 发 select 事件」，不改值、不自动关窗。
 * 选择常带异步副作用（写配置 / 失败回滚 / 成功才关窗），值与显隐由页面掌控；
 * 因此这里没有 v-model，也不做相等守卫（点击当前项同样 emit），与 ScSegmented 的
 * v-model 契约刻意不同。关闭语义全部交给内层 ScDialog（返回键 / 遮罩 / @close），
 * 本组件不重复注册 useBackHandler。
 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScIcon from "@/components/ScIcon.vue";

const open = defineModel("open", { type: Boolean, default: false });

const props = defineProps({
  /** 对话框标题，同时作为 radiogroup 的默认无障碍名称 */
  title: { type: String, default: "" },
  /** [{ key, labelKey | label, disabled? }]；labelKey 走 $t 国际化 */
  items: { type: Array, default: () => [] },
  /** 当前选中项的 key，只读展示（选中项显示 check 图标） */
  value: { type: [String, Number], default: null },
  /** radiogroup 的无障碍名称，默认取 title */
  ariaLabel: { type: String, default: "" },
});

const emit = defineEmits(["select", "close"]);

// 函数 ref 收集按钮 DOM，供方向键移动焦点；不需要响应式。
const buttons = [];

function requestClose() {
  open.value = false;
  emit("close");
}

function select(item) {
  if (item.disabled) return;
  // 不改值、不关窗、不做相等守卫：副作用与显隐由页面决定。
  emit("select", item.key);
}

/** WAI-ARIA radiogroup 键盘模式：←/→/Home/End 移动焦点并选中，跳过禁用项。 */
function onKeydown(event, index) {
  const count = props.items.length;
  if (!count) return;
  let next = -1;
  if (event.key === "ArrowRight") next = (index + 1) % count;
  else if (event.key === "ArrowLeft") next = (index - 1 + count) % count;
  else if (event.key === "Home") next = 0;
  else if (event.key === "End") next = count - 1;
  if (next < 0) return;
  for (let step = 0; step < count; step += 1) {
    const candidate = (next + step) % count;
    if (!props.items[candidate].disabled) {
      next = candidate;
      break;
    }
    if (step === count - 1) return;
  }
  event.preventDefault();
  buttons[next]?.focus();
  select(props.items[next]);
}
</script>

<template>
  <ScDialog :open="open" :title="title" @close="requestClose">
    <div class="sc-choice-dialog__options" role="radiogroup" :aria-label="ariaLabel || title || undefined">
      <button
        v-for="(item, index) in items"
        :key="item.key ?? index"
        :ref="(el) => { if (el) buttons[index] = el; }"
        type="button"
        role="radio"
        class="sc-choice-dialog__item"
        :class="{ 'sc-choice-dialog__item--active': item.key === value }"
        :aria-checked="item.key === value"
        :disabled="item.disabled"
        @click="select(item)"
        @keydown="onKeydown($event, index)"
      >
        <span>{{ item.labelKey ? $t(item.labelKey) : item.label }}</span>
        <ScIcon v-if="item.key === value" name="check" class="sc-choice-dialog__check" />
      </button>
    </div>
    <template #actions>
      <slot name="actions">
        <ScButton @click="requestClose">{{ $t("common.cancel") }}</ScButton>
      </slot>
    </template>
  </ScDialog>
</template>

<style scoped>
:deep(.sc-dialog__actions .sc-button) {
  flex: 1;
  justify-content: center;
}

.sc-choice-dialog__options {
  display: flex;
  flex-direction: column;
  gap: var(--sc-space-2);
}

.sc-choice-dialog__item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--sc-space-3);
  height: 40px;
  padding: 0 var(--sc-space-3);
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-md);
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  font-size: var(--sc-font-md);
  text-align: left;
  cursor: pointer;
}

.sc-choice-dialog__item--active {
  border-color: var(--sc-primary);
  background: var(--sc-primary-soft);
  color: var(--sc-primary);
  font-weight: 600;
}

.sc-choice-dialog__item:disabled {
  opacity: var(--sc-disabled-opacity);
  cursor: not-allowed;
}

.sc-choice-dialog__item:focus-visible {
  outline: 2px solid var(--sc-focus-ring);
  outline-offset: 2px;
}

.sc-choice-dialog__check {
  flex: none;
  width: 18px;
  height: 18px;
}
</style>

<!-- 平台差异化：属性挂在祖先壳层上，scoped 选择器命中不了，故单独用全局块。
     移动端加高选项行，与迁移前 .choice-option 的 44px 一致。 -->
<style>
[data-platform="mobile"] .sc-choice-dialog__item {
  height: 44px;
}
</style>
