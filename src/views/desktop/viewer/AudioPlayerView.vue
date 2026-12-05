/**
 * 音频播放器（歌单式）
 * 传入 tracks 播放整张歌单；传入 src 作为单曲播放器；
 * 作为页面打开（搜索结果/最近更新）时从全局预览请求取同目录音频列表。
 *
 * 布局：顶部（歌单名称 / 歌曲数量 + 关闭）、中部（歌曲列表）、
 * 底部（当前播放信息 + 进度 + 播放模式 / 上一首 / 播放暂停 / 下一首 / 收藏 / 音量）。
 */
<script setup>
import { computed, nextTick, ref, watch } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import AppIcon from "@/components/AppIcon.vue";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { previewFile } from "@/views/common/filePreview";
import { activeTab, closeTab } from "@/tabs";
import { t } from "@/i18n";
import { toastSuccess } from "@/composables/useToast";

const props = defineProps({
  // 音频地址：本地路径或 http/data/blob/file URL（单曲模式）
  src: {
    type: String,
    default: "",
  },
  name: {
    type: String,
    default: "",
  },
  // 歌单：{ name, path } 或 { name, src }；path 为原始地址（本地路径或远端 URL）
  tracks: {
    type: Array,
    default: () => [],
  },
  // 默认播放的歌单序号
  defaultIndex: {
    type: Number,
    default: 0,
  },
});

const emit = defineEmits(["close"]);

const EXTERNAL = /^(https?:|data:|blob:|file:)/i;
const MODES = ["order", "repeat-one", "shuffle"];
const FAVORITES_KEY = "nas.audioFavorites";

function baseName(path) {
  return String(path || "").split(/[\\/]/).pop() || String(path || "");
}

// 本地路径需经 convertFileSrc 才能被 WebView 播放，外部地址直接使用。
function toPlayable(path) {
  const value = String(path || "");
  if (!value || EXTERNAL.test(value)) {
    return value;
  }
  try {
    return convertFileSrc(value);
  } catch {
    return value;
  }
}

// 页签页面模式：从全局预览请求取同目录音频列表。
const pageTracks = computed(() => {
  if (previewFile.kind !== "audio") {
    return [];
  }
  if (previewFile.entries.length) {
    return previewFile.entries.map((item) => ({ name: item.name, path: item.path }));
  }
  return previewFile.path ? [{ name: previewFile.name, path: previewFile.path }] : [];
});

const playlist = computed(() => {
  const raw = props.tracks.length
    ? props.tracks
    : props.src
      ? [{ name: props.name, path: props.src }]
      : pageTracks.value;
  return raw
    .map((item) => {
      const path = item?.path || item?.src || "";
      return { name: item?.name || baseName(path), path, src: toPlayable(path) };
    })
    .filter((item) => item.src);
});

const audioEl = ref(null);
const index = ref(0);
const playing = ref(false);
const currentTime = ref(0);
const duration = ref(0);
// 已播放百分比：直接由音频元素计算，避免 duration 未知时进度恒为 0
const progressPercent = ref(0);
const volume = ref(0.8);
const muted = ref(false);
const mode = ref("order");

const current = computed(() => playlist.value[index.value] || null);
const currentSrc = computed(() => current.value?.src || "");
const title = computed(() => current.value?.name || props.name || "");

const modeIcon = computed(
  () => ({ order: "repeat", "repeat-one": "repeat-one", shuffle: "shuffle" })[mode.value],
);
const modeLabel = computed(
  () =>
    ({
      order: t("tools.media.playModeOrder"),
      "repeat-one": t("tools.media.playModeRepeatOne"),
      shuffle: t("tools.media.playModeShuffle"),
    })[mode.value],
);

// 收藏为本地能力（无后端），按歌曲地址持久化到 localStorage。
function loadFavorites() {
  try {
    const raw = localStorage.getItem(FAVORITES_KEY);
    const list = raw ? JSON.parse(raw) : [];
    return new Set(Array.isArray(list) ? list : []);
  } catch {
    return new Set();
  }
}

const favorites = ref(loadFavorites());

function trackKey(track) {
  return track?.path || track?.name || "";
}

const isFavorite = computed(() => Boolean(current.value && favorites.value.has(trackKey(current.value))));

const volumePercent = computed(() => Math.round((muted.value ? 0 : volume.value) * 100));

// 已播放部分用主题色填充，剩余部分保持浅灰轨道。
// 渐变通过 CSS 变量挂到轨道伪元素上，保证轨道高度与滑块完整显示。
const progressStyle = computed(() => {
  const percent = progressPercent.value;
  return {
    "--range-bg": `linear-gradient(to right, var(--accent) ${percent}%, rgba(255, 255, 255, 0.2) ${percent}%)`,
  };
});

