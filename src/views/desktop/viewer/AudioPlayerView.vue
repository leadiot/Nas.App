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
import MediaView from "@/components/MediaView.vue";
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

function onLoadedMetadata() {
  const el = audioEl.value;
  if (!el) {
    return;
  }
  el.volume = muted.value ? 0 : volume.value;
  duration.value = Number.isFinite(el.duration) ? el.duration : 0;
}

function onTimeUpdate() {
  currentTime.value = audioEl.value?.currentTime || 0;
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
  <MediaView v-if="!playlist.length" kind="audio" />

  <div v-else class="audio-player">
    <div class="ap-top">
      <span class="ap-title">{{ $t("tools.media.audioTitle") }}</span>
      <span class="ap-count">{{ $t("tools.media.audioCount", { count: playlist.length }) }}</span>
      <span class="ap-spacer"></span>
      <button type="button" class="ap-close" :aria-label="$t('common.close')" @click="handleClose">
        <AppIcon name="close" />
      </button>
    </div>

    <div class="ap-list">
      <button
        v-for="(track, at) in playlist"
        :key="`${track.path}-${at}`"
        type="button"
        class="ap-track"
        :class="{ active: at === index }"
        :title="track.name"
        @click="selectTrack(at)"
      >
        <span class="ap-track-index">{{ at + 1 }}</span>
        <span class="ap-track-name">{{ track.name }}</span>
        <AppIcon v-if="at === index" class="ap-track-state" :name="playing ? 'pause' : 'play'" />
      </button>
    </div>

    <div class="ap-bottom">
      <div class="ap-info">
        <span class="ap-art"><AppIcon name="music" /></span>
        <span class="ap-meta">
          <span class="ap-name" :title="title">{{ title }}</span>
          <span class="ap-sub">
            {{ playing ? $t("tools.media.nowPlaying") : $t("tools.media.paused") }}
          </span>
        </span>
      </div>

      <div class="ap-progress">
        <span class="ap-time">{{ formatTime(currentTime) }}</span>
        <input
          class="ap-range"
          type="range"
          min="0"
          :max="duration || 0"
          step="0.1"
          :value="currentTime"
          @input="onSeek"
        />
        <span class="ap-time">{{ formatTime(duration) }}</span>
      </div>

      <div class="ap-controls">
        <button type="button" class="ap-btn" :title="modeLabel" @click="cycleMode">
          <AppIcon :name="modeIcon" />
        </button>
        <button type="button" class="ap-btn" :title="$t('tools.media.prevTrack')" @click="prev">
          <AppIcon name="skip-previous" />
        </button>
        <button
          type="button"
          class="ap-btn ap-btn-main"
          :title="playing ? $t('tools.media.pause') : $t('tools.media.play')"
          @click="togglePlay"
        >
          <AppIcon :name="playing ? 'pause' : 'play'" />
        </button>
        <button type="button" class="ap-btn" :title="$t('tools.media.nextTrack')" @click="next">
          <AppIcon name="skip-next" />
        </button>
        <button
          type="button"
          class="ap-btn"
          :class="{ 'is-fav': isFavorite }"
          :title="isFavorite ? $t('tools.media.unfavorite') : $t('tools.media.favorite')"
          @click="toggleFavorite"
        >
          <AppIcon :name="isFavorite ? 'favorite' : 'favorite-border'" />
        </button>
        <span class="ap-spacer"></span>
        <button type="button" class="ap-btn" :title="$t('tools.media.volume')" @click="toggleMute">
          <AppIcon :name="volumePercent === 0 ? 'volume-off' : 'volume-up'" />
        </button>
        <input
          class="ap-range ap-volume"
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
  min-height: 200px;
  overflow: hidden;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: #1b1c1f;
  color: #fff;
}

.ap-top {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  height: 52px;
  padding: 0 10px 0 16px;
  background: rgba(20, 22, 28, 0.9);
}

.ap-title {
  font-size: 14px;
  font-weight: 600;
}

.ap-count {
  font-size: 12px;
  color: #8d94a1;
}

.ap-spacer {
  flex: 1;
}

.ap-close {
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

.ap-close:hover {
  background: rgba(255, 255, 255, 0.12);
}

.ap-close :deep(svg) {
  width: 18px;
  height: 18px;
}

.ap-list {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 2px;
  min-height: 0;
  padding: 8px;
  overflow-y: auto;
}

.ap-track {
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

.ap-track:hover {
  background: rgba(255, 255, 255, 0.06);
}

.ap-track.active {
  background: rgba(255, 255, 255, 0.1);
  color: #fff;
}

.ap-track-index {
  flex: none;
  width: 22px;
  color: #8d94a1;
  font-size: 12px;
  text-align: right;
}

.ap-track-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ap-track-state {
  flex: none;
  color: var(--accent);
}

.ap-track-state :deep(svg) {
  width: 16px;
  height: 16px;
}

.ap-bottom {
  display: flex;
  flex: none;
  flex-direction: column;
  gap: 8px;
  padding: 10px 16px 12px;
  border-top: 1px solid rgba(255, 255, 255, 0.08);
  background: rgba(20, 22, 28, 0.92);
}

.ap-info {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.ap-art {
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

.ap-art :deep(svg) {
  width: 22px;
  height: 22px;
}

.ap-meta {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.ap-name {
  overflow: hidden;
  font-size: 13px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ap-sub {
  font-size: 12px;
  color: #8d94a1;
}

.ap-progress {
  display: flex;
  align-items: center;
  gap: 8px;
}

.ap-time {
  flex: none;
  width: 40px;
  color: #8d94a1;
  font-size: 11px;
  font-variant-numeric: tabular-nums;
}

.ap-time:last-child {
  text-align: right;
}

.ap-range {
  flex: 1;
  min-width: 0;
  height: 4px;
  accent-color: var(--accent);
  cursor: pointer;
}

.ap-controls {
  display: flex;
  align-items: center;
  gap: 4px;
}

.ap-btn {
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

.ap-btn:hover {
  background: rgba(255, 255, 255, 0.1);
}

.ap-btn.is-fav {
  color: #ef5b76;
}

.ap-btn :deep(svg) {
  width: 18px;
  height: 18px;
}

.ap-btn-main {
  width: 44px;
  height: 44px;
  background: rgba(255, 255, 255, 0.1);
  color: #fff;
}

.ap-btn-main :deep(svg) {
  width: 22px;
  height: 22px;
}

.ap-volume {
  flex: none;
  width: 90px;
}
</style>
