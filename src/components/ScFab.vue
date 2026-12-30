<!--
 * ScFab —— sc 体系悬浮操作按钮（对齐 Nas.Android FloatingActionButton）。
 *
 * 两种形态（同一个组件，按 items 与 mode 配置，勿增实体）：
 *  1) 纯按钮（不传 items）：只固化右下角 fixed 定位、圆形尺寸、品牌色、阴影与图标尺寸；
 *     图标走默认槽（通常 <ScIcon name="add" />），显隐(v-if)/aria-label/事件经 $attrs 透传。
 *  2) 弹出菜单（传 items）：点击主 FAB 向上弹出，选中发 @select(key)。
 *     - mode="menu"（默认）：文字菜单，对齐 ScPopupMenu 的浅底浅描边视觉；
 *     - mode="dial"：Speed Dial，一组圆形子按钮（图标 + 可选标签），对齐 Material FAB 速度拨号。
 *     弹出层是主 FAB 的 absolute 子元素、相对这个 fixed 锚点向上弹，不依赖父容器定位。
 *
 * 关闭语义（仅菜单打开时生效）：再次点主按钮 / 选中项 / 点外部 / Escape / 返回键。
 * items 形如 [{ key, labelKey | label, icon?, disabled? }]；icon 仅 dial 形态需要。
-->
<script setup>
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import { useBackHandler } from "@/composables/useBackHandler";

const props = defineProps({
  /** 菜单项；为空即退化为纯按钮。形如 [{ key, labelKey | label, icon?, disabled? }] */
  items: { type: Array, default: () => [] },
  /** 弹出形态：menu 文字菜单（默认）/ dial 速度拨号圆形按钮组。 */
  mode: {
    type: String,
    default: "menu",
    validator: (v) => ["menu", "dial"].includes(v),
  },
});
const emit = defineEmits(["select"]);

const open = ref(false);
const root = ref(null);
const hasMenu = computed(() => props.items.length > 0);

function toggle() {
  if (hasMenu.value) open.value = !open.value;
}

function choose(item) {
  if (item.disabled) return;
  open.value = false;
  emit("select", item.key);
}

function onDocumentClick(event) {
  if (open.value && root.value && !root.value.contains(event.target)) open.value = false;
}

function onKeydown(event) {
  if (event.key === "Escape") open.value = false;
}

onMounted(() => {
  document.addEventListener("click", onDocumentClick);
  document.addEventListener("keydown", onKeydown);
});
onBeforeUnmount(() => {
  document.removeEventListener("click", onDocumentClick);
  document.removeEventListener("keydown", onKeydown);
});

useBackHandler(
  () => open.value,
  () => {
    open.value = false;
  },
);

// 供页面从别处（如空态引导）展开同一个菜单；纯按钮模式无菜单，调用无效。
defineExpose({
  open: () => {
    if (hasMenu.value) open.value = true;
  },
});
</script>

<template>
  <!-- 纯按钮：无菜单项，$attrs 全部落到根 button，行为与迁移前一致 -->
  <button v-if="!hasMenu" type="button" class="sc-fab" v-bind="$attrs">
    <slot />
  </button>

  <!-- 菜单模式：fixed 锚点即定位基准，弹出层 absolute 向上展开 -->
  <div v-else ref="root" class="sc-fab-anchor" @click.stop>
    <button
      type="button"
      class="sc-fab"
      :class="{ 'sc-fab--open': open }"
      :aria-label="$attrs['aria-label'] || $t('common.field.actions')"
      aria-haspopup="menu"
      :aria-expanded="open"
      @click="toggle"
    >
      <slot />
    </button>

    <div v-if="open" class="sc-fab__pop" :class="`sc-fab__pop--${mode}`" role="menu">
      <!-- 文字菜单 -->
      <template v-if="mode === 'menu'">
        <button
          v-for="item in items"
          :key="item.key"
          type="button"
          role="menuitem"
          class="sc-fab__menu-item"
          :disabled="item.disabled"
          @click="choose(item)"
        >
          <ScIcon v-if="item.icon" :name="item.icon" />
          <span>{{ item.labelKey ? $t(item.labelKey) : item.label }}</span>
        </button>
      </template>

      <!-- Speed Dial：标签在左、圆形按钮在右，从下往上依次排列 -->
      <template v-else>
        <div v-for="item in items" :key="item.key" class="sc-fab__dial-row">
          <span v-if="item.labelKey || item.label" class="sc-fab__dial-label">
            {{ item.labelKey ? $t(item.labelKey) : item.label }}
          </span>
          <button
            type="button"
            role="menuitem"
            class="sc-fab__dial-btn"
            :aria-label="item.labelKey ? $t(item.labelKey) : item.label"
            :disabled="item.disabled"
            @click="choose(item)"
          >
            <ScIcon v-if="item.icon" :name="item.icon" />
          </button>
        </div>
      </template>
    </div>
  </div>
