<!--
 * ScDialog —— sc 体系对话框。
 * 职责边界：只负责「弹出对话框的一致性」——遮罩、卡片、标题、内容区、底部操作区、
 * 关闭语义（点遮罩 / 返回键 / v-model）。页面本身由 ScPage 负责，两者不交叉，
 * 因此 ScDialog 不接管 Activity 栈、不渲染 appbar。
 *
 * 用法：v-model:open 控制显隐；默认槽放内容；#actions 放底部按钮；
 * modal / show-close / close-on-mask / draggable 分别控制模态、关闭按钮、
 * 点击外部关闭与标题栏拖拽。标题固定单行，超长省略。
 -->
<script setup>
import { computed, onBeforeUnmount, ref, watch } from "vue";
import ScIcon from "./ScIcon.vue";
import { useBackHandler } from "@/composables/useBackHandler";

const open = defineModel("open", { type: Boolean, default: false });

const props = defineProps({
  title: { type: String, default: "" },
  width: { type: String, default: "" },
  modal: { type: Boolean, default: true },
  showClose: { type: Boolean, default: true },
  closeOnMask: { type: Boolean, default: false },
  draggable: { type: Boolean, default: false },
});

const emit = defineEmits(["close"]);
const dialogRef = ref(null);
const dragging = ref(false);
const offset = ref({ x: 0, y: 0 });
let dragStart = null;

const dialogStyle = computed(() => ({
  ...(props.width ? { width: props.width } : {}),
  ...(props.draggable && (offset.value.x || offset.value.y)
    ? { transform: `translate(${offset.value.x}px, ${offset.value.y}px)` }
    : {}),
}));

function requestClose() {
  open.value = false;
  emit("close");
}

function onMaskClick() {
  if (props.modal && props.closeOnMask) requestClose();
}

function onDragStart(event) {
  if (!props.draggable || event.button !== 0 || event.target.closest("button")) {
    return;
  }
  const rect = dialogRef.value?.getBoundingClientRect();
  if (!rect) {
    return;
  }
  dragStart = {
    pointerId: event.pointerId,
    x: event.clientX,
    y: event.clientY,
    offsetX: offset.value.x,
    offsetY: offset.value.y,
    baseLeft: rect.left - offset.value.x,
    baseTop: rect.top - offset.value.y,
    width: rect.width,
    height: rect.height,
  };
  dragging.value = true;
  window.addEventListener("pointermove", onDragMove);
  window.addEventListener("pointerup", onDragEnd);
  window.addEventListener("pointercancel", onDragEnd);
}

function onDragMove(event) {
  if (!dragStart || event.pointerId !== dragStart.pointerId) {
    return;
  }
  const gap = 16;
  const maxX = Math.max(gap, window.innerWidth - dragStart.width - gap);
  const maxY = Math.max(gap, window.innerHeight - dragStart.height - gap);
  const clamp = (value, min, max) => Math.min(Math.max(value, min), max);
  offset.value = {
    x: clamp(
      dragStart.offsetX + event.clientX - dragStart.x,
      gap - dragStart.baseLeft,
      maxX - dragStart.baseLeft,
    ),
    y: clamp(
      dragStart.offsetY + event.clientY - dragStart.y,
      gap - dragStart.baseTop,
      maxY - dragStart.baseTop,
    ),
  };
}

function onDragEnd(event) {
  if (!dragStart || (event && event.pointerId !== dragStart.pointerId)) {
    return;
  }
  dragStart = null;
  dragging.value = false;
  window.removeEventListener("pointermove", onDragMove);
  window.removeEventListener("pointerup", onDragEnd);
  window.removeEventListener("pointercancel", onDragEnd);
}

function clearDrag() {
  onDragEnd();
  offset.value = { x: 0, y: 0 };
}

watch(open, (value) => {
  if (value) offset.value = { x: 0, y: 0 };
});

watch(() => props.draggable, (value) => {
  if (!value) clearDrag();
});

// 非模态时没有遮罩，用捕获阶段的文档监听实现「点击外部关闭」。
watch(
  () => open.value && !props.modal && props.closeOnMask,
  (active, _old, onCleanup) => {
    if (!active) return;
    const onPointerDown = (event) => {
      if (!dialogRef.value?.contains(event.target)) requestClose();
    };
    document.addEventListener("pointerdown", onPointerDown, true);
    onCleanup(() => document.removeEventListener("pointerdown", onPointerDown, true));
  },
);

onBeforeUnmount(clearDrag);

// 打开时接管返回键关闭自己；KeepAlive 失活时由 useBackHandler 自动移除。
useBackHandler(() => open.value, requestClose);
</script>

<template>
  <div v-if="open" class="sc-dialog__mask" :class="{ 'is-nonmodal': !modal }" @click.self="onMaskClick">
    <div
      ref="dialogRef"
      class="sc-dialog"
      :class="{ 'is-dragging': dragging }"
      :style="dialogStyle"
      role="dialog"
      :aria-modal="modal ? 'true' : undefined"
      :aria-label="title || undefined"
    >
      <header
        v-if="title || $slots.header || showClose"
        class="sc-dialog__header"
        :class="{ 'is-draggable': draggable }"
        @pointerdown="onDragStart"
      >
        <slot name="header">
          <h3 class="sc-dialog__title" :title="title || undefined">{{ title }}</h3>
        </slot>
        <button
          v-if="showClose"
          type="button"
          class="sc-dialog__close"
          :aria-label="$t('common.action.close')"
          @click="requestClose"
        >
          <ScIcon name="close" />
        </button>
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
.sc-dialog__mask.is-nonmodal {
  pointer-events: none;
  background: transparent;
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
  pointer-events: auto;
}
.sc-dialog.is-dragging {
  user-select: none;
}

.sc-dialog__header {
  display: flex;
  flex: none;
  align-items: center;
  justify-content: space-between;
  gap: var(--sc-space-2);
  min-width: 0;
}
.sc-dialog__header.is-draggable {
  cursor: move;
  touch-action: none;
}
.sc-dialog__title {
  flex: 1;
  min-width: 0;
  margin: 0;
  overflow: hidden;
  font-size: var(--sc-font-lg);
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.sc-dialog__close {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  padding: 0;
  border: none;
  border-radius: var(--sc-radius-sm);
  background: transparent;
  color: var(--sc-on-surface-hint);
  cursor: pointer;
}
.sc-dialog__close:hover {
  background: var(--sc-hover);
  color: var(--sc-on-surface);
}
.sc-dialog__close svg {
  width: 16px;
  height: 16px;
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
