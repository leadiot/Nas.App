<!--
 * 移动端图片浏览器：对齐 Nas.Android ImageViewerActivity 的交互——
 * 全屏黑底、ViewPager 式左右翻页、顶部文件名与「n / total」、底部上一张/下一张/旋转/分享/删除，
 * 单击切换上下工具栏，双击与捏合缩放、放大后拖拽平移。
 * 同目录图片列表由 common/filePreview 单例提供，返回后列表页由 KeepAlive 保留目录层级。
-->
<script setup>
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import AppIcon from "@/components/AppIcon.vue";
import { localDelete } from "@/api";
import { showToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { goBack } from "@/mobileNav";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { errorText } from "@/utils/format";
import { previewFile, removePreviewEntry, setPreviewIndex } from "@/views/common/filePreview";
import { useBackHandler } from "@/composables/useBackHandler";

const MIN_SCALE = 1;
const MAX_SCALE = 8;
const SWIPE_THRESHOLD = 56;
const DOUBLE_TAP_MS = 300;

const stage = ref(null);
const pageEl = ref(null);
const loading = ref(false);
const failed = ref(false);
// 点击重试时给图片地址追加时间戳，强制 WebView 重新请求（不改动当前路径本身）。
const reloadToken = ref(0);
const barsVisible = ref(true);
const fullscreen = ref(false);
const confirmOpen = ref(false);
const busy = ref(false);

// 系统返回键：先关删除确认框，再退出全屏（都关不掉时由布局退页面）
useBackHandler(confirmOpen, () => { confirmOpen.value = false; });
useBackHandler(fullscreen, exitFullscreen);

// 原生按 resId 在目录列表里反查当前位置；这里用打开时算好的 index。
const images = computed(() => {
  if (previewFile.entries?.length) {
    return previewFile.entries;
  }
  return previewFile.path ? [{ path: previewFile.path, name: previewFile.name }] : [];
});
const total = computed(() => images.value.length);
const index = ref(clampedIndex());
const current = computed(() => images.value[index.value] ?? null);
const indexText = computed(() => `${index.value + 1} / ${total.value}`);

function clampedIndex() {
  const at = Math.max(0, previewFile.index || 0);
  return Math.min(at, Math.max(images.value.length - 1, 0));
}

// 远端预览地址是 http(s) 直链，可直接交给 <img> 加载；仅用于隐藏本地删除按钮。
function isRemotePath(path) {
  const value = String(path ?? "");
  return /^https?:\/\//i.test(value) || /^\/?(?:Api\/)?NasFile\/(?:Vf|Df)\/\d+/i.test(value);
}

const isRemote = computed(() => isRemotePath(current.value?.path));

const src = computed(() => {
  const path = current.value?.path;
  if (!path) {
    return "";
  }
  // http(s)/data/blob/file 直接交给 WebView；本地路径转 Tauri asset 协议。
  if (/^(https?:|data:|blob:|file:)/i.test(path)) {
    if (reloadToken.value && /^https?:\/\//i.test(path)) {
      const joiner = path.includes("?") ? "&" : "?";
      return `${path}${joiner}_reload=${reloadToken.value}`;
    }
    return path;
  }
  if (typeof window !== "undefined" && !("__TAURI_INTERNALS__" in window)) {
    return path;
  }
  try {
    return convertFileSrc(path);
  } catch {
    return path;
  }
});

function onImageLoad() {
  loading.value = false;
  failed.value = false;
}

function onImageError() {
  loading.value = false;
  failed.value = true;
}

watch(src, (value) => {
  loading.value = Boolean(value);
  failed.value = false;
}, { immediate: true });

function retryLoad() {
  failed.value = false;
  loading.value = Boolean(src.value);
  reloadToken.value += 1;
}

// KeepAlive 缓存下切换文件时重建所有浏览状态（原生每次 bind 都会 setScale(1.0)）
watch(() => previewFile.token, () => {
  index.value = clampedIndex();
  angles.value = {};
  resetTransform();
  barsVisible.value = true;
  confirmOpen.value = false;
});

const scale = ref(1);
const panX = ref(0);
const panY = ref(0);
const swipeDx = ref(0);
const dragging = ref(false);
const angles = ref({});
const angle = computed(() => angles.value[current.value?.path] ?? 0);

const imageStyle = computed(() => ({
  transform: `translate3d(${panX.value + swipeDx.value}px, ${panY.value}px, 0) scale(${scale.value}) rotate(${angle.value}deg)`,
}));

function clampPan() {
  const width = stage.value?.clientWidth ?? 0;
  const height = stage.value?.clientHeight ?? 0;
  const maxX = Math.max(0, ((scale.value - 1) * width) / 2);
  const maxY = Math.max(0, ((scale.value - 1) * height) / 2);
  panX.value = Math.max(-maxX, Math.min(maxX, panX.value));
  panY.value = Math.max(-maxY, Math.min(maxY, panY.value));
}

function setScale(next) {
  scale.value = Math.max(MIN_SCALE, Math.min(MAX_SCALE, Number(next.toFixed(3))));
  if (scale.value === MIN_SCALE) {
    panX.value = 0;
    panY.value = 0;
  }
  clampPan();
}

function resetTransform() {
  scale.value = 1;
  panX.value = 0;
  panY.value = 0;
  swipeDx.value = 0;
  dragging.value = false;
}

function step(delta) {
  const next = index.value + delta;
  if (next < 0 || next >= total.value) {
    return;
  }
  index.value = next;
  setPreviewIndex(next);
  resetTransform();
}

function rotate() {
  if (!current.value) {
    return;
  }
  const path = current.value.path;
  // 与原生一致：只改内存中的角度，不写回文件；旋转后重置缩放
  angles.value = { ...angles.value, [path]: (angle.value + 90) % 360 };
  resetTransform();
}

// —— 全屏：优先使用系统全屏，WebView 不支持时保留页面级全屏 ——
let nativeFullscreen = false;

async function enterFullscreen() {
  try {
    await pageEl.value?.requestFullscreen?.();
    nativeFullscreen = document.fullscreenElement === pageEl.value;
  } catch {
    nativeFullscreen = false;
  }
  fullscreen.value = true;
  barsVisible.value = true;
  document.body.dataset.viewerFullscreen = "1";
}

function exitFullscreen() {
  // 必须先同步复位本地状态：Android WebView 上 document.exitFullscreen() 的 Promise
  // 可能永不落定，若等它返回，fullscreen 会一直为 true，返回键被永久卡在「先退全屏」分支。
  const native = nativeFullscreen && Boolean(document.fullscreenElement);
  nativeFullscreen = false;
  fullscreen.value = false;
  barsVisible.value = true;
  delete document.body.dataset.viewerFullscreen;
  if (native) {
    try {
      document.exitFullscreen().catch(() => {});
    } catch {
      // 已经退出时忽略
    }
  }
}

function toggleFullscreen() {
  if (fullscreen.value) {
    exitFullscreen();
  } else {
    enterFullscreen();
  }
}

function onFullscreenChange() {
  if (nativeFullscreen && !document.fullscreenElement && fullscreen.value) {
    nativeFullscreen = false;
    fullscreen.value = false;
    barsVisible.value = true;
    delete document.body.dataset.viewerFullscreen;
  }
}

function onKeydown(event) {
  if (event.key === "Escape" && fullscreen.value) {
    event.preventDefault();
    event.stopImmediatePropagation();
    exitFullscreen();
  }
}

function close() {
  // 与原生 btnBack → finish 一致：返回键一次离开查看器。
  // 全屏在 WebView 中几乎没有视觉变化，若先退全屏再返回，用户会以为按钮失效。
  if (fullscreen.value) {
    exitFullscreen();
  }
  if (!goBack()) {
    goTo(PAGE_KEYS.sync);
  }
}

// —— 手势：左右翻页 / 单击工具栏 / 双击缩放 / 捏合缩放 / 放大平移 ——
let gesture = null;
let pinch = null;
let lastTap = 0;
let tapTimer = null;

function touchDistance(a, b) {
  return Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);
}

