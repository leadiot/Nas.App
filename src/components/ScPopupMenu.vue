<!--
 * ScPopupMenu —— sc 体系锚定弹出菜单（对齐 Android PopupMenu）。
 * 统一承载两类场景：移动端 appbar「更多」溢出菜单（内置 more_vert 图标触发）、
 * 桌面工具栏导入/导出下拉菜单（#trigger 插槽自定义触发按钮）。
 * 组件只负责「开关 + 选中 + 发事件 + 关闭语义」，触发形态与业务动作交给页面：
 *   - #trigger 作用域 { open, toggle, bind }，bind 含 aria-haspopup / aria-expanded /
 *     disabled / onClick，页面用 v-bind="bind" 补齐自定义按钮的 ARIA 与开关；
 *   - 不传 #trigger 时渲染内置 more_vert 图标按钮：桌面端与
 *     ScButton variant="text" icon（刷新等工具栏图标按钮）同规格 30×30 / 16px 图标，
 *     移动端 appbar 品牌底保持 40×40 圆形 / 22px 图标 / --sc-on-primary。
 * 返回键经 useBackHandler 接管，外部点击与 Escape 由组件自行收起；
 * 全应用互斥：同一时刻只允许一个 ScPopupMenu 展开，避免网格中多组菜单并存。
 * 弹出层是 --sc-surface 浅底 + --sc-on-surface 深色菜单项，z-index 95
 * （高于 ScFullscreenDialog 50、低于 ScDialog 100）；align 控制左右贴边，皮肤按 data-platform 差异化。
 -->
<script>
// 模块级单例：组件根节点 @click.stop 会阻断冒泡，外部点击监听收不到
// 「点另一个菜单按钮」的事件，因此由打开方主动收起已展开的菜单。
let activeClose = null;
</script>
<script setup>
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import { useBackHandler } from "@/composables/useBackHandler";

const props = defineProps({
  /** [{ key, labelKey | label, disabled? }]；labelKey 走 $t 国际化 */
  items: { type: Array, default: () => [] },
  /** 弹出层贴边方向：start 左对齐（桌面工具栏），end 右对齐（appbar 右侧） */
  align: {
    type: String,
    default: "start",
    validator: (v) => ["start", "end"].includes(v),
  },
  /** 弹出方向：bottom 向下（默认），top 向上（底部锚定的菜单用，避免被容器裁掉） */
  placement: {
    type: String,
    default: "bottom",
    validator: (v) => ["bottom", "top"].includes(v),
  },
  /** 内置触发按钮的无障碍名称，默认取 $t('common.field.actions') */
  ariaLabel: { type: String, default: "" },
  /** 禁用触发按钮（同时透传给 #trigger 的 bind） */
  disabled: { type: Boolean, default: false },
});
const emit = defineEmits(["select"]);

const open = ref(false);
const root = ref(null);

function close() {
  if (!open.value) return;
  open.value = false;
  if (activeClose === close) activeClose = null;
}

useBackHandler(open, close);

/** 交给 #trigger 作用域：自定义按钮 v-bind 后即可获得 ARIA 与开关能力。 */
const bind = computed(() => ({
  "aria-haspopup": "menu",
  "aria-expanded": open.value,
  disabled: props.disabled,
  onClick: toggle,
}));

function toggle() {
  if (props.disabled) return;
  if (open.value) {
    close();
    return;
  }
  activeClose?.();
  open.value = true;
  activeClose = close;
}

function choose(item) {
  if (item.disabled) return;
  close();
  emit("select", item.key);
}

function onDocumentClick(event) {
  if (!open.value) return;
  if (root.value?.contains(event.target)) return;
  close();
}

function onKeydown(event) {
  if (event.key === "Escape") close();
}

onMounted(() => {
  document.addEventListener("click", onDocumentClick);
  document.addEventListener("keydown", onKeydown);
});
onBeforeUnmount(() => {
  close();
  document.removeEventListener("click", onDocumentClick);
  document.removeEventListener("keydown", onKeydown);
});
</script>