watch(
  () => [playlist.value.length, props.defaultIndex],
  () => {
    const total = playlist.value.length;
    index.value = total ? Math.min(total - 1, Math.max(0, props.defaultIndex)) : 0;
  },
  { immediate: true },
);

watch(currentSrc, async () => {
  currentTime.value = 0;
  duration.value = 0;
  progressPercent.value = 0;
  await nextTick();
  const el = audioEl.value;
  if (!el) {
    return;
  }
  el.volume = muted.value ? 0 : volume.value;
  try {
    await el.play();
  } catch {
    // 自动播放被拦截或源不可用时忽略，等待用户手动播放
  }
});

function formatTime(seconds) {
  const total = Math.max(0, Math.floor(Number(seconds) || 0));
  const minute = Math.floor(total / 60);
  return `${String(minute).padStart(2, "0")}:${String(total % 60).padStart(2, "0")}`;
}

function selectTrack(at) {
  if (at === index.value) {
    togglePlay();
    return;
  }
  index.value = at;
}

function togglePlay() {
  const el = audioEl.value;
  if (!el) {
    return;
  }
  if (el.paused) {
    el.play().catch(() => {});
  } else {
    el.pause();
  }
}

function cycle(delta) {
  const total = playlist.value.length;
  if (!total) {
    return;
  }
  if (mode.value === "shuffle" && total > 1) {
    let next = index.value;
    while (next === index.value) {
      next = Math.floor(Math.random() * total);
    }
    index.value = next;
    return;
  }
  index.value = (index.value + delta + total) % total;
}

function prev() {
  const el = audioEl.value;
  // 播放超过 3 秒时按「重播当前曲」处理，符合常见播放器习惯
  if (el && el.currentTime > 3) {
    el.currentTime = 0;
    return;
  }
  cycle(-1);
}

function next() {
  cycle(1);
}

function handleEnd() {
  if (mode.value === "repeat-one") {
    const el = audioEl.value;
    if (el) {
      el.currentTime = 0;
      el.play().catch(() => {});
    }
    return;
  }
  // 顺序播放到最后一首后停止
  if (mode.value === "order" && index.value >= playlist.value.length - 1) {
    playing.value = false;
    return;
  }
  cycle(1);
}

function cycleMode() {
  mode.value = MODES[(MODES.indexOf(mode.value) + 1) % MODES.length];
}

function toggleFavorite() {
  const track = current.value;
  if (!track) {
    return;
  }
  const key = trackKey(track);
  const next = new Set(favorites.value);
  const added = !next.has(key);
  if (added) {
    next.add(key);
  } else {
    next.delete(key);
  }
  favorites.value = next;
  try {
    localStorage.setItem(FAVORITES_KEY, JSON.stringify([...next]));
  } catch {
    // 存储不可用时仅当前会话生效
  }
  toastSuccess(added ? t("tools.media.favorited") : t("tools.media.unfavorited"));
}

function onSeek(event) {
  const el = audioEl.value;
  const value = Number(event.target.value) || 0;
  if (el) {
    el.currentTime = value;
  }
  currentTime.value = value;
  progressPercent.value = duration.value > 0 ? Math.min(100, (value / duration.value) * 100) : 0;
}

function onVolumeInput(event) {
  const value = Math.min(1, Math.max(0, Number(event.target.value) / 100 || 0));
  volume.value = value;
  muted.value = value === 0;
  const el = audioEl.value;
  if (el) {
    el.volume = value;
  }
}

function toggleMute() {
  const el = audioEl.value;
  muted.value = !muted.value;
  if (el) {
    el.volume = muted.value ? 0 : volume.value;
  }
}

// 时长可能为 NaN/Infinity（如远端流式音频），此时退化为已缓冲末端，保证进度可见
function trackTotal(el) {
  if (!el) {
    return 0;
  }
  if (Number.isFinite(el.duration) && el.duration > 0) {
    return el.duration;
  }
  try {
    if (Number.isFinite(el.seekable?.length) && el.seekable.length) {
      const end = el.seekable.end(el.seekable.length - 1);
      if (Number.isFinite(end) && end > 0) {
        return end;
      }
    }
  } catch {
    // seekable 不可用时忽略
  }
  try {
    if (el.buffered?.length) {
      const end = el.buffered.end(el.buffered.length - 1);
      if (Number.isFinite(end) && end > 0) {
        return end;
      }
    }
  } catch {
    // buffered 不可用时忽略
  }
  return 0;
}

function onLoadedMetadata() {
  const el = audioEl.value;
  if (!el) {
    return;
  }
  el.volume = muted.value ? 0 : volume.value;
  const total = trackTotal(el);
  if (total > 0) {
    duration.value = total;
  }
}

function onDurationChange() {
  const total = trackTotal(audioEl.value);
  if (total > 0) {
    duration.value = total;
  }
}

