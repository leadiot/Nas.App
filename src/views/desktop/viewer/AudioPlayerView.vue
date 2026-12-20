/**
 * 音频播放器（歌单式）
 * 传入 tracks 播放整张歌单；传入 src 作为单曲播放器；
 * 作为页面打开（搜索结果/最近更新）时从全局预览请求取同目录音频列表。
 *
 * 布局：顶部（歌单名称 / 歌曲数量 + 关闭）、中部（歌曲列表）、
 * 底部（当前播放信息 + 进度 + 播放模式 / 上一首 / 播放暂停 / 下一首 / 收藏 / 音量）。
 */
<script setup>
import ScButton from "@/components/ScButton.vue";
import { computed, nextTick, ref, watch } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import ScDialog from "@/components/ScDialog.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScSlider from "@/components/ScSlider.vue";
import { localDelete, remoteDelete, trashClear } from "@/api";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { previewFile } from "@/views/common/filePreview";
import { activeTab, closeTab } from "@/tabs";
import { t } from "@/i18n";
import { toastError, toastSuccess } from "@/composables/useToast";
import { errorText } from "@/utils/format";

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
  // 回收站等场景只移除播放列表，不提供源文件删除
  deletable: {
    type: Boolean,
    default: true,
  },
});

const emit = defineEmits(["close", "delete"]);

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
  const entries = previewFile.entries.length
    ? previewFile.entries
    : previewFile.path
      ? [previewFile]
      : [];
  return entries.map((item) => {
    const local = item.local !== undefined ? Boolean(item.local) : !previewFile.resId;
    return {
      name: item.name,
      path: item.path,
      resId: local ? "" : String(item.resId ?? previewFile.resId ?? ""),
      local,
      deletePath: local ? String(item.realPath || item.path || previewFile.path || "") : "",
    };
  });
});

// 移除只作用于当前播放器实例，不回写 props / 全局预览列表。
const removedKeys = ref(new Set());

const allTracks = computed(() => {
  const raw = props.tracks.length
    ? props.tracks
    : props.src
      ? [{ name: props.name, path: props.src }]
      : pageTracks.value;
  return raw
    .map((item) => {
      const path = item?.path || item?.src || "";
      const resId = String(item?.resId || "");
      const local = item?.local !== undefined ? Boolean(item.local) : !resId && !EXTERNAL.test(path);
      return {
        name: item?.name || baseName(path),
        path,
        src: toPlayable(path),
        resId,
        local,
        deletePath: String(item?.deletePath || (local ? path : "")),
      };
    })
    .filter((item) => item.src);
});

const playlist = computed(() =>
  allTracks.value.filter((item) => !removedKeys.value.has(trackKey(item))),
);

const audioEl = ref(null);
const index = ref(0);
const playing = ref(false);
const currentTime = ref(0);
const duration = ref(0);
const volume = ref(0.8);
const muted = ref(false);
const mode = ref("order");
const deleteOpen = ref(false);
const deleting = ref(false);

const current = computed(() => playlist.value[index.value] || null);
const currentSrc = computed(() => current.value?.src || "");
const title = computed(() => current.value?.name || props.name || "");