</template>

<style scoped>
.sc-fab {
  position: fixed;
  z-index: 60;
  /* @compat[android-insets] 右安全区统一取 env() 与原生注入的 --safe-right 较大值 */
  right: max(16px, var(--inset-right, 0px));
  bottom: calc(78px + var(--inset-bottom));
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 56px;
  height: 56px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: var(--sc-primary);
  color: var(--sc-on-primary);
  box-shadow: 0 4px 12px rgba(0, 0, 0, 0.22);
  cursor: pointer;
}

.sc-fab :deep(svg) {
  width: 26px;
  height: 26px;
  transition: transform var(--sc-motion-fast) var(--sc-ease);
}

/* 展开时主图标 + 旋转成 × */
.sc-fab--open :deep(svg) {
  transform: rotate(45deg);
}

.sc-fab:disabled {
  cursor: not-allowed;
  opacity: var(--sc-disabled-opacity);
}

/* 菜单模式下 fixed 锚点与主 FAB 同定位，弹出层相对它向上弹 */
.sc-fab-anchor {
  position: fixed;
  z-index: 60;
  /* @compat[android-insets] 右安全区统一取 env() 与原生注入的 --safe-right 较大值 */
  right: max(16px, var(--inset-right, 0px));
  bottom: calc(78px + var(--inset-bottom));
}

.sc-fab-anchor .sc-fab {
  position: static;
}

.sc-fab__pop {
  position: absolute;
  right: 0;
  bottom: calc(100% + 12px);
  z-index: 1;
  transform-origin: bottom right;
}

.sc-fab__pop--menu {
  min-width: 168px;
  padding: var(--sc-space-1) 0;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-md);
  background: var(--sc-surface);
  box-shadow: var(--sc-shadow-lg);
}

.sc-fab__menu-item {
  display: flex;
  align-items: center;
  gap: var(--sc-space-2);
  width: 100%;
  min-height: 44px;
  padding: 0 var(--sc-space-4);
  border: 0;
  background: transparent;
  color: var(--sc-on-surface);
  font-size: var(--sc-font-md);
  white-space: nowrap;
  text-align: left;
  cursor: pointer;
}

.sc-fab__menu-item:hover:not(:disabled) {
  background: var(--sc-hover);
}

.sc-fab__menu-item :deep(svg) {
  width: 18px;
  height: 18px;
  color: var(--sc-primary);
}

.sc-fab__menu-item:disabled {
  opacity: var(--sc-disabled-opacity);
  cursor: not-allowed;
}

.sc-fab__pop--dial {
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  gap: 12px;
}

.sc-fab__dial-row {
  display: flex;
  align-items: center;
  gap: var(--sc-space-2);
}

.sc-fab__dial-label {
  padding: 4px 10px;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-sm);
  background: var(--sc-surface);
  box-shadow: var(--sc-shadow-md);
  color: var(--sc-on-surface);
  font-size: var(--sc-font-sm);
  white-space: nowrap;
}

.sc-fab__dial-btn {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 44px;
  height: 44px;
  padding: 0;
  border: 1px solid var(--sc-outline);
  border-radius: 50%;
  background: var(--sc-surface);
  color: var(--sc-primary);
  box-shadow: var(--sc-shadow-md);
  cursor: pointer;
}

.sc-fab__dial-btn :deep(svg) {
  width: 22px;
  height: 22px;
  transition: none;
}

.sc-fab__dial-btn:hover:not(:disabled) {
  background: var(--sc-primary-soft);
}

.sc-fab__dial-btn:disabled {
  opacity: var(--sc-disabled-opacity);
  cursor: not-allowed;
}
</style>