function onTimeUpdate() {
  const el = audioEl.value;
  if (!el) {
    return;
  }
  currentTime.value = el.currentTime || 0;
  const total = trackTotal(el);
  if (total > 0) {
    duration.value = total;
    progressPercent.value = Math.min(100, (currentTime.value / total) * 100);
  }
}

function handleClose() {
  if (props.src || props.tracks.length) {
    emit("close");
    return;
  }
  // 页签页面模式：关闭当前活动页签
  if (activeTab.value) {
    closeTab(activeTab.value.id);
  }
}
</script>

<template>
  <div v-if="!playlist.length" class="viewer-empty-page">
    <p>{{ $t("files.preview.noFile") }}</p>
    <button type="button" class="btn" @click="goTo(PAGE_KEYS.folders)">{{ $t("menu.folders") }}</button>
  </div>

  <div v-else class="audio-player">
    <div class="au-top">
      <span class="au-title">{{ $t("tools.media.audioTitle") }}</span>
      <span class="au-count">{{ $t("tools.media.audioCount", { count: playlist.length }) }}</span>
      <span class="au-spacer"></span>
      <button type="button" class="au-close" :aria-label="$t('common.close')" @click="handleClose">
        <AppIcon name="close" />
      </button>
    </div>

    <div class="au-list">
      <button
        v-for="(track, at) in playlist"
        :key="`${track.path}-${at}`"
        type="button"
        class="au-track"
        :class="{ active: at === index }"
        :title="track.name"
        @click="selectTrack(at)"
      >
        <span class="au-track-index">{{ at + 1 }}</span>
        <span class="au-track-name">{{ track.name }}</span>
        <AppIcon v-if="at === index" class="au-track-state" :name="playing ? 'pause' : 'play'" />
      </button>
    </div>

    <div class="au-bottom">
      <div class="au-info">
        <span class="au-art"><AppIcon name="music" /></span>
        <span class="au-meta">
          <span class="au-name" :title="title">{{ title }}</span>
          <span class="au-sub">
            {{ playing ? $t("tools.media.nowPlaying") : $t("tools.media.paused") }}
          </span>
        </span>
      </div>

      <div class="au-progress">
        <span class="au-time">{{ formatTime(currentTime) }}</span>
        <input
          class="au-range"
          type="range"
          min="0"
          :max="duration || 0"
          step="0.1"
          :value="currentTime"
          :style="progressStyle"
          @input="onSeek"
        />
        <span class="au-time">{{ formatTime(duration) }}</span>
      </div>

      <div class="au-controls">
        <button type="button" class="au-btn" :title="modeLabel" @click="cycleMode">
          <AppIcon :name="modeIcon" />
        </button>
        <button type="button" class="au-btn" :title="$t('tools.media.prevTrack')" @click="prev">
          <AppIcon name="skip-previous" />
        </button>
        <button
          type="button"
          class="au-btn au-btn-main"
          :title="playing ? $t('tools.media.pause') : $t('tools.media.play')"
          @click="togglePlay"
        >
          <AppIcon :name="playing ? 'pause' : 'play'" />
        </button>
        <button type="button" class="au-btn" :title="$t('tools.media.nextTrack')" @click="next">
          <AppIcon name="skip-next" />
        </button>
        <button
          type="button"
          class="au-btn"
          :class="{ 'is-fav': isFavorite }"
          :title="isFavorite ? $t('tools.media.unfavorite') : $t('tools.media.favorite')"
          @click="toggleFavorite"
        >
          <AppIcon :name="isFavorite ? 'favorite' : 'favorite-border'" />
        </button>
        <span class="au-spacer"></span>
        <button type="button" class="au-btn" :title="$t('tools.media.volume')" @click="toggleMute">
          <AppIcon :name="volumePercent === 0 ? 'volume-off' : 'volume-up'" />
        </button>
        <input
          class="au-range au-volume"
          type="range"
          min="0"
          max="100"
          step="1"
          :value="volumePercent"
          @input="onVolumeInput"
        />
      </div>

      <audio
        ref="audioEl"
        :src="currentSrc"
        preload="metadata"
        autoplay
        @loadedmetadata="onLoadedMetadata"
        @durationchange="onDurationChange"
        @timeupdate="onTimeUpdate"
        @play="playing = true"
        @pause="playing = false"
        @ended="handleEnd"
      ></audio>
    </div>
  </div>
</template>

<style scoped>
.audio-player {
  display: flex;
  flex: 1;
  flex-direction: column;
  /* 固定宽度并水平居中；窄屏（含移动端同组件复用）由 max-width 兜底 */
  width: 420px;
  max-width: 100%;
  margin: 0 auto;
  min-height: 200px;
  overflow: hidden;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: #1b1c1f;
  color: #fff;
}