<template>
  <div
    ref="root"
    class="sc-popup-menu"
    :class="[`sc-popup-menu--${align}`, `sc-popup-menu--${placement}`]"
    @click.stop
  >
    <slot name="trigger" :open="open" :toggle="toggle" :bind="bind">
      <button
        type="button"
        class="sc-popup-menu__trigger"
        :aria-label="ariaLabel || $t('common.field.actions')"
        aria-haspopup="menu"
        :aria-expanded="open"
        :disabled="disabled"
        @click="toggle"
      >
        <ScIcon name="more_vert" />
      </button>
    </slot>
    <div v-if="open" class="sc-popup-menu__pop" role="menu">
      <button
        v-for="item in items"
        :key="item.key"
        type="button"
        role="menuitem"
        :disabled="item.disabled"
        @click="choose(item)"
      >
        {{ item.labelKey ? $t(item.labelKey) : item.label }}
      </button>
    </div>
  </div>
</template>

<style scoped>
.sc-popup-menu {
  position: relative;
  display: inline-flex;
}

/* 桌面默认：与 ScButton variant="text" icon 同规格，保证工具栏图标按钮视觉一致 */
.sc-popup-menu__trigger {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 30px;
  min-width: 30px;
  height: 30px;
  min-height: 30px;
  padding: 0;
  border: 1px solid transparent;
  border-radius: var(--sc-radius-sm);
  background: transparent;
  color: var(--sc-on-surface-variant);
  cursor: pointer;
}

.sc-popup-menu__trigger svg {
  flex: none;
  width: 16px;
  height: 16px;
}

.sc-popup-menu__trigger:hover:not(:disabled),
.sc-popup-menu__trigger:active:not(:disabled) {
  background: var(--sc-hover);
  color: var(--sc-on-surface);
}

.sc-popup-menu__trigger:disabled {
  opacity: var(--sc-disabled-opacity);
  cursor: not-allowed;
}

.sc-popup-menu__trigger:focus-visible {
  outline: 2px solid var(--sc-focus-ring);
  outline-offset: 2px;
}

.sc-popup-menu__pop {
  position: absolute;
  z-index: 95;
  top: calc(100% + 2px);
  min-width: 160px;
  padding: var(--sc-space-1) 0;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-md);
  background: var(--sc-surface);
  box-shadow: var(--sc-shadow-lg);
}

.sc-popup-menu--start .sc-popup-menu__pop {
  left: 0;
}

.sc-popup-menu--end .sc-popup-menu__pop {
  right: 0;
}

.sc-popup-menu--top .sc-popup-menu__pop {
  top: auto;
  bottom: calc(100% + 2px);
}

.sc-popup-menu__pop button {
  display: block;
  width: 100%;
  min-height: 40px;
  padding: 0 var(--sc-space-4);
  border: 0;
  background: transparent;
  color: var(--sc-on-surface);
  font-size: var(--sc-font-md);
  text-align: left;
  cursor: pointer;
}

.sc-popup-menu__pop button:hover:not(:disabled) {
  background: var(--sc-hover);
}

.sc-popup-menu__pop button:active {
  background: var(--sc-primary-soft);
}

.sc-popup-menu__pop button:disabled {
  opacity: var(--sc-disabled-opacity);
  cursor: not-allowed;
}

.sc-popup-menu__pop button:focus-visible {
  outline: 2px solid var(--sc-focus-ring);
  outline-offset: -2px;
}
</style>

<!-- 全局块：#trigger 插槽内容由父组件编译，scoped 选择器命中不了，caret 与
     移动端皮肤必须放非 scoped 块（与 ScTabs / ScCard 的平台差异化同理）。 -->
<style>
.sc-popup-menu__caret {
  display: inline-block;
  width: 0;
  height: 0;
  margin-left: 6px;
  border-top: 4px solid currentColor;
  border-right: 4px solid transparent;
  border-left: 4px solid transparent;
}

[data-platform="mobile"] .sc-popup-menu > .sc-popup-menu__trigger {
  width: 40px;
  min-width: 40px;
  height: 40px;
  min-height: 40px;
  border: 0;
  border-radius: 50%;
  color: var(--sc-on-primary);
}

[data-platform="mobile"] .sc-popup-menu > .sc-popup-menu__trigger svg {
  width: 22px;
  height: 22px;
}

[data-platform="mobile"] .sc-popup-menu > .sc-popup-menu__trigger:hover:not(:disabled),
[data-platform="mobile"] .sc-popup-menu > .sc-popup-menu__trigger:active:not(:disabled) {
  background: color-mix(in srgb, var(--sc-on-primary) 16%, transparent);
  color: var(--sc-on-primary);
}

[data-platform="mobile"] .sc-popup-menu__pop {
  min-width: 148px;
}
</style>
