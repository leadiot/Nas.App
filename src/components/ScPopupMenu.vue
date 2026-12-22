<!--
 * ScPopupMenu —— sc 体系锚定弹出菜单（对齐 Android PopupMenu）。
 * 统一承载两类场景：移动端 appbar「更多」溢出菜单（内置 more 图标触发）、
 * 桌面工具栏导入/导出下拉菜单（#trigger 插槽自定义触发按钮）。
 * 组件只负责「开关 + 选中 + 发事件 + 关闭语义」，触发形态与业务动作交给页面：
 *   - #trigger 作用域 { open, toggle, bind }，bind 含 aria-haspopup / aria-expanded /
 *     disabled / onClick，页面用 v-bind="bind" 补齐自定义按钮的 ARIA 与开关；
 *   - 不传 #trigger 时渲染内置 more 图标按钮（移动端 appbar 品牌底，前景 --sc-on-secondary）。
 * 返回键经 useBackHandler 接管，外部点击与 Escape 由组件自行收起。
 * 弹出层是 --sc-surface 浅底 + --sc-on-surface 深色菜单项，z-index 95
 * （高于 ScFullscreenDialog 50、低于 ScDialog 100）；align 控制左右贴边，皮肤按 data-platform 差异化。
 -->
<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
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
  /** 内置触发按钮的无障碍名称，默认取 $t('common.field.actions') */
  ariaLabel: { type: String, default: "" },
  /** 禁用触发按钮（同时透传给 #trigger 的 bind） */
  disabled: { type: Boolean, default: false },
  /** 弹出层传送到 body 并以 fixed 定位：表格等 overflow 容器内使用，避免被滚动容器裁剪 */
  teleport: { type: Boolean, default: false },
});
const emit = defineEmits(["select"]);

const open = ref(false);
const root = ref(null);
const popRef = ref(null);
const popPos = ref({ top: 0, left: 0 });

// fixed 定位的菜单按触发按钮实位计算，align 决定左右贴边，并夹在视口内。
const popStyle = computed(() =>
  props.teleport
    ? { position: "fixed", top: `${popPos.value.top}px`, left: `${popPos.value.left}px` }
    : null,
);

useBackHandler(open, () => {
  open.value = false;
});

/** 交给 #trigger 作用域：自定义按钮 v-bind 后即可获得 ARIA 与开关能力。 */
const bind = computed(() => ({
  "aria-haspopup": "menu",
  "aria-expanded": open.value,
  disabled: props.disabled,
  onClick: toggle,
}));

/** 重新计算传送层坐标：优先贴触发边，越界时翻到上方并夹进视口。 */
function placePop() {
  if (!props.teleport || !root.value || !popRef.value) return;
  const trigger = root.value.getBoundingClientRect();
  const pop = popRef.value.getBoundingClientRect();
  const gap = 2;
  const margin = 8;
  let left = props.align === "end" ? trigger.right - pop.width : trigger.left;
  left = Math.max(margin, Math.min(left, window.innerWidth - pop.width - margin));
  let top = trigger.bottom + gap;
  if (top + pop.height > window.innerHeight - margin) {
    const above = trigger.top - pop.height - gap;
    top = above >= margin ? above : Math.max(margin, window.innerHeight - pop.height - margin);
  }
  popPos.value = { top, left };
}

function toggle() {
  if (props.disabled) return;
  open.value = !open.value;
  if (open.value) nextTick(placePop);
}

function choose(item) {
  if (item.disabled) return;
  open.value = false;
  emit("select", item.key);
}

function onDocumentClick(event) {
  if (!open.value) return;
  if (root.value?.contains(event.target)) return;
  if (popRef.value?.contains(event.target)) return;
  open.value = false;
}

function onKeydown(event) {
  if (event.key === "Escape") open.value = false;
}

// 表格滚动 / 窗口缩放时跟随触发按钮，避免菜单与按钮脱节。
function onViewportChange() {
  if (open.value) placePop();
}

onMounted(() => {
  document.addEventListener("click", onDocumentClick);
  document.addEventListener("keydown", onKeydown);
  window.addEventListener("resize", onViewportChange);
  // 捕获阶段才能收到表格内部滚动容器的 scroll。
  window.addEventListener("scroll", onViewportChange, true);
});
onBeforeUnmount(() => {
  document.removeEventListener("click", onDocumentClick);
  document.removeEventListener("keydown", onKeydown);
  window.removeEventListener("resize", onViewportChange);
  window.removeEventListener("scroll", onViewportChange, true);
});
</script>

<template>
  <div ref="root" class="sc-popup-menu" :class="`sc-popup-menu--${align}`" @click.stop>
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
        <ScIcon name="menu" />
      </button>
    </slot>
    <Teleport to="body" :disabled="!teleport">
      <div
        v-if="open"
        ref="popRef"
        class="sc-popup-menu__pop"
        :class="{ 'sc-popup-menu__pop--teleport': teleport }"
        :style="popStyle"
        role="menu"
      >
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
    </Teleport>
  </div>
</template>

<style scoped>
.sc-popup-menu {
  position: relative;
  display: inline-flex;
}

.sc-popup-menu__trigger {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: var(--sc-on-secondary);
  cursor: pointer;
}

.sc-popup-menu__trigger svg {
  width: 22px;
  height: 22px;
}

.sc-popup-menu__trigger:active {
  background: rgb(255 255 255 / 16%);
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

/* 传送到 body 后 align 祖先选择器不再命中，清掉相对定位残留的 right，改由内联 popStyle 定位。 */
.sc-popup-menu__pop--teleport {
  right: auto;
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
  background: var(--sc-secondary-soft);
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

[data-platform="mobile"] .sc-popup-menu__pop {
  min-width: 148px;
}
</style>
