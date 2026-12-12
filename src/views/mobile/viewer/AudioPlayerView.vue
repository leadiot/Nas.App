<!--
 * 移动端音频播放器：对齐 Nas.Android AudioPlayerActivity / AudioPlaybackService 的交互——
 * 封面占位、歌名与艺术家、进度拖动、播放/暂停/上一首/下一首、四种播放模式、
 * 上滑展开播放队列、定时关闭。页面由 KeepAlive 缓存，返回文件列表后继续播放（等价原生后台 Service）。
-->
<script setup>
import { computed, nextTick, onActivated, onBeforeUnmount, ref, watch } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import AppIcon from "@/components/AppIcon.vue";
import { showToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { goBack } from "@/mobileNav";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { previewRequest } from "@/views/common/filePreview";
import { useBackHandler } from "@/composables/useBackHandler";

const PLAY_MODES = [
  { key: "audioPlayer.mode.sequential", icon: "list" },
  { key: "audioPlayer.mode.repeatAll", icon: "repeat" },
  { key: "audioPlayer.mode.repeatOne", icon: "repeat-one" },
  { key: "audioPlayer.mode.shuffle", icon: "shuffle" },
];
const TIMER_OPTIONS = [
  { value: "", key: "audioPlayer.timer.cancel" },
  { value: "current", key: "audioPlayer.timer.finishCurrent" },
  { value: "30", key: "audioPlayer.timer.minutes", count: 30 },
  { value: "60", key: "audioPlayer.timer.minutes", count: 60 },
  { value: "90", key: "audioPlayer.timer.minutes", count: 90 },
];

// 封面底部的装饰性均衡器：不读取音频数据（远端 Df 直链跨域无法做 Web Audio 分析），
// 只按固定参数错峰动画，随播放状态起伏、暂停时收回，视觉上接近实时频谱。
const BARS = Array.from({ length: 18 }, (_, i) => ({
  peak: (0.35 + ((i * 7) % 13) / 20).toFixed(2),
  duration: `${(0.9 + ((i * 5) % 9) / 10).toFixed(1)}s`,
  delay: `${-(i * 0.17).toFixed(2)}s`,
}));

const audioEl = ref(null);
const playing = ref(false);
const currentTime = ref(0);
const duration = ref(0);
const seekValue = ref(0);
const seeking = ref(false);
const playMode = ref(0);
const playlistVisible = ref(false);
const timerMenuOpen = ref(false);
const timerMode = ref(""); // "" 无定时 / current 播完当前 / "30" "60" "90" 分钟
const timerRemaining = ref(0);
const autoPlayNext = ref(true);

// 系统返回键：定时菜单与播放列表先关闭
useBackHandler(timerMenuOpen, () => { timerMenuOpen.value = false; });
useBackHandler(playlistVisible, () => { playlistVisible.value = false; });

// 本地队列快照：KeepAlive 缓存的播放器失活后，全局 previewFile 会被随后打开的
// 图片/文本等查看器改写。若继续直接订阅全局对象，<audio> 会被塞入非音频地址并
// 触发 error，误报「音频播放失败」。因此只在激活时从 previewFile 同步一次。
const queue = ref([]);
const entries = computed(() => queue.value);
const total = computed(() => queue.value.length);
const index = ref(0);
const current = computed(() => queue.value[index.value] ?? null);
const mode = computed(() => PLAY_MODES[playMode.value]);
const timerText = computed(() => {
  if (timerMode.value === "current") {
    return t("audioPlayer.timer.finishCurrent");
  }
  if (timerMode.value) {
    return formatTime(timerRemaining.value);
  }
  return "";
});

function clampedIndex(at) {
  const value = Math.max(0, Number(at) || 0);
  return Math.min(value, Math.max(queue.value.length - 1, 0));
}

// 仅在播放器激活时调用：把全局预览请求复制到本地队列，避免失活后被其它查看器污染。
function syncQueue(request) {
  queue.value = request.entries.length
    ? request.entries.map((item) => ({ ...item }))
    : request.path
      ? [{ path: request.path, name: request.name }]
      : [];
  index.value = clampedIndex(request.index);
}

const src = computed(() => {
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

function formatTime(seconds) {
  const n = Math.max(0, Math.floor(Number(seconds) || 0));
  return `${String(Math.floor(n / 60)).padStart(2, "0")}:${String(n % 60).padStart(2, "0")}`;
}

function resetProgress() {
  currentTime.value = 0;
  duration.value = 0;
  seekValue.value = 0;
  seeking.value = false;
}

async function playAudio(silent = false) {
  if (!audioEl.value || !src.value) {
    return;
  }
  try {
    await audioEl.value.play();
  } catch {
    // 自动播放可能被 WebView 策略拦截，只有用户主动操作才提示
    if (!silent) {
      showToast(t("audioPlayer.error"));
    }
  }
}

function togglePlay() {
  if (!audioEl.value) {
    return;
  }
  if (audioEl.value.paused) {
    playAudio();
  } else {
    audioEl.value.pause();
  }
}

function switchTo(at, autoplay = null) {
  if (!total.value) {
    return;
  }
  const next = (at + total.value) % total.value;
  if (next === index.value) {
    playAudio();
    return;
  }
  autoPlayNext.value = autoplay === null ? playing.value : autoplay;
  index.value = next;
}

function prev() {
  // 原生：播放超过 5 秒时先回到开头，否则切上一首
  if (audioEl.value && audioEl.value.currentTime > 5) {
    audioEl.value.currentTime = 0;
    return;
  }
  switchTo(index.value - 1);
}

function next() {
  switchTo(index.value + 1);
}

function cycleMode() {
  playMode.value = (playMode.value + 1) % PLAY_MODES.length;
  showToast(t(mode.value.key));
}

function onLoadedMetadata() {
  const value = audioEl.value?.duration;
  duration.value = Number.isFinite(value) ? value : 0;
}

function onTimeUpdate() {
  if (seeking.value || !audioEl.value) {
    return;
  }
  currentTime.value = audioEl.value.currentTime;
  seekValue.value = currentTime.value;
}

function onSeekInput() {
  seeking.value = true;
  currentTime.value = seekValue.value;
}

function onSeekChange() {
  seeking.value = false;
  if (audioEl.value && duration.value) {
    audioEl.value.currentTime = seekValue.value;
  }
}

function onEnded() {
  if (timerMode.value === "current") {
    clearTimer();
    autoPlayNext.value = false;
    return;
  }
  if (playMode.value === 2) {
    audioEl.value.currentTime = 0;
    playAudio(true);
    return;
  }
  if (playMode.value === 3 && total.value > 1) {
    let at = index.value;
    while (at === index.value) {
      at = Math.floor(Math.random() * total.value);
    }
    switchTo(at, true);
    return;
  }
  if (index.value < total.value - 1) {
    switchTo(index.value + 1, true);
  } else if (playMode.value === 1) {
    switchTo(0, true);
  } else {
    autoPlayNext.value = false;
    playing.value = false;
  }
}

// —— 定时关闭 ——
let timerId = null;

function clearTimer() {
  if (timerId) {
    clearInterval(timerId);
    timerId = null;
  }
  timerMode.value = "";
  timerRemaining.value = 0;
}

function setTimer(value) {
  clearTimer();
  timerMenuOpen.value = false;
  if (!value) {
    return;
  }
  timerMode.value = value;
  if (value === "current") {
    return;
  }
  timerRemaining.value = Number(value) * 60;
  timerId = setInterval(() => {
    timerRemaining.value -= 1;
    if (timerRemaining.value <= 0) {
      clearTimer();
      audioEl.value?.pause();
      showToast(t("audioPlayer.timerDone"));
    }
  }, 1000);
}

function timerLabel(option) {
  return option.count ? t(option.key, { count: option.count }) : t(option.key);
}

// —— 播放列表 ——
let panelTouchY = 0;

function onPanelTouchStart(event) {
  panelTouchY = event.touches[0].clientY;
}

function onPanelTouchEnd(event) {
  const delta = event.changedTouches[0].clientY - panelTouchY;
  if (delta < -70) {
    playlistVisible.value = true;
  } else if (delta > 70) {
    playlistVisible.value = false;
  }
}

function removeAt(at) {
  if (!queue.value.length) {
    return;
  }
  const wasPlaying = !audioEl.value?.paused;
  queue.value.splice(at, 1);
  if (!queue.value.length) {
    audioEl.value?.pause();
    return;
  }
  if (at === index.value) {
    index.value = Math.min(at, queue.value.length - 1);
    autoPlayNext.value = wasPlaying;
  } else if (at < index.value) {
    index.value -= 1;
  }
}

function close() {
  if (!goBack()) {
    goTo(PAGE_KEYS.sync);
  }
}

// 不再 watch 全局 token：KeepAlive 失活时该 watcher 仍会触发，打开图片等查看器
// 改写 token 会让已缓存的播放器误加载非音频地址并报错。改为激活时按请求快照判断。
let lastToken = -1;

// src 只来自本地队列，失活期间其它查看器改写 previewFile 不会触发这里。
// 后台播放切歌（onEnded → switchTo）也会走到这里，因此不能用 active 守卫跳过，
// 否则返回列表后队列无法继续播放。autoPlayNext 决定加载后是否自动播放。
watch(src, async () => {
  if (!src.value) {
    return;
  }
  resetProgress();
  await nextTick();
  audioEl.value?.load();
  if (autoPlayNext.value) {
    autoPlayNext.value = false;
    playAudio(true);
  }
});

onActivated(() => {
  const request = previewRequest();
  // 只有新打开的音频才替换队列：其它查看器同样会递增 token，只比较 token
  // 会在切回播放器时把图片/文本地址当成音频加载。
  if (request.kind !== "audio" || request.token === lastToken) {
    return;
  }
  lastToken = request.token;
  syncQueue(request);
  playlistVisible.value = false;
  autoPlayNext.value = true;
});

onBeforeUnmount(clearTimer);
</script>

<template>
  <div class="audio-viewer">
    <audio ref="audioEl" :src="src" preload="metadata" @loadedmetadata="onLoadedMetadata" @timeupdate="onTimeUpdate"
      @play="playing = true" @pause="playing = false" @ended="onEnded" @error="showToast($t('audioPlayer.error'))" />

    <header class="top-bar">
      <button type="button" class="bar-btn" :aria-label="$t('common.back')" @click="close">
        <AppIcon name="arrow-back" />
      </button>
      <span class="top-title">{{ $t("audioPlayer.title") }}</span>
      <span v-if="timerText" class="timer-left">{{ $t("audioPlayer.timer.active", { time: timerText }) }}</span>
      <div class="timer-wrap">
        <button type="button" class="bar-btn" :aria-label="$t('audioPlayer.timer')"
          @click="timerMenuOpen = !timerMenuOpen">
          <AppIcon name="timer" />
        </button>
        <div v-if="timerMenuOpen" class="timer-menu">
          <button v-for="option in TIMER_OPTIONS" :key="option.value || 'off'" type="button"
            :class="{ active: timerMode === option.value }" @click="setTimer(option.value)">
            {{ timerLabel(option) }}
          </button>
        </div>
      </div>
    </header>

    <div class="player-panel" :class="{ 'list-open': playlistVisible }" @touchstart="onPanelTouchStart"
      @touchend="onPanelTouchEnd">
      <div class="album-art">
        <AppIcon name="music" />
        <div class="equalizer" :class="{ active: playing }" aria-hidden="true">
          <span v-for="(bar, i) in BARS" :key="i"
            :style="{ '--peak': bar.peak, '--dur': bar.duration, '--delay': bar.delay }" />
        </div>
      </div>
      <p class="song-title" :title="current?.name || ''">{{ current?.name || "" }}</p>
      <p class="song-artist">{{ $t("audioPlayer.unknownArtist") }}</p>

      <div class="seek-row">
        <span class="seek-time">{{ formatTime(currentTime) }}</span>
        <input v-model.number="seekValue" class="seek" type="range" min="0" :max="duration || 0" step="1"
          :disabled="!duration" :aria-label="$t('videoPlayer.play')" @input="onSeekInput" @change="onSeekChange" />
        <span class="seek-time">{{ formatTime(duration) }}</span>
      </div>

      <div class="controls">
        <button type="button" class="bar-btn" :aria-label="$t(mode.key)" @click="cycleMode">
          <AppIcon :name="mode.icon" />
        </button>
        <button type="button" class="bar-btn" :aria-label="$t('imageViewer.prev')" @click="prev">
          <AppIcon name="skip-previous" />
        </button>
        <button type="button" class="play-btn" :aria-label="playing ? $t('videoPlayer.pause') : $t('videoPlayer.play')"
          @click="togglePlay">
          <AppIcon :name="playing ? 'pause' : 'play'" />
        </button>
        <button type="button" class="bar-btn" :aria-label="$t('imageViewer.next')" @click="next">
          <AppIcon name="skip-next" />
        </button>
        <button type="button" class="bar-btn" :aria-label="$t('audioPlayer.playlist')"
          @click="playlistVisible = !playlistVisible">
          <AppIcon name="favorite-border" />
        </button>
      </div>
      <p v-if="total > 1" class="queue-hint">
        {{ $t("audioPlayer.playing", { index: index + 1, count: total }) }}
      </p>
    </div>

    <div v-if="playlistVisible" class="playlist">
      <div class="playlist-head">
        <span>{{ $t("audioPlayer.playlist") }}（{{ total }}）</span>
        <button type="button" class="bar-btn small" @click="playlistVisible = false">
          <AppIcon name="close" />
        </button>
      </div>
      <div class="playlist-body">
        <p v-if="!total" class="playlist-empty">{{ $t("audioPlayer.playlistEmpty") }}</p>
        <div v-for="(item, at) in entries" :key="item.path" class="song-row" :class="{ active: at === index }"
          @click="switchTo(at, true)">
          <span class="song-index">{{ at + 1 }}</span>
          <span class="song-name">{{ item.name }}</span>
          <button type="button" class="song-remove" :aria-label="$t('audioPlayer.removeFromList')"
            @click.stop="removeAt(at)">
            <AppIcon name="close" />
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.audio-viewer {
  display: flex;
  flex-direction: column;
  box-sizing: border-box;
  height: 100%;
  min-height: 0;
  background: var(--bg);
  color: var(--text);
}

.top-bar {
  display: flex;
  flex: none;
  align-items: center;
  gap: 4px;
  height: calc(48px + var(--inset-top));
  padding: var(--inset-top) 8px 0;
  background: var(--brand);
}

.top-title {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  color: #ffffff;
  font-size: 15px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.timer-left {
  flex: none;
  color: #ffffff;
  font-size: 12px;
  opacity: 0.9;
}

.timer-wrap {
  position: relative;
  flex: none;
}

.timer-menu {
  position: absolute;
  top: 44px;
  right: 0;
  z-index: 5;
  min-width: 150px;
  padding: 4px;
  border-radius: 8px;
  background: var(--panel);
  box-shadow: 0 6px 20px rgba(0, 0, 0, 0.24);
}

.timer-menu button {
  display: block;
  width: 100%;
  padding: 10px 12px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--text);
  font-size: 14px;
  text-align: left;
}

.timer-menu button.active {
  background: var(--brand-soft);
  color: var(--brand);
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
  color: inherit;
}

.top-bar .bar-btn {
  color: #ffffff;
}

.bar-btn.small {
  width: 36px;
  height: 36px;
}

.bar-btn.small svg {
  width: 18px;
  height: 18px;
}

.bar-btn svg {
  width: 24px;
  height: 24px;
}

.player-panel {
  display: flex;
  flex: 1;
  flex-direction: column;
  align-items: center;
  min-height: 0;
  padding: 24px 20px 12px;
  overflow-y: auto;
}

.player-panel.list-open {
  flex: none;
  padding-top: 12px;
}

.album-art {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  width: 180px;
  height: 180px;
  margin-bottom: 20px;
  overflow: hidden;
  border-radius: 16px;
  background: linear-gradient(135deg, var(--brand), var(--brand-soft));
  color: #ffffff;
  box-shadow: 0 10px 28px rgba(26, 104, 184, 0.24);
}

.list-open .album-art {
  display: none;
}

.album-art svg {
  width: 84px;
  height: 84px;
}

.equalizer {
  position: absolute;
  right: 18px;
  bottom: 16px;
  left: 18px;
  display: flex;
  align-items: flex-end;
  gap: 3px;
  height: 34px;
  pointer-events: none;
}

.equalizer span {
  flex: 1;
  height: 100%;
  border-radius: 2px;
  background: rgba(255, 255, 255, 0.85);
  transform: scaleY(0.12);
  transform-origin: bottom;
  transition: transform 0.3s ease;
}

.equalizer.active span {
  animation: eq-bounce var(--dur) ease-in-out var(--delay) infinite alternate;
}

@keyframes eq-bounce {
  from {
    transform: scaleY(0.12);
  }
  to {
    transform: scaleY(var(--peak));
  }
}

@media (prefers-reduced-motion: reduce) {
  .equalizer.active span {
    animation: none;
    transform: scaleY(0.35);
  }
}

.song-title {
  margin: 0;
  max-width: 100%;
  overflow: hidden;
  font-size: 20px;
  font-weight: 600;
  text-align: center;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.song-artist {
  margin: 6px 0 20px;
  color: var(--text-soft);
  font-size: 14px;
}

.seek-row {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  max-width: 460px;
}

.seek-time {
  flex: none;
  min-width: 38px;
  color: var(--text-soft);
  font-family: ui-monospace, monospace;
  font-size: 12px;
  text-align: center;
}

.seek {
  flex: 1;
  min-width: 0;
  height: 20px;
  margin: 0;
  accent-color: var(--brand);
}

.controls {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 4px;
  width: 100%;
  max-width: 460px;
  margin-top: 16px;
}

.mode-btn {
  display: flex;
  flex: none;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  width: 56px;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--text-soft);
}

.mode-icon {
  position: relative;
  display: inline-flex;
}

.mode-icon svg {
  width: 20px;
  height: 20px;
}

.mode-icon small {
  position: absolute;
  right: -5px;
  bottom: -4px;
  font-size: 10px;
}

.play-btn {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 56px;
  height: 56px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: var(--brand);
  color: #ffffff;
  box-shadow: 0 6px 16px rgba(26, 104, 184, 0.32);
}

.play-btn svg {
  width: 28px;
  height: 28px;
}

.queue-hint {
  margin: 12px 0 0;
  color: var(--muted);
  font-size: 12px;
}

.playlist {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
  border-top: 1px solid var(--border);
  background: var(--panel);
}

.playlist-head {
  display: flex;
  flex: none;
  align-items: center;
  justify-content: space-between;
  padding: 8px 12px;
  border-bottom: 1px solid var(--border);
  font-size: 14px;
  font-weight: 600;
}

.playlist-body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
}

.playlist-empty {
  padding: 24px;
  color: var(--muted);
  font-size: 14px;
  text-align: center;
}

.song-row {
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: 48px;
  padding: 8px 12px;
  border-bottom: 1px solid var(--border);
}

.song-row.active {
  background: var(--brand-soft);
  color: var(--brand);
}

.song-index {
  flex: none;
  width: 24px;
  color: var(--muted);
  font-size: 12px;
  text-align: center;
}

.song-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  font-size: 14px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.song-remove {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 32px;
  height: 32px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: var(--muted);
}

.song-remove svg {
  width: 16px;
  height: 16px;
}
</style>