const modeIcon = computed(
  () => ({ order: "repeat", "repeat-one": "repeat-one", shuffle: "shuffle" })[mode.value],
);
const modeLabel = computed(
  () =>
    ({
      order: t("viewer.playModeOrder"),
      "repeat-one": t("viewer.playModeRepeatOne"),
      shuffle: t("viewer.playModeShuffle"),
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

const canDeleteCurrent = computed(
  () =>
    props.deletable &&
    Boolean(current.value && (current.value.resId || current.value.deletePath)),
);

const volumePercent = computed(() => Math.round((muted.value ? 0 : volume.value) * 100));

watch(
  () => [allTracks.value.length, props.defaultIndex],
  () => {
    const total = allTracks.value.length;
    index.value = total ? Math.min(total - 1, Math.max(0, props.defaultIndex)) : 0;
  },
  { immediate: true },
);

// 移除曲目后保持当前位置：原本的下一首顶上来；删到末尾才回退到新末位。
watch(
  () => playlist.value.length,
  (total) => {
    if (index.value >= total) {
      index.value = Math.max(0, total - 1);
    }
  },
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
  toastSuccess(added ? t("viewer.favorited") : t("viewer.unfavorited"));
}

function removeFromPlaylist(at, silent = false) {
  const track = playlist.value[at];
  if (!track) {
    return;
  }
  const wasCurrent = at === index.value;
  const nextKeys = new Set(removedKeys.value);
  nextKeys.add(trackKey(track));
  removedKeys.value = nextKeys;

  if (at < index.value) {
    index.value -= 1;
  } else if (at === index.value && index.value >= playlist.value.length) {
    index.value = Math.max(0, playlist.value.length - 1);
  }
  if (!playlist.value.length) {
    audioEl.value?.pause();
  } else if (wasCurrent) {
    nextTick(() => audioEl.value?.play().catch(() => {}));
  }
  if (!silent) {
    toastSuccess(t("viewer.removedFromPlaylist"));
  }
}

function askDeleteCurrent() {
  if (!canDeleteCurrent.value || deleting.value) {
    return;
  }
  deleteOpen.value = true;
}

async function deleteCurrent() {
  const track = current.value;
  const at = index.value;
  if (!track || deleting.value || (!track.resId && !track.deletePath)) {
    return;
  }

  deleting.value = true;
  audioEl.value?.pause();
  try {
    if (track.resId) {
      // 服务端普通删除是软删除；远端彻底删除需要「移入回收站 → 清空对应条目」两步。
      await remoteDelete([track.resId]);
      await trashClear([track.resId]);
    } else {
      await localDelete(track.deletePath);
    }
    removeFromPlaylist(at, true);
    deleteOpen.value = false;
    emit("delete", { item: track, index: at });
    toastSuccess(t("viewer.deleted"));
  } catch (e) {
    toastError(errorText(e));
  } finally {
    deleting.value = false;
  }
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
    <ScButton @click="goTo(PAGE_KEYS.folders)">{{ $t("menu.folders") }}</ScButton>
  </div>

  <div v-else class="audio-player">
    <div class="au-top">
      <span class="au-title">{{ $t("audioPlayer.title") }}</span>
      <span class="au-count">{{ $t("viewer.audioCount", { count: playlist.length }) }}</span>
      <span class="au-spacer"></span>
      <button type="button" class="au-close" :aria-label="$t('common.close')" @click="handleClose">
        <ScIcon name="close" />
      </button>
    </div>

    <div class="au-list">
      <div v-for="(track, at) in playlist" :key="`${track.path}-${at}`" class="au-track-row">
        <button
          type="button"
          class="au-track"
          :class="{ active: at === index }"
          :title="track.name"
          @click="selectTrack(at)"
        >
          <span class="au-track-index">{{ at + 1 }}</span>
          <span class="au-track-name">{{ track.name }}</span>
          <ScIcon v-if="at === index" :name="playing ? 'pause' : 'play'" :size="16"
            color="var(--accent)" />
        </button>
        <ScButton
          icon
          variant="text"
          class="au-track-remove"
          :title="$t('viewer.removeFromPlaylist')"
          :aria-label="$t('viewer.removeFromPlaylist')"
          @click="removeFromPlaylist(at)"
        >
          <ScIcon name="close" :size="14" />
        </ScButton>
      </div>
    </div>

    <div class="au-bottom">
      <div class="au-info">
        <span class="au-art"><ScIcon name="music" /></span>
        <span class="au-meta">
          <span class="au-name" :title="title">{{ title }}</span>
          <span class="au-sub">
            {{ playing ? $t("viewer.nowPlaying") : $t("viewer.paused") }}
          </span>
        </span>
        <ScButton
          v-if="canDeleteCurrent"
          icon
          variant="text"
          class="au-delete"
          :title="$t('viewer.deleteTrack')"
          :aria-label="$t('viewer.deleteTrack')"
          :disabled="deleting"
          @click="askDeleteCurrent"
        >
          <ScIcon name="trash" />
        </ScButton>
      </div>

      <div class="au-progress">
        <span class="au-time">{{ formatTime(currentTime) }}</span>
        <ScSlider
          class="au-seek"
          variant="dark"
          :max="duration || 0"
          :step="0.1"
          :model-value="currentTime"
          @input="onSeek"
        />
        <span class="au-time">{{ formatTime(duration) }}</span>
      </div>

      <div class="au-controls">
        <button type="button" class="au-btn" :title="modeLabel" @click="cycleMode">
          <ScIcon :name="modeIcon" />
        </button>
        <button type="button" class="au-btn" :title="$t('viewer.prevTrack')" @click="prev">
          <ScIcon name="skip-previous" />
        </button>
        <button
          type="button"
          class="au-btn au-btn-main"
          :title="playing ? $t('viewer.pause') : $t('viewer.play')"
          @click="togglePlay"
        >
          <ScIcon :name="playing ? 'pause' : 'play'" />
        </button>
        <button type="button" class="au-btn" :title="$t('viewer.nextTrack')" @click="next">
          <ScIcon name="skip-next" />
        </button>
        <button
          type="button"
          class="au-btn"
          :class="{ 'is-fav': isFavorite }"
          :title="isFavorite ? $t('viewer.unfavorite') : $t('viewer.favorite')"
          @click="toggleFavorite"
        >
          <ScIcon :name="isFavorite ? 'favorite' : 'favorite-border'" />
        </button>
        <span class="au-spacer"></span>
        <button type="button" class="au-btn" :title="$t('viewer.volume')" @click="toggleMute">
          <ScIcon :name="volumePercent === 0 ? 'volume-off' : 'volume-up'" />
        </button>
        <ScSlider
          class="au-volume"
          variant="dark"
          :max="100"
          :model-value="volumePercent"
          :aria-label="$t('viewer.volume')"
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

  <ScDialog v-model:open="deleteOpen" :title="$t('viewer.deleteTrack')" width="380px">
    <p class="delete-tip">{{ $t("viewer.deleteTrackConfirm", { name: title }) }}</p>
    <template #actions>
      <ScButton variant="text" @click="deleteOpen = false">{{ $t("common.cancel") }}</ScButton>
      <ScButton type="danger" :loading="deleting" @click="deleteCurrent">
        {{ $t("common.delete") }}
      </ScButton>
    </template>
  </ScDialog>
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
  /* 深色播放器里用细滚动条取代系统带箭头的样式，避免破坏弹层观感 */
  scrollbar-width: thin;
  scrollbar-color: rgba(255, 255, 255, 0.22) transparent;
}

.au-list::-webkit-scrollbar {
  width: 8px;
}

.au-list::-webkit-scrollbar-track {
  background: transparent;
}

.au-list::-webkit-scrollbar-thumb {
  border: 2px solid transparent;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.18);
  background-clip: padding-box;
}

.au-list::-webkit-scrollbar-thumb:hover {
  background: rgba(255, 255, 255, 0.32);
  background-clip: padding-box;
}

.au-list::-webkit-scrollbar-corner {
  background: transparent;
}

.au-track-row {
  display: flex;
  flex: none;
  align-items: center;
  gap: 2px;
}

.au-track {
  display: flex;
  flex: 1;
  min-width: 0;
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

.au-track-remove {
  flex: none;
  width: 28px;
  height: 28px;
  color: #8d94a1;
}

.au-track-remove:hover {
  color: #ef5b76;
}

.au-track-remove :deep(svg) {
  width: 14px;
  height: 14px;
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
  flex: 1;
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

/* 双重类提高特异性，压过 ScButton 的 text/icon 变体配色，让物理删除入口始终醒目 */
.au-delete.au-delete {
  flex: none;
  color: var(--sc-error);
}

.au-delete.au-delete:not(:disabled):hover {
  color: var(--sc-error);
  background: var(--sc-error-soft);
}

.delete-tip {
  margin: 0;
  font-size: 13px;
  line-height: 1.6;
  color: var(--sc-on-surface-variant);
  word-break: break-word;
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

/* 进度 / 音量滑杆皮肤已收敛到 ScSlider variant="dark"（含双引擎伪元素） */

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

/* 提高特异性，稳定压过 ScSlider 根元素的 width:100% */
.au-controls .au-volume {
  flex: none;
  width: 90px;
}
</style>