function onTouchStart(event) {
  if (confirmOpen.value) {
    return;
  }
  const touches = event.touches;
  if (touches.length >= 2) {
    pinch = { distance: touchDistance(touches[0], touches[1]), scale: scale.value };
    gesture = null;
    return;
  }
  if (touches.length === 1) {
    gesture = {
      x: touches[0].clientX,
      y: touches[0].clientY,
      panX: panX.value,
      panY: panY.value,
      moved: false,
    };
    dragging.value = scale.value > MIN_SCALE;
  }
}

function onTouchMove(event) {
  const touches = event.touches;
  if (pinch && touches.length >= 2) {
    const distance = touchDistance(touches[0], touches[1]);
    if (pinch.distance > 0) {
      setScale((pinch.scale * distance) / pinch.distance);
    }
    return;
  }
  if (!gesture || touches.length !== 1) {
    return;
  }

  const dx = touches[0].clientX - gesture.x;
  const dy = touches[0].clientY - gesture.y;
  if (Math.abs(dx) > 6 || Math.abs(dy) > 6) {
    gesture.moved = true;
  }
  if (scale.value > MIN_SCALE) {
    panX.value = gesture.panX + dx;
    panY.value = gesture.panY + dy;
    clampPan();
  } else if (gesture.moved && Math.abs(dx) > Math.abs(dy)) {
    swipeDx.value = dx;
  }
}

