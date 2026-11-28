<!-- 左滑操作行：对应 Nas.Android *SwipeCallback，只平移前景层，按钮宽 80px，吸附阈值为一半。 -->
<script setup>
import { onBeforeUnmount, ref } from "vue";
import { swipeState } from "./swipeState";

const props = defineProps({
  actions: { type: Array, default: () => [] },
});
const emit = defineEmits(["action", "click"]);

const offset = ref(0);
const dragging = ref(false);
const startX = ref(0);
const startY = ref(0);
const startOffset = ref(0);
const moved = ref(false);

const width = () => props.actions.length * 80;

function close() {
  offset.value = 0;
  if (swipeState.close === close) {
    swipeState.close = null;
  }
}

function onStart(event) {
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
  const next = Math.max(-width(), Math.min(0, startOffset.value + dx));
  offset.value = next;
}

function onEnd() {
  if (!moved.value) {
    return;
  }
  dragging.value = false;
  if (offset.value < -width() / 2) {
    offset.value = -width();
    swipeState.close = close;
  } else {
    close();
  }
}

function onFrontClick() {
  if (offset.value !== 0) {
    close();
    return;
  }
  emit("click");
}

onBeforeUnmount(() => {
  if (swipeState.close === close) {
    swipeState.close = null;
  }
});
</script>

<template>
  <div class="ap-swipe" @touchstart.passive="onStart" @touchmove="onMove" @touchend="onEnd" @touchcancel="onEnd">
    <div v-if="actions.length" class="ap-swipe-actions">
      <button
        v-for="action in actions"
        :key="action.key"
        type="button"
        :class="action.key === 'delete' ? 'delete' : 'edit'"
        @click="close(); emit('action', action.key)"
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
