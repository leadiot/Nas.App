<!--
 * ScAppBar —— 移动端宿主顶栏（品牌色 appbar：返回 + 标题 + 操作区）。
 *
 * 与 ScPage 的分工：页面只声明「我是谁」（title / back / actions / segments），
 * 由 MobileLayout 这层宿主统一摆放 appbar 与全局通知，避免顶栏被拆到
 * 两个容器里、离线横幅跑到品牌栏之上、以及每个页面各渲染一份通知。
 *
 * actions 支持两种来源：
 *   - #actions 插槽：ScDemo 等独立预览直接写按钮；
 *   - actions 函数 prop：宿主传入页面注册的 slot VNode getter（跨组件渲染）。
 -->
<script setup>
import { defineComponent } from "vue";
import ScIcon from "./ScIcon.vue";

const props = defineProps({
  title: { type: String, default: "" },
  showBack: { type: Boolean, default: false },
  /** 自定义返回处理；不传时 emit back，由宿主走统一的返回栈逻辑。 */
  back: { type: Function, default: null },
  /** () => VNode[]：宿主从 pageMeta 传入页面 #actions 的内容。 */
  actions: { type: Function, default: null },
});

const emit = defineEmits(["back"]);

/** 函数式组件：把页面注册的 slot VNode 渲染进宿主的 appbar。 */
const VNodeSlot = defineComponent({
  props: { render: { type: Function, default: null } },
  setup(slotProps) {
    return () => (slotProps.render ? slotProps.render() : null);
  },
});

function onBack() {
  if (typeof props.back === "function") {
    props.back();
    return;
  }
  emit("back");
}
</script>

<template>
  <header class="sc-appbar" role="banner">
    <button
      v-if="showBack"
      type="button"
      class="sc-appbar__back"
      :aria-label="$t('common.action.back')"
      @click="onBack"
    >
      <ScIcon name="arrow_back" />
    </button>
    <h1 class="sc-appbar__title">{{ title }}</h1>
    <div class="sc-appbar__actions">
      <slot name="actions">
        <VNodeSlot v-if="actions" :render="actions" />
      </slot>
    </div>
  </header>
</template>

<style scoped>
.sc-appbar {
  position: relative;
  z-index: 10;
  display: flex;
  align-items: center;
  flex: none;
  height: calc(56px + var(--inset-top));
  padding: var(--inset-top) var(--sc-space-4) 0;
  background: var(--sc-primary);
  /* 品牌底的前景必须与 secondary 配对，用 on-primary 会在深色主题取到深色字 */
  color: var(--sc-on-primary);
}

.sc-appbar__back {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  margin-left: -10px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: inherit;
}

.sc-appbar__back svg {
  width: 22px;
  height: 22px;
}

.sc-appbar__back:active {
  background: color-mix(in srgb, var(--sc-on-primary) 16%, transparent);
}

.sc-appbar__title {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  font-size: var(--sc-font-xl);
  font-weight: 500;
  letter-spacing: 0.2px;
  color: inherit;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.sc-appbar__actions {
  display: flex;
  flex: none;
  align-items: center;
  gap: var(--sc-space-2);
  margin-left: auto;
  padding-left: var(--sc-space-2);
}

/* 顶栏工具按钮在品牌底上强制浅色前景。只取直接子级：ScPopupMenu 的
   触发按钮与菜单项都是孙级，菜单仍是浅底深字，不会白底白字。 */
.sc-appbar__actions > :deep(button) {
  color: var(--sc-on-primary);
}
</style>