.au-top {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  height: 52px;
  padding: 0 10px 0 16px;
  background: rgba(20, 22, 28, 0.9);
}

.au-title {
  font-size: 14px;
  font-weight: 600;
}

.au-count {
  font-size: 12px;
  color: #8d94a1;
}

.au-spacer {
  flex: 1;
}

.au-close {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 32px;
  height: 32px;
  border: none;
  border-radius: 50%;
  background: transparent;
  color: #e6e9ef;
  cursor: pointer;
}

.au-close:hover {
  background: rgba(255, 255, 255, 0.12);
}

.au-close :deep(svg) {
  width: 18px;
  height: 18px;
}

.au-list {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 2px;
  min-height: 0;
  padding: 8px;
  overflow-y: auto;
}

.au-track {
  display: flex;
  flex: none;
  align-items: center;
  gap: 10px;
  padding: 9px 10px;
  border: none;
  border-radius: 6px;
  background: transparent;
  color: #d7dbe3;
  font-size: 13px;
  text-align: left;
  cursor: pointer;
}

.au-track:hover {
  background: rgba(255, 255, 255, 0.06);
}

.au-track.active {
  background: rgba(255, 255, 255, 0.1);
  color: #fff;
}

.au-track-index {
  flex: none;
  width: 22px;
  color: #8d94a1;
  font-size: 12px;
  text-align: right;
}

.au-track-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* AppIcon 的 class 会合并到 svg 根节点，这里直接约束根节点尺寸（:deep(svg) 不会命中自身） */
.au-track-state {
  flex: none;
  width: 16px;
  height: 16px;
  color: var(--accent);
}

.au-bottom {
  display: flex;
  flex: none;
  flex-direction: column;
  gap: 8px;
  padding: 10px 16px 12px;
  border-top: 1px solid rgba(255, 255, 255, 0.08);
  background: rgba(20, 22, 28, 0.92);
}

.au-info {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.au-art {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  border-radius: 8px;
  background: rgba(255, 255, 255, 0.06);
  color: #8d94a1;
}

.au-art :deep(svg) {
  width: 22px;
  height: 22px;
}

.au-meta {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.au-name {
  overflow: hidden;
  font-size: 13px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.au-sub {
  font-size: 12px;
  color: #8d94a1;
}

.au-progress {
  display: grid;
  grid-template-columns: 44px minmax(0, 1fr) 44px;
  align-items: center;
  gap: 8px;
  /* 深色底：避免与亮色时间文字同色导致文字看不清 */
  background: #14161b;
  border-radius: 4px;
}

/* 两端时间保持亮色，依靠深色背景提供对比 */
.au-time {
  color: #e6e9ef;
  font-size: 12px;
  font-weight: 500;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
  background: transparent;
}

.au-time:last-child {
  text-align: right;
}

/* 进度 / 音量滑杆：细轨道 + 圆形滑块，避免各 WebView 原生样式差异 */
.au-range {
  width: 100%;
  min-width: 0;
  /* 输入框本身留足高度，保证轨道与滑块完整显示 */
  height: 16px;
  margin: 0;
  background: transparent;
  appearance: none;
  -webkit-appearance: none;
  cursor: pointer;
}

/* 轨道承载「已播放进度」渐变，见 progressStyle 的 --range-bg */
.au-range::-webkit-slider-runnable-track {
  height: 6px;
  border: none;
  border-radius: 3px;
  background: var(--range-bg, rgba(255, 255, 255, 0.2));
}

.au-range::-webkit-slider-thumb {
  width: 12px;
  height: 12px;
  margin-top: -3px;
  border: none;
  border-radius: 50%;
  background: #fff;
  -webkit-appearance: none;
  appearance: none;
}

.au-range::-moz-range-track {
  height: 6px;
  border: none;
  border-radius: 3px;
  background: var(--range-bg, rgba(255, 255, 255, 0.2));
}

.au-range::-moz-range-thumb {
  width: 12px;
  height: 12px;
  border: none;
  border-radius: 50%;
  background: #fff;
}

.au-controls {
  display: flex;
  align-items: center;
  gap: 4px;
}

.au-btn {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 34px;
  height: 34px;
  border: none;
  border-radius: 50%;
  background: transparent;
  color: #d7dbe3;
  cursor: pointer;
}

.au-btn:hover {
  background: rgba(255, 255, 255, 0.1);
}

.au-btn.is-fav {
  color: #ef5b76;
}

.au-btn :deep(svg) {
  width: 18px;
  height: 18px;
}

.au-btn-main {
  width: 44px;
  height: 44px;
  background: rgba(255, 255, 255, 0.1);
  color: #fff;
}

.au-btn-main :deep(svg) {
  width: 22px;
  height: 22px;
}

.au-volume {
  flex: none;
  width: 90px;
}
</style>