function toggleZoom() {
  setScale(scale.value > MIN_SCALE ? MIN_SCALE : 2.5);
}

function onTouchEnd(event) {
  if (pinch) {
    if (event.touches.length < 2) {
      pinch = null;
      gesture = null;
      if (scale.value === MIN_SCALE) {
        resetTransform();
      }
    }
    return;
  }
  if (!gesture) {
    return;
  }

  const moved = gesture.moved;
  gesture = null;
  dragging.value = false;

  if (moved) {
    if (scale.value === MIN_SCALE && Math.abs(swipeDx.value) > SWIPE_THRESHOLD) {
      step(swipeDx.value < 0 ? 1 : -1);
    }
    swipeDx.value = 0;
    return;
  }

  const now = Date.now();
  if (now - lastTap < DOUBLE_TAP_MS) {
    if (tapTimer) {
      clearTimeout(tapTimer);
      tapTimer = null;
    }
    lastTap = 0;
    toggleZoom();
    return;
  }
  lastTap = now;
  tapTimer = setTimeout(() => {
    barsVisible.value = !barsVisible.value;
    lastTap = 0;
    tapTimer = null;
  }, DOUBLE_TAP_MS);
}

function mimeOf(name) {
  const ext = String(name ?? "").split(".").pop()?.toLowerCase() ?? "";
  const types = {
    jpg: "image/jpeg",
    jpeg: "image/jpeg",
    png: "image/png",
    gif: "image/gif",
    webp: "image/webp",
    bmp: "image/bmp",
    wbmp: "image/vnd.wap.wbmp",
  };
  return types[ext] ?? "image/jpeg";
}

async function share() {
  if (!current.value || !src.value) {
    return;
  }
  try {
    // asset 协议返回的本地文件在 WebView 中可直接 fetch 成 Blob，再交给系统分享
    const response = await fetch(src.value);
    if (!response.ok) {
      throw new Error(String(response.status));
    }
    const blob = await response.blob();
    const file = new File([blob], current.value.name || "image.jpg", {
      type: blob.type || mimeOf(current.value.name),
    });
    if (!navigator.canShare?.({ files: [file] })) {
      showToast(t("imageViewer.shareUnsupported"));
      return;
    }
    await navigator.share({ files: [file], title: current.value.name });
  } catch (error) {
    if (error?.name !== "AbortError") {
      showToast(t("imageViewer.shareFailed"));
    }
  }
}

