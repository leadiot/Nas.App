/**
 * 图片播放器
 * 作为通用组件使用时传入 images / defaultIndex；
 * 作为页面打开（搜索结果/最近更新）时从全局预览请求取图片与当前索引。
 *
 * 布局：顶栏（返回 / 文件名 / 索引）、中区（上一张 / 图片 / 下一张）、
 * 底栏（缩放 / 全屏 / 左右旋转 / 设为壁纸）；点击图片切换底栏显隐。
 */
<script setup>
import { computed, ref, watch } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import AppIcon from "@/components/AppIcon.vue";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { previewFile } from "@/views/common/filePreview";
import { setWallpaper as apiSetWallpaper, setWallpaperFromPath } from "@/api";
import { toastError, toastSuccess } from "@/composables/useToast";
import { errorText } from "@/utils/format";
import { t } from "@/i18n";
import { isMobile } from "@/platform";
import { activeTab, closeTab } from "@/tabs";

const props = defineProps({
  // 图片列表：字符串路径/URL，或 { path | url | src, name, id?, resId?, local? }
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

const emit = defineEmits(["change", "close"]);

const EXTERNAL = /^(https?:|data:|blob:|file:)/i;
const MIN_SCALE = 0.2;
const MAX_SCALE = 8;

// 未传 images（页签页面方式打开）时使用全局预览请求：同层列表为空则退化为单张打开项。
const pageImages = computed(() => {
  if (previewFile.kind !== "image") {
    return [];
  }
  if (previewFile.entries.length) {
    return previewFile.entries.map((item) => ({
      path: item.path,
      name: item.name,
      resId: item.resId,
      local: item.local,
    }));
  }
  return previewFile.path
    ? [{ path: previewFile.path, name: previewFile.name, resId: previewFile.resId, local: previewFile.local }]
    : [];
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
    return { name: baseName(raw), src, path: raw, local: true, id: "", resId: "" };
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
  return {
    name: raw?.name || baseName(path),
    src,
    path,
    id: raw?.id ?? "",
    resId: raw?.resId ?? "",
    local: Boolean(raw?.local),
  };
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
const panX = ref(0);
const panY = ref(0);
const dragging = ref(false);
const fullscreen = ref(false);
const toolbarVisible = ref(true);
const viewport = ref(null);
let dragStart = null;
let pointerDown = null;

const imageStyle = computed(() => ({
  transform: `translate(${panX.value}px, ${panY.value}px) scale(${scale.value}) rotate(${rotation.value}deg)`,
}));

const zoomPercent = computed(() => `${Math.round(scale.value * 100)}%`);

function resetTransform() {
  scale.value = 1;
  // 归到最近的整圈（视觉上等同 0°），避免复位时反向空转一整圈
  rotation.value = Math.round(rotation.value / 360) * 360;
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

// 旋转角度持续累加、不取模：取模会让 270°→360° 变成 270°→0°，过渡动画反向回绕。
function rotateLeft() {
  if (current.value) {
    rotation.value -= 90;
  }
}

function rotateRight() {
  if (current.value) {
    rotation.value += 90;
  }
}

function toggleToolbar() {
  toolbarVisible.value = !toolbarVisible.value;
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

// 记录指针按下位置，位移超过阈值视为拖拽，pointerup 时仅对「点击」切换底栏，避免拖拽误触发。
function onPointerDown(event) {
  pointerDown = { x: event.clientX, y: event.clientY, moved: false };
  startDrag(event);
}

function onPointerMove(event) {
  if (pointerDown) {
    const dx = event.clientX - pointerDown.x;
    const dy = event.clientY - pointerDown.y;
    if (dx * dx + dy * dy > 25) {
      pointerDown.moved = true;
    }
  }
  moveDrag(event);
}

function onPointerUp(event) {
  endDrag(event);
  const pos = pointerDown;
  pointerDown = null;
  if (pos && !pos.moved) {
    toggleToolbar();
  }
}

function handleBack() {
  if (props.images.length) {
    emit("close");
    return;
  }
  // 页签页面模式：关闭当前活动页签
  if (activeTab.value) {
    closeTab(activeTab.value.id);
  }
}

function toggleFullscreen() {
  fullscreen.value = !fullscreen.value;
}

async function setWallpaper() {
  const c = current.value;
  if (!c) {
    return;
  }
  try {
    if (c.local) {
      await setWallpaperFromPath(c.path || "", c.name || "");
    } else {
      const id = c.id || c.resId;
      if (!id) {
        throw new Error(t("tools.media.setWallpaperFailed"));
      }
      await apiSetWallpaper(id, c.name || "");
    }
    toastSuccess(t("tools.media.setWallpaperSuccess"));
  } catch (e) {
    toastError(errorText(e) || t("tools.media.setWallpaperFailed"));
  }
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
  } else if (event.key === "Escape") {
    event.preventDefault();
    handleBack();
  }
}

defineExpose({ step, resetTransform });
</script>

<template>
  <div v-if="!hasImages" class="viewer-empty-page">
    <p>{{ $t("files.preview.noFile") }}</p>
    <button type="button" class="btn" @click="goTo(PAGE_KEYS.folders)">{{ $t("menu.folders") }}</button>
  </div>

  <div v-else class="image-player" :class="{ fullscreen }" tabindex="0" @keydown="onKeydown">
    <div class="ip-top">
      <button type="button" class="ip-back" @click="handleBack">
        <AppIcon name="arrow-back" />
        <span>{{ $t("common.back") }}</span>
      </button>
      <span class="ip-name" :title="current?.name">{{ current?.name }}</span>
      <span class="ip-counter">{{ index + 1 }} / {{ list.length }}</span>
    </div>

    <div class="ip-stage">
      <button
        type="button"
        class="ip-nav ip-nav-prev"
        :disabled="list.length < 2"
        :title="$t('tools.media.prev')"
        @click="step(-1)"
      >
        <AppIcon name="chevron-right" style="transform: scaleX(-1)" />
      </button>

      <div
        ref="viewport"
        class="ip-viewport"
        :class="{ dragging }"
        @wheel.prevent="onWheel"
        @pointerdown="onPointerDown"
        @pointermove="onPointerMove"
        @pointerup="onPointerUp"
        @pointercancel="onPointerUp"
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

      <button
        type="button"
        class="ip-nav ip-nav-next"
        :disabled="list.length < 2"
        :title="$t('tools.media.next')"
        @click="step(1)"
      >
        <AppIcon name="chevron-right" />
      </button>
    </div>

    <transition name="ip-fade">
      <div v-show="toolbarVisible" class="ip-bottom">
        <div class="ip-toolbar">
          <button
            type="button"
            class="ip-tool"
            :disabled="scale <= MIN_SCALE"
            :title="$t('tools.media.zoomOut')"
            @click="zoom(1 / 1.2)"
          >
            <AppIcon name="zoom-out" />
          </button>
          <button
            type="button"
            class="ip-zoom-level"
            :title="$t('tools.media.reset')"
            @click="resetTransform"
          >
            {{ zoomPercent }}
          </button>
          <button
            type="button"
            class="ip-tool"
            :disabled="scale >= MAX_SCALE"
            :title="$t('tools.media.zoomIn')"
            @click="zoom(1.2)"
          >
            <AppIcon name="zoom-in" />
          </button>
          <button
            type="button"
            class="ip-tool"
            :title="fullscreen ? $t('tools.media.exitFullscreen') : $t('tools.media.fullscreen')"
            @click="toggleFullscreen"
          >
            <AppIcon :name="fullscreen ? 'fullscreen-exit' : 'fullscreen'" />
          </button>
          <span class="ip-sep"></span>
          <button
            type="button"
            class="ip-tool"
            :title="$t('tools.media.rotateLeft')"
            @click="rotateLeft"
          >
            <AppIcon name="rotate" style="transform: scaleX(-1)" />
          </button>
          <button
            type="button"
            class="ip-tool"
            :title="$t('tools.media.rotateRight')"
            @click="rotateRight"
          >
            <AppIcon name="rotate" />
          </button>
          <span class="ip-sep"></span>
          <button
            v-if="!isMobile"
            type="button"
            class="ip-tool"
            :title="$t('tools.media.setWallpaper')"
            @click="setWallpaper"
          >
            <AppIcon name="wallpaper" />
          </button>
        </div>
      </div>
    </transition>
  </div>
</template>

<style scoped>
.image-player {
  position: relative;
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 320px;
  background: #111418;
  color: #fff;
  overflow: hidden;
  outline: none;
  border: 1px solid var(--border);
  border-radius: 8px;
}

.image-player.fullscreen {
  position: fixed;
  inset: 0;
  z-index: 60;
  height: auto;
  min-height: 0;
  border-radius: 0;
}

.ip-top {
  display: flex;
  align-items: center;
  gap: 12px;
  flex: none;
  height: 52px;
  padding: 0 16px;
  background: rgba(20, 22, 28, 0.9);
}

.ip-back {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 6px 10px;
  border: none;
  border-radius: 6px;
  background: transparent;
  color: #fff;
  font-size: 13px;
  cursor: pointer;
}

.ip-back:hover {
  background: rgba(255, 255, 255, 0.1);
}

.ip-back :deep(svg) {
  width: 18px;
  height: 18px;
}

.ip-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  font-size: 13px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ip-counter {
  flex: none;
  font-size: 12px;
  color: #b9c0cc;
}

.ip-stage {
  position: relative;
  flex: 1;
  min-height: 0;
  display: flex;
  align-items: center;
  justify-content: center;
}

.ip-viewport {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
  touch-action: none;
  cursor: grab;
}

.ip-viewport.dragging {
  cursor: grabbing;
}

.ip-viewport img {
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

.ip-nav {
  position: absolute;
  top: 50%;
  transform: translateY(-50%);
  display: flex;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  border: none;
  border-radius: 50%;
  background: rgba(0, 0, 0, 0.35);
  color: #fff;
  cursor: pointer;
  z-index: 2;
  transition: background 0.15s;
}

.ip-nav:hover {
  background: rgba(0, 0, 0, 0.6);
}

.ip-nav:disabled {
  opacity: 0.3;
  cursor: not-allowed;
}

.ip-nav :deep(svg) {
  width: 22px;
  height: 22px;
}

.ip-nav-prev {
  left: 16px;
}

.ip-nav-next {
  right: 16px;
}

.ip-bottom {
  position: absolute;
  left: 0;
  right: 0;
  bottom: 0;
  display: flex;
  justify-content: center;
  padding: 12px;
  pointer-events: none;
  z-index: 3;
}

.ip-toolbar {
  display: flex;
  align-items: center;
  gap: 2px;
  padding: 6px 8px;
  border-radius: 24px;
  background: rgba(20, 22, 28, 0.92);
  backdrop-filter: blur(6px);
  pointer-events: auto;
}

.ip-tool {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 34px;
  height: 34px;
  border: none;
  border-radius: 50%;
  background: transparent;
  color: #e6e9ef;
  cursor: pointer;
  transition: background 0.15s;
}

.ip-tool:hover {
  background: rgba(255, 255, 255, 0.12);
}

.ip-tool:disabled {
  opacity: 0.35;
  cursor: not-allowed;
}

.ip-tool :deep(svg) {
  width: 18px;
  height: 18px;
}

.ip-zoom-level {
  min-width: 52px;
  padding: 4px 8px;
  border: none;
  border-radius: 6px;
  background: transparent;
  color: #cfd6e0;
  font-size: 12px;
  cursor: pointer;
}

.ip-zoom-level:hover {
  background: rgba(255, 255, 255, 0.1);
}

.ip-sep {
  width: 1px;
  height: 20px;
  margin: 0 6px;
  background: rgba(255, 255, 255, 0.15);
}

.ip-fade-enter-active,
.ip-fade-leave-active {
  transition: opacity 0.2s ease, transform 0.2s ease;
}

.ip-fade-enter-from,
.ip-fade-leave-to {
  opacity: 0;
  transform: translateY(8px);
}
</style>
