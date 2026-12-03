/**
 * 图片播放器
 * 作为通用组件使用时传入 images / defaultIndex；
 * 作为页面打开（搜索结果/最近更新）时从全局预览请求取图片与当前索引。
 */
<script setup>
import { computed, ref, watch } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import MediaView from "@/components/MediaView.vue";
import { previewFile } from "@/views/common/filePreview";

const props = defineProps({
  // 图片列表：字符串路径/URL，或 { path | url | src, name }
  images: {
    type: Array,
    default: () => [],
  },
  // 默认显示的图片索引
  defaultIndex: {
    type: Number,
    default: 0,
  },
});

const emit = defineEmits(["change"]);

const EXTERNAL = /^(https?:|data:|blob:|file:)/i;
const MIN_SCALE = 0.2;
const MAX_SCALE = 8;

// 未传 images（页签页面方式打开）时使用全局预览请求：同层列表为空则退化为单张打开项。
const pageImages = computed(() => {
  if (previewFile.kind !== "image") {
    return [];
  }
  if (previewFile.entries.length) {
    return previewFile.entries.map((item) => ({ path: item.path, name: item.name }));
  }
  return previewFile.path ? [{ path: previewFile.path, name: previewFile.name }] : [];
});

const sourceImages = computed(() => (props.images.length ? props.images : pageImages.value));
const activeIndex = computed(() => (props.images.length ? props.defaultIndex : previewFile.index));

function baseName(path) {
  return String(path).split(/[\\/]/).pop() || String(path);
}

function toItem(raw) {
  if (typeof raw === "string") {
    let src = raw;
    if (!EXTERNAL.test(raw)) {
      try {
        src = convertFileSrc(raw);
      } catch {
        src = raw;
      }
    }
    return { name: baseName(raw), src };
  }

  const path = raw?.path ?? raw?.url ?? raw?.src ?? "";
  let src = path;
  if (path && !EXTERNAL.test(path)) {
    try {
      src = convertFileSrc(path);
    } catch {
      src = path;
    }
  }
  return { name: raw?.name || baseName(path), src };
}

const list = computed(() => sourceImages.value.map(toItem));
const hasImages = computed(() => list.value.length > 0);

function clamp(value) {
  if (list.value.length === 0) {
    return 0;
  }
  return Math.min(list.value.length - 1, Math.max(0, value));
}

const index = ref(0);

watch(
  () => [activeIndex.value, list.value.length],
  () => {
    index.value = clamp(activeIndex.value);
  },
  { immediate: true },
);

// 页签复用：再次打开另一张图片时 token 变化，跟随最新请求的索引。
watch(
  () => previewFile.token,
  () => {
    if (!props.images.length) {
      index.value = clamp(previewFile.index);
    }
  },
);

const current = computed(() => list.value[index.value] ?? null);

const scale = ref(1);
const rotation = ref(0);
const flipX = ref(false);
const panX = ref(0);
const panY = ref(0);
const dragging = ref(false);
const fullscreen = ref(false);
const viewport = ref(null);
let dragStart = null;

const imageStyle = computed(() => ({
  transform: `translate(${panX.value}px, ${panY.value}px) scale(${scale.value}) rotate(${rotation.value}deg) scaleX(${flipX.value ? -1 : 1})`,
}));

function resetTransform() {
  scale.value = 1;
  rotation.value = 0;
  flipX.value = false;
  panX.value = 0;
  panY.value = 0;
}

watch(index, resetTransform);

function step(delta) {
  const total = list.value.length;
  if (total === 0) {
    return;
  }

  index.value = (index.value + delta + total) % total;
  emit("change", index.value, list.value[index.value]);
}

function zoom(factor) {
  if (!current.value) {
    return;
  }

  const next = scale.value * factor;
  scale.value = Math.min(MAX_SCALE, Math.max(MIN_SCALE, Number(next.toFixed(3))));
}

function onWheel(event) {
  zoom(event.deltaY < 0 ? 1.1 : 1 / 1.1);
}

function rotate() {
  if (current.value) {
    rotation.value = (rotation.value + 90) % 360;
  }
}

function flip() {
  if (current.value) {
    flipX.value = !flipX.value;
  }
}

