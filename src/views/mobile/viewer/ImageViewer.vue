<!--
 * 移动端图片浏览器：对齐 Nas.Android ImageViewerActivity 的交互——
 * 全屏黑底、ViewPager 式左右翻页、顶部文件名与「n / total」、底部上一张/下一张/旋转/分享/删除，
 * 单击切换上下工具栏，双击与捏合缩放、放大后拖拽平移。
 * 同目录图片列表由 common/filePreview 单例提供，返回后列表页由 KeepAlive 保留目录层级。
-->
<script setup>
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import AppIcon from "@/components/AppIcon.vue";
import { localDelete, remoteMediaData } from "@/api";
import { showToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { goBack } from "@/mobileNav";
import { goTo } from "@/navigate";
import { errorText } from "@/utils/format";
import { previewFile } from "@/views/common/filePreview";

const MIN_SCALE = 1;
const MAX_SCALE = 8;
const SWIPE_THRESHOLD = 56;
const DOUBLE_TAP_MS = 300;

const stage = ref(null);
const localLoading = ref(false);
const remoteLoading = ref(false);
const remoteSrc = ref("");
const failed = ref(false);
const barsVisible = ref(true);
const confirmOpen = ref(false);
const busy = ref(false);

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

// 远端预览地址是 http(s) 直链，但 WebView 的 <img> 无法附加鉴权头，
// 因此由 Rust 代理带 Authorization 取回字节，转成 blob 地址后再渲染。
function isRemotePath(path) {
  const value = String(path ?? "");
  // 同时兼容完整 http(s) 预览地址与服务端相对路径 /Api/NasFile/Vf/{id}。
  return /^https?:\/\//i.test(value) || /^\/?(?:Api\/)?NasFile\/(?:Vf|Df)\/\d+/i.test(value);
}

// 预览地址形如 /Api/NasFile/Vf/{id}；解析不到编号时退回直链，不阻断展示。
function mediaIdFromUrl(path) {
  const match = String(path ?? "").match(/\/(?:Vf|Df)\/(\d+)(?:[/?#]|$)/i);
  return match?.[1] ?? "";
}

function blobUrlOf(data) {
  const binary = atob(data?.data || "");
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) {
    bytes[i] = binary.charCodeAt(i);
  }
  return URL.createObjectURL(new Blob([bytes], { type: data?.mime || "image/jpeg" }));
}

const isRemote = computed(() => isRemotePath(current.value?.path));
const loading = computed(() => localLoading.value || remoteLoading.value);

const localSrc = computed(() => {
  const path = current.value?.path;
  if (!path) {
    return "";
  }
  if (/^(https?:|data:|blob:|file:)/i.test(path)) {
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
// 远端图片在代理取回前 src 为空，避免 <img> 先用无鉴权直链触发 401。
const src = computed(() => (isRemote.value ? remoteSrc.value : localSrc.value));

function onImageLoad() {
  localLoading.value = false;
  remoteLoading.value = false;
  failed.value = false;
}

function onImageError() {
  localLoading.value = false;
  remoteLoading.value = false;
  failed.value = true;
}

watch(localSrc, (value) => {
  if (!isRemote.value) {
    localLoading.value = Boolean(value);
    failed.value = false;
  }
}, { immediate: true });

const remoteCache = new Map();
let remoteSeq = 0;

watch(() => current.value?.path, async (path) => {
  const seq = ++remoteSeq;
  remoteSrc.value = "";
  failed.value = false;
  remoteLoading.value = false;
  if (!isRemotePath(path)) {
    return;
  }

  const id = mediaIdFromUrl(path);
  if (!id) {
    remoteSrc.value = path;
    return;
  }
  if (remoteCache.has(id)) {
    remoteSrc.value = remoteCache.get(id);
    return;
  }

  remoteLoading.value = true;
  try {
    const data = await remoteMediaData(id);
    const url = blobUrlOf(data);
    remoteCache.set(id, url);
    if (seq === remoteSeq) {
      remoteSrc.value = url;
    }
  } catch (error) {
    if (seq === remoteSeq) {
      showToast(errorText(error));
      // 解析/代理失败时仍尝试直链，兼容服务端允许匿名预览的部署。
      remoteSrc.value = path;
    }
  } finally {
    if (seq === remoteSeq) {
      remoteLoading.value = false;
    }
  }
}, { immediate: true });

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
  previewFile.index = next;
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

function close() {
  if (!goBack()) {
    goTo("sync");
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
    if (previewFile.entries.length) {
      previewFile.entries.splice(at, 1);
      const anglesCopy = { ...angles.value };
      delete anglesCopy[path];
      angles.value = anglesCopy;
    }
    if (!previewFile.entries.length) {
      close();
      return;
    }
    index.value = Math.min(at, previewFile.entries.length - 1);
    previewFile.index = index.value;
    previewFile.path = previewFile.entries[index.value].path;
    previewFile.name = previewFile.entries[index.value].name;
    resetTransform();
  } catch (error) {
    showToast(errorText(error));
  } finally {
    busy.value = false;
  }
}

onBeforeUnmount(() => {
  if (tapTimer) {
    clearTimeout(tapTimer);
    tapTimer = null;
  }
  remoteCache.forEach((url) => URL.revokeObjectURL(url));
  remoteCache.clear();
});
</script>

<template>
  <div class="image-viewer" :class="{ 'bars-hidden': !barsVisible }">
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
      <div v-else-if="failed || !src" class="state">
        {{ src ? $t("files.remote.unsupported") : $t("files.preview.noFile") }}
      </div>
    </div>

    <div class="top-bar">
      <button type="button" class="bar-btn" :aria-label="$t('common.back')" @click="close">
        <AppIcon name="arrow-back" />
      </button>
      <span class="file-name" :title="current?.name || ''">{{ current?.name || "" }}</span>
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
        <AppIcon name="chevron-left" />
      </button>
      <button
        type="button"
        class="bar-btn"
        :aria-label="$t('imageViewer.next')"
        :disabled="index >= total - 1"
        @click="step(1)"
      >
        <AppIcon name="chevron-right" />
      </button>
      <button type="button" class="bar-btn" :aria-label="$t('imageViewer.rotate')" @click="rotate">
        <AppIcon name="rotate" />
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
          <button type="button" class="confirm-btn" @click="confirmOpen = false">
            {{ $t("common.cancel") }}
          </button>
          <button type="button" class="confirm-btn danger" :disabled="busy" @click="removeCurrent">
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
  padding: calc(var(--inset-top) + 4px) 8px 12px;
  background: linear-gradient(to bottom, rgba(0, 0, 0, 0.54), rgba(0, 0, 0, 0));
}

.bottom-bar {
  bottom: 0;
  justify-content: space-around;
  padding: 12px 8px calc(var(--inset-bottom) + 8px);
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

.file-name {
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
  padding-right: 4px;
  color: #ffffff;
  font-size: 13px;
  opacity: 0.86;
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
  padding: 8px 12px;
  border: 1px solid var(--border);
  border-radius: 6px;
  background: var(--panel);
  color: var(--text);
  font-size: 14px;
}

.confirm-btn.danger {
  border-color: #d94444;
  background: #d94444;
  color: #ffffff;
}

.confirm-btn:disabled {
  opacity: 0.5;
}
</style>
