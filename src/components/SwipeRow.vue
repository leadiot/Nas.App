<!--
 * 移动端左滑操作行：对应 Nas.Android *SwipeCallback，只平移前景层，
 * 操作按钮均分宽度、吸附阈值为总宽一半，同一时刻只允许一行展开。
 * 同步目录、同步文件、远端空间与各 app 列表统一复用本组件。
 -->
<script setup>
import { computed, onBeforeUnmount, ref } from "vue";
import { swipeState } from "./swipeState";

const props = defineProps({
  // 单个操作按钮宽度（px），总宽度 = width × actions.length
  width: { type: Number, default: 80 },
  // { key, label, variant }；variant 缺省时 delete 按危险色、其余按品牌色
  actions: { type: Array, default: () => [] },
});
const emit = defineEmits(["action", "click", "open", "close"]);

const offset = ref(0);
const dragging = ref(false);
const startX = ref(0);
const startY = ref(0);
const startOffset = ref(0);
const moved = ref(false);
let swipedAt = 0;

const totalWidth = computed(() => props.actions.length * props.width);
const opened = computed(() => offset.value !== 0);

function variantOf(action) {
  return action.variant || (action.key === "delete" ? "danger" : "brand");
}

function close() {
  if (offset.value !== 0) {
    offset.value = 0;
    emit("close");
  }
  if (swipeState.close === close) {
    swipeState.close = null;
  }
}

function open() {
  if (!totalWidth.value || offset.value !== 0) {
    return;
  }
  if (swipeState.close && swipeState.close !== close) {
    swipeState.close();
  }
  offset.value = -totalWidth.value;
  swipeState.close = close;
  emit("open");
}

function toggle() {
  if (opened.value) {
    close();
  } else {
    open();
  }
}

function onStart(event) {
  if (!totalWidth.value) {
    return;
  }
  if (swipeState.close && swipeState.close !== close) {
    swipeState.close();
  }
  const touch = event.changedTouches?.[0];
  startX.value = touch?.clientX ?? 0;
  startY.value = touch?.clientY ?? 0;
  startOffset.value = offset.value;
  moved.value = false;
}

function onMove(event) {
  const touch = event.changedTouches?.[0];
  if (!touch) {
    return;
  }
  const dx = touch.clientX - startX.value;
  const dy = touch.clientY - startY.value;
  if (!moved.value && Math.abs(dx) < 8) {
    return;
  }
  if (!moved.value && Math.abs(dy) > Math.abs(dx)) {
    return;
  }
  if (!moved.value) {
    moved.value = true;
    dragging.value = true;
  }
  event.preventDefault();
  offset.value = Math.max(-totalWidth.value, Math.min(0, startOffset.value + dx));
}

function onEnd() {
  if (!moved.value) {
    return;
  }
  dragging.value = false;
  // 滑动结束后浏览器可能仍补发 click，记录时间供 onFrontClick 忽略
  swipedAt = Date.now();
  if (offset.value < -totalWidth.value / 2) {
    offset.value = -totalWidth.value;
    swipeState.close = close;
    emit("open");
  } else {
    close();
  }
}

function onFrontClick() {
  if (Date.now() - swipedAt < 400) {
    return;
  }
  if (opened.value) {
    close();
    return;
  }
  emit("click");
}

function onAction(action) {
  close();
  emit("action", action.key);
}

defineExpose({ open, close, toggle });

onBeforeUnmount(() => {
  if (swipeState.close === close) {
    swipeState.close = null;
  }
});
</script>

<template>
  <div class="ap-swipe" @touchstart.passive="onStart" @touchmove="onMove" @touchend="onEnd" @touchcancel="onEnd">
    <div
      v-if="actions.length"
      class="ap-swipe-actions"
      :class="{ dragging }"
      :style="{ transform: `translateX(${totalWidth + offset}px)` }"
      :aria-hidden="offset === 0"
    >
      <button
        v-for="action in actions"
        :key="action.key"
        type="button"
        class="ap-swipe-action"
        :class="variantOf(action)"
        :style="{ width: `${width}px` }"
        :tabindex="offset === 0 ? -1 : 0"
        @click="onAction(action)"
      >
        {{ action.label }}
      </button>
    </div>
    <div
      class="ap-swipe-front"
      :class="{ dragging }"
      :style="{ transform: `translateX(${offset}px)` }"
      @click="onFrontClick"
    >
      <slot />
    </div>
  </div>
</template>

<style scoped>
.ap-swipe {
  position: relative;
  overflow: hidden;
  background: var(--panel);
}

.ap-swipe-actions {
  position: absolute;
  top: 0;
  right: 0;
  bottom: 0;
  display: flex;
  /* 关闭时整体移出可视区，避免 transform 合成层取整导致底部漏出 1px 按钮色 */
  transition: transform 0.15s ease;
  will-change: transform;
}

.ap-swipe-actions.dragging {
  transition: none;
}

.ap-swipe-action {
  flex: none;
  border: 0;
  color: #fff;
  font-size: 14px;
}

.ap-swipe-action.brand {
  background: var(--brand);
}

.ap-swipe-action.danger {
  background: var(--danger);
}

/* 详情类中性操作，与原生 #525252 对齐 */
.ap-swipe-action.muted {
  background: #525252;
}

.ap-swipe-front {
  position: relative;
  z-index: 1;
  background: var(--panel);
  touch-action: pan-y;
  user-select: none;
  -webkit-user-select: none;
  will-change: transform;
  transition: transform 0.15s ease;
}

.ap-swipe-front.dragging {
  transition: none;
}
</style>