async function removeCurrent() {
  // 远端图片由服务端管理，本地删除命令不适用（按钮也已隐藏）。
  if (!current.value || busy.value || isRemote.value) {
    return;
  }
  busy.value = true;
  const path = current.value.path;
  try {
    await localDelete(path);
    confirmOpen.value = false;
    showToast(t("imageViewer.deleted"));

    const at = index.value;
    const hasMore = removePreviewEntry(at);
    const anglesCopy = { ...angles.value };
    delete anglesCopy[path];
    angles.value = anglesCopy;
    if (!hasMore) {
      close();
      return;
    }
    index.value = Math.min(at, images.value.length - 1);
    resetTransform();
  } catch (error) {
    showToast(errorText(error));
  } finally {
    busy.value = false;
  }
}

onMounted(() => {
  window.addEventListener("keydown", onKeydown);
  document.addEventListener("fullscreenchange", onFullscreenChange);
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKeydown);
  document.removeEventListener("fullscreenchange", onFullscreenChange);
  if (fullscreen.value) {
    exitFullscreen();
  }
  delete document.body.dataset.viewerFullscreen;
  if (tapTimer) {
    clearTimeout(tapTimer);
    tapTimer = null;
  }
});
</script>

<template>
  <div
    ref="pageEl"
    class="image-viewer"
    :class="{ fullscreen, 'bars-hidden': !barsVisible }"
  >
    <div
      ref="stage"
      class="stage"
      @touchstart="onTouchStart"
      @touchmove.prevent="onTouchMove"
      @touchend="onTouchEnd"
      @touchcancel="onTouchEnd"
    >
      <img
        v-if="src && !failed"
        class="image"
        :src="src"
        :alt="current?.name || ''"
        :style="imageStyle"
        draggable="false"
        @load="onImageLoad"
        @error="onImageError"
      />
      <div v-if="loading" class="state">{{ $t("common.loading") }}</div>
      <div v-else-if="failed" class="state state-error">
        <span>{{ $t("imageViewer.loadFailed") }}</span>
        <button type="button" class="btn btn-round retry-btn" @click="retryLoad">
          {{ $t("common.retry") }}
        </button>
      </div>
      <div v-else-if="!src" class="state">{{ $t("files.preview.noFile") }}</div>
    </div>

    <div class="top-bar">
      <button type="button" class="bar-btn" :aria-label="$t('common.back')" @click="close">
        <AppIcon name="arrow-back" />
      </button>
      <span class="iv-name" :title="current?.name || ''">{{ current?.name || "" }}</span>
      <span v-if="total > 1" class="counter">{{ indexText }}</span>
    </div>

    <div class="bottom-bar">
      <button
        type="button"
        class="bar-btn"
        :aria-label="$t('imageViewer.prev')"
        :disabled="index <= 0"
        @click="step(-1)"
      >
        <AppIcon name="skip-previous" />
      </button>
      <button
        type="button"
        class="bar-btn"
        :aria-label="$t('imageViewer.next')"
        :disabled="index >= total - 1"
        @click="step(1)"
      >
        <AppIcon name="skip-next" />
      </button>
      <button type="button" class="bar-btn" :aria-label="$t('imageViewer.rotate')" @click="rotate">
        <AppIcon name="rotate" />
      </button>
      <button
        type="button"
        class="bar-btn"
        :aria-label="fullscreen ? $t('viewer.exitFullscreen') : $t('viewer.fullscreen')"
        @click="toggleFullscreen"
      >
        <AppIcon :name="fullscreen ? 'fullscreen-exit' : 'fullscreen'" />
      </button>
      <button type="button" class="bar-btn" :aria-label="$t('imageViewer.share')" @click="share">
        <AppIcon name="share" />
      </button>
      <button
        v-if="!isRemote"
        type="button"
        class="bar-btn danger"
        :aria-label="$t('common.delete')"
        @click="confirmOpen = true"
      >
        <AppIcon name="trash" />
      </button>
    </div>

    <div v-if="confirmOpen" class="confirm-mask" @click.self="confirmOpen = false">
      <div class="confirm-card">
        <p class="confirm-text">
          {{ $t("imageViewer.deleteConfirm", { name: current?.name || "" }) }}
        </p>
        <div class="confirm-actions">
          <button type="button" class="btn confirm-btn" @click="confirmOpen = false">
            {{ $t("common.cancel") }}
          </button>
          <button type="button" class="btn btn-danger confirm-btn" :disabled="busy" :loading="busy" :aria-busy="busy" @click="removeCurrent">
            {{ $t("common.delete") }}
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.image-viewer {
  position: relative;
  width: 100%;
  height: 100%;
  overflow: hidden;
  background: #000000;
}

