<!--
 * 移动端视频播放器：对齐 Nas.Android VideoPlayerActivity 的交互——
 * 单文件播放、播放/暂停遮罩、自定义进度条、时长显示、横竖屏切换；
 * 进入即沉浸全屏、单击播放/暂停、沉浸下双击切换控件、长按左侧快退/右侧快进、
 * 返回恢复竖屏并退出。另外补上原生缺失的屏幕常亮（Wake Lock），播放时保持屏幕点亮。
-->
<script setup>
import {
  computed,
  nextTick,
  onActivated,
  onBeforeUnmount,
  onDeactivated,
  onMounted,
  ref,
  watch,
} from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import { setScreenOrientation } from "@/api";
import ScIcon from "@/components/ScIcon.vue";
import ScSlider from "@/components/ScSlider.vue";
import { showToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { goBack } from "@/mobileNav";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { previewRequest } from "@/views/common/filePreview";

const pageEl = ref(null);
const videoEl = ref(null);
const playing = ref(false);
const currentTime = ref(0);
const duration = ref(0);
const seekValue = ref(0);
const seeking = ref(false);
// 沉浸态：进入播放器即启用，驱动控件自动隐藏与返回键的 Esc 拦截
const fullscreen = ref(false);
const landscape = ref(false);
const controlsVisible = ref(true);
const hint = ref("");

// 本地路径快照：与音频播放器同理，失活期间 previewFile 会被其它查看器改写，
// 若 src 直接依赖全局 path，缓存的视频会被 load 成非视频地址并误报播放失败。
const sourcePath = ref("");
const sourceName = ref("");

function syncSource(request) {
  sourcePath.value = request.path || "";
  sourceName.value = request.name || "";
}

const src = computed(() => {
  const path = sourcePath.value;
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

function formatTime(seconds) {
  const n = Math.max(0, Math.floor(Number(seconds) || 0));
  return `${String(Math.floor(n / 60)).padStart(2, "0")}:${String(n % 60).padStart(2, "0")}`;
}

async function playVideo(silent = false) {
  if (!videoEl.value || !src.value) {
    return;
  }
  try {
    await videoEl.value.play();
  } catch {
    // 打开媒体后的自动播放可能被 WebView 策略拒绝，静默降级为手动点击，不打扰用户
    if (!silent) {
      showToast(t("viewer.video.error"));
    }
  }
}

function togglePlay() {
  if (!videoEl.value) {
    return;
  }
  if (videoEl.value.paused) {
    playVideo();
  } else {
    videoEl.value.pause();
  }
  showControls();
}

function onLoadedMetadata() {
  const value = videoEl.value?.duration;
  duration.value = Number.isFinite(value) ? value : 0;
  // 打开新媒体后默认自动播放；仅消费一次，手动暂停/重载不会反复触发
  if (autoPlay) {
    autoPlay = false;
    playVideo(true);
  }
}

function onTimeUpdate() {
  if (seeking.value || !videoEl.value) {
    return;
  }
  currentTime.value = videoEl.value.currentTime;
  seekValue.value = currentTime.value;
}

function onSeekInput() {
  seeking.value = true;
  currentTime.value = seekValue.value;
}

function onSeekChange() {
  seeking.value = false;
  if (videoEl.value && duration.value) {
    videoEl.value.currentTime = seekValue.value;
  }
}

// —— 播放时屏幕常亮（原生没有，WebView 侧补强）——
let wakeLock = null;

async function requestWakeLock() {
  try {
    if (navigator.wakeLock && !wakeLock) {
      wakeLock = await navigator.wakeLock.request("screen");
    }
  } catch {
    // 不支持时静默降级
  }
}

async function releaseWakeLock() {
  try {
    await wakeLock?.release();
  } catch {
    // 释放失败无需提示
  }
  wakeLock = null;
}

function stopPlayback() {
  videoEl.value?.pause();
  releaseWakeLock();
}

// —— 控件显隐 ——
let hideTimer = null;

function showControls() {
  controlsVisible.value = true;
  scheduleHideControls();
}

function scheduleHideControls() {
  if (hideTimer) {
    clearTimeout(hideTimer);
    hideTimer = null;
  }
  // 与原生一致：沉浸播放 3 秒后自动隐藏控件，暂停时立即显示
  if (!fullscreen.value || !playing.value) {
    return;
  }
  hideTimer = setTimeout(() => {
    if (fullscreen.value && playing.value) {
      controlsVisible.value = false;
    }
    hideTimer = null;
  }, 3000);
}

// —— 沉浸态：进入播放器即占满全屏并隐藏系统栏，无需手动点全屏 ——
let nativeFullscreen = false;

async function enterImmersive() {
  if (fullscreen.value) {
    return;
  }
  try {
    await pageEl.value?.requestFullscreen?.();
    nativeFullscreen = document.fullscreenElement === pageEl.value;
  } catch {
    nativeFullscreen = false;
  }
  fullscreen.value = true;
  document.body.dataset.viewerFullscreen = "1";
  showControls();
}

function exitImmersive() {
  // 先同步复位本地状态：Android WebView 上 document.exitFullscreen() 的 Promise 可能迟迟不 settle
  const wasNative = nativeFullscreen && document.fullscreenElement;
  nativeFullscreen = false;
  fullscreen.value = false;
  delete document.body.dataset.viewerFullscreen;
  controlsVisible.value = true;
  if (wasNative) {
    document.exitFullscreen?.().catch(() => {});
  }
}

function onFullscreenChange() {
  if (nativeFullscreen && !document.fullscreenElement && fullscreen.value) {
    nativeFullscreen = false;
    fullscreen.value = false;
    delete document.body.dataset.viewerFullscreen;
    controlsVisible.value = true;
  }
}

// —— 横竖屏切换：Android 走原生 DisplayPlugin，其余平台降级到 Web 方向锁 ——
let orientationQuery = null;

function onOrientationChange(event) {
  landscape.value = event.matches;
}

async function applyOrientation(next) {
  try {
    const handled = await setScreenOrientation(next);
    if (handled === true) {
      landscape.value = next;
      return;
    }
  } catch {
    // 浏览器预览或原生桥未就绪时降级到 Web 能力
  }
  const orientation = screen.orientation;
  if (next && orientation?.lock) {
    try {
      await orientation.lock("landscape");
      landscape.value = true;
      return;
    } catch {
      // Android WebView 普遍不支持 screen.orientation.lock
    }
  } else if (!next) {
    orientation?.unlock?.();
    landscape.value = false;
    return;
  }
  showToast(t("viewer.video.orientationUnsupported"));
}

function toggleOrientation() {
  void applyOrientation(!landscape.value);
}

function restoreOrientation() {
  if (landscape.value) {
    void applyOrientation(false);
  }
}

// —— 手势：单击播放/暂停、沉浸下双击切换控件、长按左右快退/快进 ——
let tapTimer = null;
let lastTap = 0;
let holdTimer = null;
let holdInterval = null;
let holding = false;

function clearHold() {
  if (holdTimer) {
    clearTimeout(holdTimer);
    holdTimer = null;
  }
  if (holdInterval) {
    clearInterval(holdInterval);
    holdInterval = null;
  }
}

function onTouchStart(event) {
  if (event.touches.length !== 1 || !videoEl.value) {
    return;
  }
  const side = event.touches[0].clientX < window.innerWidth / 2 ? -1 : 1;
  holding = false;
  holdTimer = setTimeout(() => {
    holding = true;
    hint.value = side < 0 ? t("viewer.video.seekBack") : t("viewer.video.seekForward");
    const jump = () => {
      if (!videoEl.value) {
        return;
      }
      const max = duration.value || videoEl.value.duration || 0;
      const next = videoEl.value.currentTime + side * 3;
      videoEl.value.currentTime = max ? Math.max(0, Math.min(max, next)) : Math.max(0, next);
    };
    jump();
    holdInterval = setInterval(jump, 180);
  }, 450);
}

function onTouchMove() {
  clearHold();
}

function onTouchEnd() {
  clearHold();
  hint.value = "";
  if (holding) {
    holding = false;
    return;
  }

  const now = Date.now();
  if (now - lastTap < 300) {
    if (tapTimer) {
      clearTimeout(tapTimer);
      tapTimer = null;
    }
    lastTap = 0;
    // 与原生一致：沉浸播放下双击仅切换控件显隐
    controlsVisible.value = !controlsVisible.value;
    scheduleHideControls();
    return;
  }
  lastTap = now;
  tapTimer = setTimeout(() => {
    togglePlay();
    lastTap = 0;
    tapTimer = null;
  }, 300);
}

function onKeydown(event) {
  if (event.key === "Escape") {
    event.preventDefault();
    event.stopImmediatePropagation();
    close();
  }
}

function close() {
  restoreOrientation();
  exitImmersive();
  stopPlayback();
  if (!goBack()) {
    goTo(PAGE_KEYS.sync);
  }
}

let lastToken = -1;
// 新打开媒体后置真，待 loadedmetadata 触发一次自动播放
let autoPlay = false;

// 重置播放状态并在 DOM 应用新 src 后重新加载（load 会重新触发 loadedmetadata）
function resetAndLoad() {
  currentTime.value = 0;
  duration.value = 0;
  seekValue.value = 0;
  seeking.value = false;
  nextTick(() => {
    if (videoEl.value && src.value) {
      videoEl.value.load();
    }
  });
}

// src 来自本地快照，失活时其它查看器改写 previewFile 不会触发这里。
watch(src, () => {
  if (!src.value) {
    return;
  }
  resetAndLoad();
});

onActivated(() => {
  void enterImmersive();
  const request = previewRequest();
  // 只有新打开的视频才替换源：图片/文本等查看器同样会递增 token，
  // 只比较 token 会在切回播放器时把非视频地址当成视频加载。
  if (request.kind !== "video" || request.token === lastToken) {
    return;
  }
  lastToken = request.token;
  // 同一文件重新打开时 src 未变、不会触发上面 watch，这里手动重置并重新加载
  const sameSource = sourcePath.value === (request.path || "") && sourceName.value === (request.name || "");
  syncSource(request);
  restoreOrientation();
  showControls();
  autoPlay = true;
  if (sameSource) {
    resetAndLoad();
  }
});

// KeepAlive 缓存的播放器切到后台时必须停播并释放常亮锁，否则返回后仍会在后台播放。
onDeactivated(() => {
  stopPlayback();
  restoreOrientation();
  exitImmersive();
  if (tapTimer) {
    clearTimeout(tapTimer);
    tapTimer = null;
  }
  if (hideTimer) {
    clearTimeout(hideTimer);
    hideTimer = null;
  }
  clearHold();
});

onMounted(() => {
  void enterImmersive();
  window.addEventListener("keydown", onKeydown);
  document.addEventListener("fullscreenchange", onFullscreenChange);
  if (window.matchMedia) {
    orientationQuery = window.matchMedia("(orientation: landscape)");
    landscape.value = orientationQuery.matches;
    orientationQuery.addEventListener?.("change", onOrientationChange);
  }
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKeydown);
  document.removeEventListener("fullscreenchange", onFullscreenChange);
  orientationQuery?.removeEventListener?.("change", onOrientationChange);
  orientationQuery = null;
  restoreOrientation();
  exitImmersive();
  stopPlayback();
  if (tapTimer) {
    clearTimeout(tapTimer);
  }
  if (hideTimer) {
    clearTimeout(hideTimer);
  }
  clearHold();
});
</script>

<template>
  <div ref="pageEl" class="video-page" :class="{ fullscreen }">
    <video
      ref="videoEl"
      class="video"
      :src="src"
      playsinline
      preload="metadata"
      @loadedmetadata="onLoadedMetadata"
      @timeupdate="onTimeUpdate"
      @play="playing = true; requestWakeLock(); showControls()"
      @pause="playing = false; releaseWakeLock(); showControls()"
      @ended="playing = false; controlsVisible = true; releaseWakeLock()"
      @error="showToast($t('viewer.video.error'))"
      @touchstart="onTouchStart"
      @touchmove="onTouchMove"
      @touchend="onTouchEnd"
      @touchcancel="onTouchEnd"
    />

    <div v-if="!src" class="empty">{{ $t("files.preview.noFile") }}</div>

    <div class="top-bar" :class="{ hidden: fullscreen && !controlsVisible }">
      <button type="button" class="bar-btn" :aria-label="$t('common.action.back')" @click="close">
        <ScIcon name="arrow_back" />
      </button>
      <span class="top-title" :title="sourceName">{{ sourceName }}</span>
    </div>

    <button
      v-if="!playing && src"
      type="button"
      class="play-overlay"
      :aria-label="$t('common.action.play')"
      @click="togglePlay"
    >
      <ScIcon name="play_arrow" />
    </button>

    <div v-if="hint" class="hint">{{ hint }}</div>

    <div class="controls-bar" :class="{ hidden: fullscreen && !controlsVisible }">
      <span class="seek-time">{{ formatTime(currentTime) }}</span>
      <ScSlider
        v-model="seekValue"
        class="seek"
        variant="dark"
        :max="duration || 0"
        :step="0.1"
        :disabled="!duration"
        :aria-label="$t('common.action.play')"
        @input="onSeekInput"
        @change="onSeekChange"
      />
      <span class="seek-time">{{ formatTime(duration) }}</span>
      <button
        type="button"
        class="bar-btn"
        :aria-label="playing ? $t('common.action.pause') : $t('common.action.play')"
        @click="togglePlay"
      >
        <ScIcon :name="playing ? 'pause' : 'play_arrow'" />
      </button>
      <button
        type="button"
        class="bar-btn"
        :aria-label="landscape ? $t('viewer.video.toPortrait') : $t('viewer.video.toLandscape')"
        :title="landscape ? $t('viewer.video.toPortrait') : $t('viewer.video.toLandscape')"
        @click="toggleOrientation"
      >
        <ScIcon name="screen_rotation_alt" />
      </button>
    </div>
  </div>
</template>

<style scoped>
.video-page {
  position: relative;
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  overflow: hidden;
  background: #000000;
}

.video-page.fullscreen {
  position: absolute;
  top: 0;
  right: 0;
  bottom: 0;
  left: 0;
  z-index: 90;
}

.video {
  flex: 1;
  width: 100%;
  min-height: 0;
  background: #000000;
  object-fit: contain;
  touch-action: pan-y;
}

.empty {
  position: absolute;
  top: 50%;
  left: 0;
  width: 100%;
  color: #b9c0cc;
  font-size: 14px;
  text-align: center;
  transform: translateY(-50%);
}

.top-bar,
.controls-bar {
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
  padding: calc(var(--inset-top) + 4px) 8px 16px;
  background: linear-gradient(to bottom, rgba(0, 0, 0, 0.6), rgba(0, 0, 0, 0));
}

.top-title {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  color: var(--sc-on-image);
  font-size: 14px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.controls-bar {
  bottom: 0;
  gap: 4px;
  padding: 16px 8px;
  background: linear-gradient(to top, rgba(0, 0, 0, 0.68), rgba(0, 0, 0, 0));
}

.top-bar.hidden,
.controls-bar.hidden {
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

.bar-btn svg {
  width: 24px;
  height: 24px;
}

/* 深色控制条用 dark 皮肤（白滑块 / 主题色填充）；特异性压过组件 width:100% */
.controls-bar .seek {
  flex: 1;
  min-width: 0;
}

.seek-time {
  flex: none;
  min-width: 38px;
  color: #ffffff;
  font-size: var(--sc-font-xs);
  font-variant-numeric: tabular-nums;
  text-align: center;
}

.play-overlay {
  position: absolute;
  top: 50%;
  left: 50%;
  z-index: 3;
  display: flex;
  align-items: center;
  justify-content: center;
  width: 72px;
  height: 72px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: var(--sc-overlay);
  color: var(--sc-on-image);
  transform: translate(-50%, -50%);
}

.play-overlay svg {
  width: 36px;
  height: 36px;
}

.hint {
  position: absolute;
  top: 50%;
  left: 50%;
  z-index: 4;
  padding: 10px 18px;
  border-radius: 20px;
  background: var(--sc-overlay-strong);
  color: var(--sc-on-image);
  font-size: 14px;
  transform: translate(-50%, -50%);
}
</style>
