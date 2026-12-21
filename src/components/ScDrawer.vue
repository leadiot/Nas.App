<!--
 * ScDrawer —— sc 体系侧滑抽屉（桌面平台专属）。
 * 与 ScDialog（居中卡片）并列：需要整屏高度的侧边筛选 / 设置面板用本组件。
 * 职责边界：只负责「抽屉的一致性」——遮罩、侧边面板、标题栏、滚动内容区、
 * 底部操作区、关闭语义（点遮罩 / 关闭按钮 / 返回键 / v-model）。
 * 表单内容与业务请求留在页面；不接管 ScPage 的页面职责。
 *
 * 用法：v-model:open 控制显隐；默认槽放内容；#header 覆盖标题栏左侧；
 * #actions 放底部按钮；placement 支持 right（默认）/ left。
-->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScIcon from "@/components/ScIcon.vue";
import { useBackHandler } from "@/composables/useBackHandler";

const open = defineModel("open", { type: Boolean, default: false });

const props = defineProps({
  /** 标题；也可用 #header 槽覆盖。 */
  title: { type: String, default: "" },
  /** 面板宽度，默认与迁移前的日志筛选抽屉一致。 */
  width: { type: String, default: "340px" },
  /** 停靠边：right（默认）/ left。 */
  placement: { type: String, default: "right" },
  /** 点击遮罩是否关闭。 */
  closeOnMask: { type: Boolean, default: true },
});

const emit = defineEmits(["close"]);

function requestClose() {
  open.value = false;
  emit("close");
}

function onMaskClick() {
  if (props.closeOnMask) requestClose();
}

// 与 ScDialog 一致：打开时接管返回键；KeepAlive 失活 / 卸载时由 useBackHandler 自动移除。
useBackHandler(() => open.value, requestClose);
</script>

<template>
  <div
    v-if="open"
    class="sc-drawer__mask"
    :class="`sc-drawer__mask--${placement}`"
    @click.self="onMaskClick"
  >
    <aside
      class="sc-drawer"
      :style="{ width }"
      role="dialog"
      :aria-label="title || undefined"
      aria-modal="true"
    >
      <header v-if="title || $slots.header" class="sc-drawer__head">
        <slot name="header">
          <h3 class="sc-drawer__title">{{ title }}</h3>
        </slot>
        <ScButton icon :aria-label="$t('common.action.close')" @click="requestClose">
          <ScIcon name="close" />
        </ScButton>
      </header>

      <div class="sc-drawer__body"><slot /></div>

      <footer v-if="$slots.actions" class="sc-drawer__foot"><slot name="actions" /></footer>
    </aside>
  </div>
</template>

<style scoped>
/* 沿用迁移前日志抽屉的层级：低于 ScFullscreenDialog（50）与 ScDialog（100）。 */
.sc-drawer__mask {
  position: fixed;
  inset: 0;
  z-index: 40;
  display: flex;
  background: rgba(0, 0, 0, 0.32);
}

.sc-drawer__mask--right {
  justify-content: flex-end;
}

.sc-drawer__mask--left {
  justify-content: flex-start;
}

.sc-drawer {
  display: flex;
  flex-direction: column;
  max-width: 100vw;
  height: 100%;
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  box-shadow: var(--sc-shadow-lg);
}

.sc-drawer__head {
  display: flex;
  flex: none;
  align-items: center;
  justify-content: space-between;
  gap: var(--sc-space-2);
  padding: 14px 16px;
  border-bottom: 1px solid var(--sc-outline);
}

.sc-drawer__title {
  margin: 0;
  font-size: var(--sc-font-lg);
  font-weight: 600;
}

.sc-drawer__body {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 14px;
  min-height: 0;
  overflow-y: auto;
  padding: 16px;
}

.sc-drawer__foot {
  display: flex;
  flex: none;
  justify-content: flex-end;
  gap: var(--sc-space-2);
  padding: 12px 16px;
  border-top: 1px solid var(--sc-outline);
}
</style>
