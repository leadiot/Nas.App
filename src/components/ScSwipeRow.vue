<!--
 * ScSwipeRow —— 移动端左滑操作行（sc 体系，对应 Nas.Android *SwipeCallback）。
 * 只平移前景层，操作按钮等宽、吸附阈值为总宽一半，同一时刻只允许一行展开。
 * 按钮统一「图标 + 小字」上下排布，图标由 key 集中映射，action.icon 可覆盖；
 * 类名与配色统一走 sc-* 令牌；touch 手势由本组件自管。
 * 同步目录、同步文件、远端空间与各 app 列表统一复用本组件。
 -->
<script setup>
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import { swipeState } from "@/composables/useSwipe";
import { dismissSwipeHint, maybeShowSwipeHint } from "@/composables/useSwipeHint";

/** 左滑操作图标的集中映射；action.icon 可按需覆盖（如同步目录的「日志」用 article）。 */
const ACTION_ICONS = {
  detail: "description",
  logs: "article",
  rule: "rule",
  edit: "edit",
  delete: "delete",
  remove: "delete",
  share: "share",
  rename: "drive_file_rename",
  tags: "label",
  remark: "description",
};

const props = defineProps({
  // 单个操作按钮宽度（px），总宽度 = width × actions.length
  width: { type: Number, default: 68 },
  // 是否显示分隔线（cards 形态下忽略）
  divided: { type: Boolean, default: false },
  // { key, label, variant, icon }；variant 缺省时 delete 按危险色、其余按品牌色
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

function iconOf(action) {
  return action.icon || ACTION_ICONS[action.key] || "";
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
    // 用户已自行完成左滑，无需再看一次性引导
    dismissSwipeHint();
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

onMounted(maybeShowSwipeHint);

onBeforeUnmount(() => {
  if (swipeState.close === close) {
    swipeState.close = null;
  }
});
</script>

<template>
  <div class="sc-swipe" :class="{'sc-swipe--divided': divided}" @touchstart.passive="onStart" @touchmove="onMove" @touchend="onEnd" @touchcancel="onEnd">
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
        :aria-label="action.label"
        :title="action.label"
        @click="onAction(action)"
      >
        <ScIcon v-if="iconOf(action)" :name="iconOf(action)" :size="20" />
        <span class="sc-swipe__label">{{ action.label }}</span>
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

.sc-swipe--divided {
  border-bottom: 1px solid var(--sc-outline);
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
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 4px;
  padding: 0 2px;
  border: 0;
  color: var(--sc-on-primary);
  font-size: var(--sc-font-xs);
  line-height: 1.2;
}

.sc-swipe__label {
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.sc-swipe__action.brand {
  background: var(--sc-primary);
}

.sc-swipe__action.danger {
  background: var(--sc-error);
}

/* 详情类中性操作，与原生对齐，色值集中在 tokens.css */
.sc-swipe__action.muted {
  background: var(--sc-swipe-muted);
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
