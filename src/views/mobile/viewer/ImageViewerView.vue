<!--
 * 移动端图片浏览器：对齐 Nas.Android ImageViewerActivity 的交互——
 * 全屏黑底、按系统配置选择上下（默认）或左右滑动翻页、顶部文件名与「n / total」、底部上一张/下一张/旋转/分享/删除，
 * 单击切换上下工具栏，双击与捏合缩放、放大后拖拽平移；加载中给出转圈、文件名与序号提示。
 * 同目录图片列表由 common/filePreview 单例提供，返回后列表页由 KeepAlive 保留目录层级。
-->
<script setup>
import ScButton from "@/components/ScButton.vue";
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import ScDialog from "@/components/ScDialog.vue";
import ScIcon from "@/components/ScIcon.vue";
import { localDelete, remoteDelete } from "@/api";
import { showToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { goBack } from "@/mobileNav";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { preferences } from "@/preferences";
import { errorText } from "@/utils/format";
import { previewFile, removePreviewEntry, setPreviewIndex } from "@/views/common/filePreview";
import { useBackHandler } from "@/composables/useBackHandler";

const MIN_SCALE = 1;
const MAX_SCALE = 8;
const SWIPE_THRESHOLD = 56;
const DOUBLE_TAP_MS = 300;

const stage = ref(null);
const pageEl = ref(null);
// 加载提示延迟显示：翻页时图片常命中缓存，立即闪一行文字反而像卡顿；
// 180ms 后才出提示，重试时立即显示。
const showLoading = ref(false);
let loadingTimer = null;
const failed = ref(false);
// 点击重试时给图片地址追加时间戳，强制 WebView 重新请求（不改动当前路径本身）。
const reloadToken = ref(0);
const barsVisible = ref(true);
const fullscreen = ref(false);
const confirmOpen = ref(false);
const busy = ref(false);

// 系统返回键：删除确认框由 ScDialog 内部接管，这里只处理退出全屏
// （都关不掉时由布局退页面）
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

// 远端预览地址是 http(s) 直链，可直接交给 <img> 加载。
function isRemotePath(path) {
  const value = String(path ?? "");
  return /^https?:\/\//i.test(value) || /^\/?(?:Api\/)?NasFile\/(?:Vf|Df)\/\d+/i.test(value);
}

const isRemote = computed(() => isRemotePath(current.value?.path));

// 服务端删除是统一软删除接口（DELETE /Api/NasResFile?ids=...），只需 resId、不按空间分路由。
// 相册等没有 resId 的远端条目仍不显示删除按钮。
const canDeleteRemote = computed(() => {
  const item = current.value;
  return Boolean(item && !item.local && item.resId);
});
const canDelete = computed(() => canDeleteRemote.value || Boolean(current.value && !isRemote.value && current.value.path));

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

function setLoading(value, immediate = false) {
  if (loadingTimer) {
    clearTimeout(loadingTimer);
    loadingTimer = null;
  }
  if (!value) {
    showLoading.value = false;
    return;
  }
  // 重试时已经立即显示了，src 变化触发的 watch 不要再重启定时器造成空档。
  if (immediate || showLoading.value) {
    showLoading.value = true;
    return;
  }
  loadingTimer = setTimeout(() => {
    showLoading.value = true;
    loadingTimer = null;
  }, 180);
}

function onImageLoad() {
  setLoading(false);
  failed.value = false;
}

function onImageError() {
  setLoading(false);
  failed.value = true;
}

watch(src, (value) => {
  setLoading(Boolean(value));
  failed.value = false;
}, { immediate: true });

function retryLoad() {
  failed.value = false;
  setLoading(Boolean(src.value), true);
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
const swipeDy = ref(0);
const dragging = ref(false);
const angles = ref({});
const angle = computed(() => angles.value[current.value?.path] ?? 0);

const imageStyle = computed(() => ({
  transform: `translate3d(${panX.value + swipeDx.value}px, ${panY.value + swipeDy.value}px, 0) scale(${scale.value}) rotate(${angle.value}deg)`,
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
  swipeDy.value = 0;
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

// —— 手势：按配置主轴翻页 / 单击工具栏 / 双击缩放 / 捏合缩放 / 放大平移 ——
// 系统配置 ui.image_swipe：vertical（默认，上下）/ horizontal（水平），
// preferences.js 启动时载入，设置页改动后同一响应式状态立即生效。
const swipeAxis = computed(() => (preferences.imageSwipe === "horizontal" ? "x" : "y"));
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
      axis: null,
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
  // 首次超过阈值时锁主轴：仅当手势主导方向与配置一致才算翻页，
  // 否则记为 moved 但不产生位移（垂直/水平方向互不干扰，也不会误触发单击）。
  if (!gesture.axis && (Math.abs(dx) > 6 || Math.abs(dy) > 6)) {
    const dominant = Math.abs(dx) > Math.abs(dy) ? "x" : "y";
    gesture.axis = dominant === swipeAxis.value ? swipeAxis.value : "none";
    gesture.moved = true;
  }
  if (scale.value > MIN_SCALE) {
    panX.value = gesture.panX + dx;
    panY.value = gesture.panY + dy;
    clampPan();
  } else if (gesture.axis === "x") {
    swipeDx.value = dx;
  } else if (gesture.axis === "y") {
    // 上滑下一张、下滑上一张，给与水平翻页一致的跟手位移反馈。
    swipeDy.value = dy;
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
  const axis = gesture.axis;
  gesture = null;
  dragging.value = false;

  if (moved) {
    if (scale.value === MIN_SCALE && axis === swipeAxis.value) {
      const delta = axis === "x" ? swipeDx.value : swipeDy.value;
      // 左滑 / 上滑（delta < 0）切到下一张，右滑 / 下滑回到上一张。
      if (Math.abs(delta) > SWIPE_THRESHOLD) {
        step(delta < 0 ? 1 : -1);
      }
    }
    swipeDx.value = 0;
    swipeDy.value = 0;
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
      showToast(t("viewer.image.shareUnsupported"));
      return;
    }
    await navigator.share({ files: [file], title: current.value.name });
  } catch (error) {
    if (error?.name !== "AbortError") {
      showToast(t("viewer.image.shareFailed"));
    }
  }
}

async function removeCurrent() {
  if (!current.value || busy.value || !canDelete.value) {
    return;
  }
  busy.value = true;
  const item = current.value;
  const path = item.path;
  try {
    if (canDeleteRemote.value) {
      // 远端走统一软删除接口（移入回收站），本地走 checked_path 白名单删除。
      await remoteDelete([String(item.resId)]);
    } else {
      await localDelete(path);
    }
    confirmOpen.value = false;
    showToast(t("viewer.image.deleted"));

    const at = index.value;
    const hasMore = removePreviewEntry(at);
    const anglesCopy = { ...angles.value };
    delete anglesCopy[path];
    angles.value = anglesCopy;
    if (!hasMore) {
      close();
      return;
    }
    // 保持当前索引不动，让原本的下一张顶上来继续展示；删到末尾没有后续才回退到新末位。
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
  if (loadingTimer) {
    clearTimeout(loadingTimer);
    loadingTimer = null;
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
        :class="{ 'image-loading': showLoading }"
        :src="src"
        :alt="current?.name || ''"
        :style="imageStyle"
        draggable="false"
        @load="onImageLoad"
        @error="onImageError"
      />
      <div v-if="showLoading" class="state state-loading">
        <span class="loading-spinner" aria-hidden="true"></span>
        <span>{{ $t("viewer.image.loading") }}</span>
        <span v-if="current?.name" class="state-name" :title="current.name">{{ current.name }}</span>
        <span v-if="total > 1" class="state-index">{{ indexText }}</span>
      </div>
      <div v-else-if="failed" class="state state-error">
        <ScIcon name="toast-alert" :size="40" color="var(--sc-on-surface-hint)" />
        <span>{{ $t("viewer.image.loadFailed") }}</span>
        <span v-if="current?.name" class="state-name" :title="current.name">{{ current.name }}</span>
        <ScButton round class="retry-btn" @click="retryLoad">
          {{ $t("common.action.retry") }}
        </ScButton>
      </div>
      <div v-else-if="!src" class="state">{{ $t("files.preview.noFile") }}</div>
    </div>

    <div class="top-bar">
      <button type="button" class="bar-btn" :aria-label="$t('common.action.back')" @click="close">
        <ScIcon name="arrow-back" />
      </button>
      <span class="iv-name" :title="current?.name || ''">{{ current?.name || "" }}</span>
      <span v-if="total > 1" class="counter">{{ indexText }}</span>
    </div>

    <div class="bottom-bar">
      <button
        type="button"
        class="bar-btn"
        :aria-label="$t('common.action.prev')"
        :disabled="index <= 0"
        @click="step(-1)"
      >
        <ScIcon name="skip-previous" />
      </button>
      <button
        type="button"
        class="bar-btn"
        :aria-label="$t('common.action.next')"
        :disabled="index >= total - 1"
        @click="step(1)"
      >
        <ScIcon name="skip-next" />
      </button>
      <button type="button" class="bar-btn" :aria-label="$t('viewer.image.rotate')" @click="rotate">
        <ScIcon name="rotate" />
      </button>
      <button
        type="button"
        class="bar-btn"
        :aria-label="fullscreen ? $t('viewer.image.exitFullscreen') : $t('common.action.fullscreen')"
        @click="toggleFullscreen"
      >
        <ScIcon :name="fullscreen ? 'fullscreen-exit' : 'fullscreen'" />
      </button>
      <button type="button" class="bar-btn" :aria-label="$t('common.action.share')" @click="share">
        <ScIcon name="share" />
      </button>
      <button
        v-if="canDelete"
        type="button"
        class="bar-btn danger"
        :aria-label="$t('common.action.delete')"
        :disabled="busy"
        @click="confirmOpen = true"
      >
        <ScIcon name="trash" />
      </button>
    </div>

    <ScDialog v-model:open="confirmOpen" :title="$t('common.action.delete')">
      <p class="iv-confirm-text">
        {{ $t("viewer.image.deleteConfirm", { name: current?.name || "" }) }}
      </p>
      <template #actions>
        <ScButton @click="confirmOpen = false">
          {{ $t("common.action.cancel") }}
        </ScButton>
        <ScButton type="danger" :disabled="busy" :loading="busy" :aria-busy="busy" @click="removeCurrent">
          {{ $t("common.action.delete") }}
        </ScButton>
      </template>
    </ScDialog>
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

.image-common.action.fullscreen {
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
  transition: opacity 0.18s ease;
}

/* 加载提示出现时压暗尚未替换的旧图，避免新旧图与提示叠在一起看不清 */
.image-loading {
  opacity: 0.32;
}

.state {
  position: absolute;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 10px;
  max-width: 82%;
  padding: 0 24px;
  color: #b9c0cc;
  font-size: 14px;
  text-align: center;
}

.state-loading,
.state-error {
  gap: 12px;
}

.loading-spinner {
  width: 34px;
  height: 34px;
  border: 3px solid rgba(255, 255, 255, 0.2);
  border-top-color: #ffffff;
  border-radius: 50%;
  animation: iv-spin 0.8s linear infinite;
}

@keyframes iv-spin {
  to { transform: rotate(360deg); }
}

.state-name {
  max-width: 100%;
  overflow: hidden;
  color: #8f97a5;
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.state-index {
  color: #8f97a5;
  font-size: 12px;
  font-variant-numeric: tabular-nums;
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
  font-variant-numeric: tabular-nums;
}

.iv-confirm-text {
  margin: 0;
  line-height: 1.5;
  overflow-wrap: anywhere;
}
</style>