.image-viewer.fullscreen {
  position: fixed;
  inset: 0;
  z-index: 90;
  height: auto;
}

.stage {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 100%;
  height: 100%;
  overflow: hidden;
  touch-action: none;
}

.image {
  max-width: 100%;
  max-height: 100%;
  object-fit: contain;
  user-select: none;
  transform-origin: center center;
  will-change: transform;
}

.state {
  position: absolute;
  color: #b9c0cc;
  font-size: 14px;
}

.state-error {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 12px;
  padding: 0 24px;
  text-align: center;
}

.retry-btn {
  padding: 0 16px;
  border-color: rgba(255, 255, 255, 0.35);
  background: transparent;
  color: #ffffff;
  font-size: 13px;
}

.retry-btn:not(:disabled):hover,
.retry-btn:not(:disabled):active {
  border-color: rgba(255, 255, 255, 0.75);
  background: rgba(255, 255, 255, 0.12);
  color: #ffffff;
}

.top-bar,
.bottom-bar {
  position: absolute;
  right: 0;
  left: 0;
  z-index: 2;
  display: flex;
  align-items: center;
  transition: opacity 0.2s ease;
}

.top-bar {
  top: 0;
  gap: 4px;
  padding: calc(var(--inset-top) + 4px) 12px 12px 8px;
  background: linear-gradient(to bottom, rgba(0, 0, 0, 0.54), rgba(0, 0, 0, 0));
}

.bottom-bar {
  bottom: 0;
  justify-content: space-around;
  padding: 12px 8px;
  background: linear-gradient(to top, rgba(0, 0, 0, 0.65), rgba(0, 0, 0, 0));
}

.bars-hidden .top-bar,
.bars-hidden .bottom-bar {
  opacity: 0;
  pointer-events: none;
}

.bar-btn {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 48px;
  height: 48px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: #ffffff;
}

.bar-btn:active {
  background: rgba(255, 255, 255, 0.16);
}

.bar-btn:disabled {
  opacity: 0.35;
}

.bar-btn svg {
  width: 24px;
  height: 24px;
}

.danger {
  color: #ff6b6b;
}

/* 不复用全局 .file-name：列表样式会把名字限制在 44vw 内，计数器就无法贴住窗口右侧。 */
.iv-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  color: #ffffff;
  font-size: 14px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.counter {
  flex: none;
  color: #ffffff;
  font-size: 13px;
}

.confirm-mask {
  position: absolute;
  inset: 0;
  z-index: 5;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(0, 0, 0, 0.5);
}

.confirm-card {
  width: min(320px, calc(100% - 40px));
  padding: 20px;
  border-radius: 12px;
  background: var(--panel);
  color: var(--text);
}

.confirm-text {
  margin: 0 0 18px;
  font-size: 14px;
  line-height: 1.5;
  overflow-wrap: anywhere;
}

.confirm-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}

.confirm-btn {
  min-width: 64px;
  font-size: 14px;
}
</style>
