<!--
 * ScSwipeRow —— 移动端左滑操作行（sc 体系，对应 Nas.Android *SwipeCallback）。
 * 只平移前景层，操作按钮均分宽度、吸附阈值为总宽一半，同一时刻只允许一行展开。
 * 类名与配色统一走 sc-* 令牌；touch 手势由本组件自管。
 * 同步目录、同步文件、远端空间与各 app 列表统一复用本组件。
 -->
<script setup>
import { computed, onBeforeUnmount, ref } from "vue";
import { swipeState } from "@/composables/useSwipe";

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
// 手势起点是否落在行内交互控件上（按钮 / 勾选框 / 链接等）。
// 这类区域必须让浏览器正常合成 click，否则 onMove 的 preventDefault() 会吞掉
// 按钮的点击事件，表现为「行内 watch / more 按钮点了没反应」。
const startInteractive = ref(false);
let swipedAt = 0;

/** 行内交互控件：命中后整段手势都不接管，保证浏览器能正常合成 click。 */
const CONTROL_SELECTOR = "button, a, input, select, textarea, label, .sc-swipe__control";

function isControl(node) {
  return !!node?.closest?.(CONTROL_SELECTOR);
}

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
  // event.target 在部分 WebView 下可能落在 svg 内部或阴影节点，composedPath 作双保险；
  // 起点一旦是控件，onMove/onEnd 全程放行，不做 preventDefault、不平移前景层。
  const path = typeof event.composedPath === "function" ? event.composedPath() : [];
  startInteractive.value = isControl(event.target) || path.some(isControl);
}

function onMove(event) {
  if (startInteractive.value) return;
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
  if (startInteractive.value) {
    startInteractive.value = false;
    return;
  }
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

function onFrontClick(event) {
  // 防御：行内控件的 click 若未自行 stop 而冒泡到这里，不能当成整行点击
  // （否则会误触发页面跳转）。控件自身仍应优先用 @click.stop。
  if (isControl(event?.target)) {
    return;
  }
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
  <div class="sc-swipe" @touchstart.passive="onStart" @touchmove="onMove" @touchend="onEnd" @touchcancel="onEnd">
    <div
      v-if="actions.length"
      class="sc-swipe__actions"
      :class="{ 'is-dragging': dragging }"
      :style="{ transform: `translateX(${totalWidth + offset}px)` }"
      :aria-hidden="offset === 0"
    >
      <button
        v-for="action in actions"
        :key="action.key"
        type="button"
        class="sc-swipe__action"
        :class="variantOf(action)"
        :style="{ width: `${width}px` }"
        :tabindex="offset === 0 ? -1 : 0"
        @click="onAction(action)"
      >
        {{ action.label }}
      </button>
    </div>
    <div
      class="sc-swipe__front"
      :class="{ 'is-dragging': dragging }"
      :style="{ transform: `translateX(${offset}px)` }"
      @click="onFrontClick"
    >
      <slot />
    </div>
  </div>
</template>

<style scoped>
/* 类名前缀与配色统一 sc-*，touch 手势仍由本组件自管。 */
.sc-swipe {
  position: relative;
  overflow: hidden;
  background: var(--sc-row);
}

.sc-swipe__actions {
  position: absolute;
  top: 0;
  right: 0;
  bottom: 0;
  display: flex;
  /* 关闭时整体移出可视区，避免 transform 合成层取整导致底部漏出 1px 按钮色 */
  transition: transform 0.15s ease;
  will-change: transform;
}

.sc-swipe__actions.is-dragging {
  transition: none;
}

.sc-swipe__action {
  flex: none;
  border: 0;
  color: var(--sc-on-primary);
  font-size: var(--sc-font-md);
}

.sc-swipe__action.brand {
  background: var(--sc-secondary);
}

.sc-swipe__action.danger {
  background: var(--sc-error);
}

/* 详情类中性操作，与原生 #525252 对齐 */
.sc-swipe__action.muted {
  background: #525252;
}

.sc-swipe__front {
  position: relative;
  z-index: 1;
  background: var(--sc-row);
  touch-action: pan-y;
  user-select: none;
  -webkit-user-select: none;
  will-change: transform;
  transition: transform 0.15s ease;
}

.sc-swipe__front.is-dragging {
  transition: none;
}
</style>
