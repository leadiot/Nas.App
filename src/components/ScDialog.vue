<!--
 * ScDialog —— sc 体系对话框。
 * 职责边界：只负责「弹出对话框的一致性」——遮罩、卡片、标题、内容区、底部操作区、
 * 关闭语义（点遮罩 / 返回键 / v-model）。页面本身由 ScPage 负责，两者不交叉，
 * 因此 ScDialog 不接管 Activity 栈、不渲染 appbar。
 *
 * 用法：v-model:open 控制显隐；默认槽放内容；#actions 放底部按钮；
 * close-on-mask 可关闭点遮罩关闭（默认 true）。标题固定单行，超长省略。
 -->
<script setup>
import { useBackHandler } from "@/composables/useBackHandler";

const open = defineModel("open", { type: Boolean, default: false });

const props = defineProps({
  title: { type: String, default: "" },
  width: { type: String, default: "" },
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

// 打开时接管返回键关闭自己；KeepAlive 失活时由 useBackHandler 自动移除。
useBackHandler(() => open.value, requestClose);
</script>

<template>
  <div v-if="open" class="sc-dialog__mask" @click.self="onMaskClick">
    <div
      class="sc-dialog"
      :style="width ? { width } : undefined"
      role="dialog"
      :aria-label="title || undefined"
      aria-modal="true"
    >
      <header v-if="title || $slots.header" class="sc-dialog__header">
        <slot name="header">
          <h3 class="sc-dialog__title" :title="title || undefined">{{ title }}</h3>
        </slot>
      </header>
      <div class="sc-dialog__content"><slot /></div>
      <footer v-if="$slots.actions" class="sc-dialog__actions">
        <slot name="actions" />
      </footer>
    </div>
  </div>
</template>

<style scoped>
/* 遮罩 100，高于 ScFullscreenDialog（50），
   保证「全屏编辑器 → 未保存确认」这类弹层能叠在窗口之上。 */
.sc-dialog__mask {
  position: fixed;
  inset: 0;
  z-index: 100;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: var(--sc-space-4);
  background: rgba(0, 0, 0, 0.35);
}

.sc-dialog {
  display: flex;
  flex-direction: column;
  gap: var(--sc-space-3);
  width: 360px;
  max-width: calc(100vw - 32px);
  max-height: 76vh;
  padding: 20px;
  border-radius: var(--sc-radius-lg);
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  box-shadow: var(--sc-shadow-lg);
}

.sc-dialog__header {
  flex: none;
  min-width: 0;
}
.sc-dialog__title {
  margin: 0;
  overflow: hidden;
  font-size: var(--sc-font-lg);
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.sc-dialog__content {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  font-size: var(--sc-font-md);
  color: var(--sc-on-surface-variant);
}

.sc-dialog__actions {
  display: flex;
  flex: none;
  justify-content: flex-end;
  gap: var(--sc-space-2);
  margin-top: var(--sc-space-1);
}
</style>
