<!--
 * ScPopupMenu —— sc 体系锚定弹出菜单（对齐 Android PopupMenu）。
 * 统一承载两类场景：移动端 appbar「更多」溢出菜单（内置 more_vert 图标触发）、
 * 桌面工具栏导入/导出下拉菜单（#trigger 插槽自定义触发按钮）。
 * items 支持 { key, labelKey | label, icon?, disabled?, divider?, danger?, selected? }：
 *   icon 在文案前渲染 ScIcon（可选能力，当前弹出菜单统一纯文字、不传 icon）；
 *   divider 渲染不可点击分隔线，danger 以 --sc-error 标记危险动作，
 *   selected 以右侧 ✓ 与 aria-checked 标注当前选中项（如筛选视图）。
 * 组件只负责「开关 + 选中 + 发事件 + 关闭语义」，触发形态与业务动作交给页面：
 *   - #trigger 作用域 { open, toggle, bind }，bind 含 aria-haspopup / aria-expanded /
 *     disabled / onClick，页面用 v-bind="bind" 补齐自定义按钮的 ARIA 与开关；
 *   - 不传 #trigger 时直接渲染 ScButton 内置 more_vert 图标按钮：桌面端用 icon
 *     （与页头刷新按钮同一组件、同一视觉），移动端 appbar 用 variant="on-primary" icon。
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
import ScButton from "@/components/ScButton.vue";
import ScIcon from "@/components/ScIcon.vue";
import { useBackHandler } from "@/composables/useBackHandler";
import { isMobile } from "@/platform";

const props = defineProps({
  /** [{ key, labelKey | label, icon?, disabled?, divider?, danger?, selected? }]；labelKey 走 $t 国际化 */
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
  /** 强制平台外观：desktop / mobile；留空按 isMobile() 自动判定（ScDemo 预览与主色底 appbar 场景用） */
  platform: {
    type: String,
    default: "",
    validator: (v) => ["", "desktop", "mobile"].includes(v),
  },
});
const emit = defineEmits(["select"]);

const open = ref(false);
const root = ref(null);
/** 内置触发按钮与对应平台的页头刷新按钮使用同一 ScButton 变体 */
const triggerVariant = computed(() =>
  props.platform === "mobile" || (props.platform !== "desktop" && isMobile())
    ? "on-primary"
    : "solid",
);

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
  if (item.disabled || item.divider) return;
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
      <ScButton
        class="sc-popup-menu__trigger"
        icon
        :variant="triggerVariant"
        :title="ariaLabel || $t('common.field.actions')"
        :aria-label="ariaLabel || $t('common.field.actions')"
        aria-haspopup="menu"
        :aria-expanded="open"
        :disabled="disabled"
        @click="toggle"
      >
        <ScIcon name="more_vert" />
      </ScButton>
    </slot>
    <div v-if="open" class="sc-popup-menu__pop" role="menu">
      <template v-for="(item, index) in items" :key="item.key || `divider-${index}`">
        <hr v-if="item.divider" class="sc-popup-menu__divider" role="separator" />
        <button
          v-else
          type="button"
          role="menuitem"
          :class="{ 'sc-popup-menu__danger': item.danger, 'sc-popup-menu__selected': item.selected }"
          :aria-checked="item.selected ? 'true' : undefined"
          :disabled="item.disabled"
          @click="choose(item)"
        >
          <span class="sc-popup-menu__label">
            <ScIcon v-if="item.icon" :name="item.icon" :size="20" />
            {{ item.labelKey ? $t(item.labelKey) : item.label }}
          </span>
          <span v-if="item.selected" class="sc-popup-menu__check" aria-hidden="true">✓</span>
        </button>
      </template>
    </div>
  </div>
</template>

<style scoped>
.sc-popup-menu {
  position: relative;
  display: inline-flex;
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
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--sc-space-3);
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

.sc-popup-menu__label {
  display: inline-flex;
  align-items: center;
  gap: var(--sc-space-3);
}

.sc-popup-menu__check {
  color: var(--sc-primary);
  font-weight: 700;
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

.sc-popup-menu__pop button.sc-popup-menu__danger {
  color: var(--sc-error);
}

.sc-popup-menu__divider {
  height: 0;
  margin: var(--sc-space-1) 0;
  border: 0;
  border-top: 1px solid var(--sc-divider);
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

/* ScButton 自身没有焦点环，内置触发按钮保留原有键盘焦点提示 */
.sc-popup-menu > .sc-popup-menu__trigger:focus-visible {
  outline: 2px solid var(--sc-focus-ring);
  outline-offset: 2px;
}

[data-platform="mobile"] .sc-popup-menu__pop {
  min-width: 148px;
}
</style>