function startDrag(event) {
  if (!current.value || scale.value <= 1) {
    return;
  }

  dragging.value = true;
  dragStart = { x: event.clientX - panX.value, y: event.clientY - panY.value };
  viewport.value?.setPointerCapture?.(event.pointerId);
}

function moveDrag(event) {
  if (!dragging.value || !dragStart) {
    return;
  }

  panX.value = event.clientX - dragStart.x;
  panY.value = event.clientY - dragStart.y;
}

function endDrag(event) {
  dragging.value = false;
  dragStart = null;
  viewport.value?.releasePointerCapture?.(event.pointerId);
}

function toggleFullscreen() {
  fullscreen.value = !fullscreen.value;
}

function onKeydown(event) {
  if (event.key === "ArrowLeft") {
    event.preventDefault();
    step(-1);
  } else if (event.key === "ArrowRight") {
    event.preventDefault();
    step(1);
  } else if (event.key === "+" || event.key === "=") {
    zoom(1.2);
  } else if (event.key === "-") {
    zoom(1 / 1.2);
  }
}

defineExpose({ step, resetTransform });
</script>

<template>
  <MediaView v-if="!hasImages" kind="image" />

  <div v-else class="image-player" :class="{ fullscreen }" tabindex="0" @keydown="onKeydown">
    <div class="player-head">
      <span class="player-name" :title="current?.name">{{ current?.name }}</span>
      <span class="player-counter">{{ index + 1 }} / {{ list.length }}</span>
      <div class="player-actions">
        <button type="button" class="btn" :disabled="list.length < 2" @click="step(-1)">
          {{ $t("tools.media.prev") }}
        </button>
        <button type="button" class="btn" :disabled="list.length < 2" @click="step(1)">
          {{ $t("tools.media.next") }}
        </button>
        <button type="button" class="btn" :disabled="scale <= MIN_SCALE" @click="zoom(1 / 1.2)">
          {{ $t("tools.media.zoomOut") }}
        </button>
        <button type="button" class="btn" :disabled="scale >= MAX_SCALE" @click="zoom(1.2)">
          {{ $t("tools.media.zoomIn") }}
        </button>
        <button type="button" class="btn" @click="rotate">{{ $t("tools.media.rotate") }}</button>
        <button type="button" class="btn" @click="flip">{{ $t("tools.media.flip") }}</button>
        <button type="button" class="btn" @click="resetTransform">{{ $t("tools.media.reset") }}</button>
        <button type="button" class="btn" @click="toggleFullscreen">
          {{ fullscreen ? $t("tools.media.exitFullscreen") : $t("tools.media.fullscreen") }}
        </button>
      </div>
    </div>

    <div
      ref="viewport"
      class="image-viewport"
      :class="{ dragging }"
      @wheel.prevent="onWheel"
      @pointerdown="startDrag"
      @pointermove="moveDrag"
      @pointerup="endDrag"
      @pointercancel="endDrag"
    >
      <img
        v-if="current"
        :src="current.src"
        :style="imageStyle"
        :alt="current.name"
        draggable="false"
        @dragstart.prevent
      />
      <p v-else class="stage-empty">{{ $t("tools.media.imageEmpty") }}</p>
    </div>
  </div>
</template>

<style scoped>
.image-player {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 320px;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--panel);
  overflow: hidden;
  outline: none;
}

.image-player.fullscreen {
  position: fixed;
  inset: 0;
  z-index: 60;
  height: auto;
  border: none;
  border-radius: 0;
}

.player-head {
  display: flex;
  align-items: center;
  gap: 12px;
  flex-wrap: wrap;
  padding: 8px 12px;
  border-bottom: 1px solid var(--border);
}

.player-name {
  overflow: hidden;
  font-size: 13px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.player-counter {
  font-size: 12px;
  color: var(--muted);
  flex: none;
}

.player-actions {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
  margin-left: auto;
}

.image-viewport {
  display: flex;
  flex: 1;
  align-items: center;
  justify-content: center;
  min-height: 0;
  background: #1f2430;
  overflow: hidden;
  touch-action: none;
  cursor: grab;
}

.image-viewport.dragging {
  cursor: grabbing;
}

.image-viewport img {
  max-width: 100%;
  max-height: 100%;
  object-fit: contain;
  user-select: none;
  transition: transform 0.12s ease-out;
}

.stage-empty {
  color: #b9c0cc;
  font-size: 13px;
}
</style>
