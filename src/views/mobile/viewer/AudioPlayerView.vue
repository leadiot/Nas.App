<!--
 * 移动端音频播放器：对齐 Nas.Android AudioPlayerActivity / AudioPlaybackService 的交互——
 * 封面占位、歌名与艺术家、进度拖动、播放/暂停/上一首/下一首、四种播放模式、
 * 上滑展开播放队列、定时关闭。页面由 KeepAlive 缓存，返回文件列表后继续播放（等价原生后台 Service）。
-->
<script setup>
import { computed, onActivated, ref, watch } from "vue";
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScPopupMenu from "@/components/ScPopupMenu.vue";
import ScSlider from "@/components/ScSlider.vue";
import { useAudioPlayer } from "@/composables/useAudioPlayer";
import { showToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { errorText } from "@/utils/format";
import { goBack } from "@/mobileNav";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { previewRequest, removePreviewEntry } from "@/views/common/filePreview";
import { useBackHandler } from "@/composables/useBackHandler";
import PlaylistPickerDialog from "@/views/common/PlaylistPickerDialog.vue";

const TIMER_OPTIONS = [
  { value: "", key: "app.audioPlayer.timerCancel" },
  { value: "current", key: "app.audioPlayer.timerFinishCurrent" },
  { value: "30", key: "app.audioPlayer.timerMinutes", count: 30 },
  { value: "60", key: "app.audioPlayer.timerMinutes", count: 60 },
  { value: "90", key: "app.audioPlayer.timerMinutes", count: 90 },
];

// 封面底部的装饰性均衡器：不读取音频数据，按固定参数错峰动画，随播放状态起伏。
const BARS = Array.from({ length: 18 }, (_, i) => ({
  peak: (0.35 + ((i * 7) % 13) / 20).toFixed(2),
  duration: `${(0.9 + ((i * 5) % 9) / 10).toFixed(1)}s`,
  delay: `${-(i * 0.17).toFixed(2)}s`,
}));

const player = useAudioPlayer();
const { state, currentTrack, modeLabelKey } = player;

const playlistVisible = ref(false);
const deleteOpen = ref(false);
const deleting = ref(false);
const pickerOpen = ref(false);

// 系统返回键：定时菜单由 ScPopupMenu 内部接管，这里只处理播放列表
useBackHandler(playlistVisible, () => {
  playlistVisible.value = false;
});

const index = computed(() => state.index);
const entries = computed(() => state.tracks);
const total = computed(() => state.tracks.length);
const current = computed(() => currentTrack.value);
const playing = computed(() => state.playing);
const currentTime = computed(() => state.position);
const duration = computed(() => state.duration);
const mode = computed(() => modeLabelKey.value);
const modeIcon = computed(
  () =>
    ({
      sequential: "playlist_play",
      repeatAll: "repeat",
      repeatOne: "repeat_one",
      shuffle: "shuffle",
    })[state.mode] || "playlist_play",
);
const canDeleteCurrent = computed(
  () => Boolean(current.value && (current.value.resId || current.value.deletePath)),
);

// 心形：短按切换「我喜欢」，长按打开多选歌单弹层。
const favorited = computed(() => player.isFavorite(current.value));
const pickerTrack = computed(() => {
  const track = current.value;
  if (!track) return null;
  return {
    name: track.name || "",
    resId: String(track.resId || ""),
    local: Boolean(track.local),
    url: String(track.path || track.url || ""),
  };
});
const PRESS_DELAY = 500;
let pressTimer = null;
let longPressed = false;

function startPress() {
  longPressed = false;
  cancelPress();
  pressTimer = window.setTimeout(() => {
    longPressed = true;
    pickerOpen.value = true;
  }, PRESS_DELAY);
}

function cancelPress() {
  if (pressTimer) {
    window.clearTimeout(pressTimer);
    pressTimer = null;
  }
}

async function toggleFavorite() {
  if (longPressed) {
    longPressed = false;
    return;
  }
  try {
    const favorite = await player.toggleFavorite();
    showToast(
      favorite
        ? t("app.music.addedTo", { name: player.favoritePlaylistName.value })
        : t("app.audioPlayer.unfavorite"),
    );
  } catch (e) {
    showToast(errorText(e));
  }
}

const seekValue = ref(0);
const seeking = ref(false);
function syncSeek() {
  if (!seeking.value) seekValue.value = state.position;
}
// 每秒进度由 store 的原生回推驱动，这里只做显示同步
watch(() => state.position, syncSeek);

function onSeekInput() {
  seeking.value = true;
  seekValue.value = Number(seekValue.value) || 0;
}
function onSeekChange() {
  seeking.value = false;
  player.seek(seekValue.value);
}

function formatTime(seconds) {
  return player.formatTime(seconds);
}

function togglePlay() {
  player.togglePlay();
}
function switchTo(at) {
  player.selectTrack(at);
}
function prev() {
  player.prev();
}
function next() {
  player.next();
}
function cycleMode() {
  player.cycleMode();
  showToast(t(mode.value));
}

const timerText = computed(() => {
  if (state.timerMode === "current") return t("app.audioPlayer.timerFinishCurrent");
  if (state.timerMode === "minutes") return formatTime(state.timerRemaining);
  return "";
});
const timerItems = computed(() =>
  TIMER_OPTIONS.map((option) => ({
    key: option.value,
    label: option.count ? t(option.key, { count: option.count }) : t(option.key),
  })),
);
function setTimer(value) {
  if (!value) {
    player.setTimer("");
    return;
  }
  // 分钟档位的 value 是分钟数（"30"/"60"/"90"），原生只在 minutes 模式下启动倒计时。
  if (value === "current") {
    player.setTimer("current");
  } else {
    player.setTimer("minutes", Number(value) * 60);
  }
  showToast(t("app.audioPlayer.timer"));
}

let panelTouchY = 0;
function onPanelTouchStart(event) {
  panelTouchY = event.touches[0].clientY;
}
function onPanelTouchEnd(event) {
  const delta = event.changedTouches[0].clientY - panelTouchY;
  if (delta < -70) playlistVisible.value = true;
  else if (delta > 70) playlistVisible.value = false;
}

function removeAt(at) {
  player.remove(at);
  if (!total.value) return;
}
function askDeleteCurrent() {
  if (!canDeleteCurrent.value || deleting.value) return;
  deleteOpen.value = true;
}
async function deleteCurrent() {
  if (deleting.value) return;
  deleting.value = true;
  try {
    const track = current.value;
    await player.deleteCurrent();
    deleteOpen.value = false;
    if (track?.resId) removePreviewEntry(index.value);
    showToast(t("app.audioPlayer.deleted"));
  } catch (e) {
    showToast(errorText(e));
  } finally {
    deleting.value = false;
  }
}

function close() {
  if (!goBack()) goTo(PAGE_KEYS.sync);
}

let lastToken = -1;
onActivated(() => {
  player.init();
  player.refreshFavorites();
  const request = previewRequest();
  if (request.kind !== "audio" || request.token === lastToken) return;
  lastToken = request.token;
  const entries = request.entries.length
    ? request.entries
    : request.path
      ? [{ path: request.path, name: request.name }]
      : [];
  const tracks = entries.map((item) => {
    const local = item.local !== undefined ? Boolean(item.local) : !request.resId;
    return {
      name: item.name,
      url: item.path || "",
      path: item.path || "",
      resId: local ? "" : String(item.resId ?? request.resId ?? ""),
      local,
      deletePath: local ? String(item.realPath || item.path || request.path || "") : "",
    };
  });
  player.loadQueue(tracks, request.index || 0);
  playlistVisible.value = false;
});
</script>

<template>
  <div class="audio-viewer">
    <header class="top-bar">
      <button type="button" class="bar-btn" :aria-label="$t('common.action.back')" @click="close">
        <ScIcon name="arrow_back" />
      </button>
      <span class="top-title">{{ $t("app.audioPlayer.title") }}</span>
      <span v-if="timerText" class="timer-left">{{ $t("app.audioPlayer.timerActive", { time: timerText }) }}</span>
      <ScPopupMenu :items="timerItems" align="end" :aria-label="$t('app.audioPlayer.timer')" @select="setTimer">
        <template #trigger="{ bind }">
          <button type="button" class="bar-btn" v-bind="bind" :aria-label="$t('app.audioPlayer.timer')">
            <ScIcon name="schedule" />
          </button>
        </template>
      </ScPopupMenu>
    </header>

    <div class="player-panel" :class="{ 'list-open': playlistVisible }" @touchstart="onPanelTouchStart"
      @touchend="onPanelTouchEnd">
      <div class="album-art">
        <ScIcon name="music_note" />
        <div class="equalizer" :class="{ active: playing }" aria-hidden="true">
          <span v-for="(bar, i) in BARS" :key="i"
            :style="{ '--peak': bar.peak, '--dur': bar.duration, '--delay': bar.delay }" />
        </div>
      </div>
      <div class="song-meta">
        <div class="song-meta-text">
          <p class="song-title" :title="current?.name || ''">{{ current?.name || "" }}</p>
          <p class="song-artist">{{ $t("app.audioPlayer.unknownArtist") }}</p>
        </div>
        <ScButton
          v-if="current"
          icon
          variant="text"
          class="song-fav"
          :class="{ 'is-fav': favorited }"
          :title="favorited ? $t('app.audioPlayer.unfavorite') : $t('app.audioPlayer.favorite')"
          :aria-label="favorited ? $t('app.audioPlayer.unfavorite') : $t('app.audioPlayer.favorite')"
          @pointerdown="startPress"
          @pointerup="cancelPress"
          @pointerleave="cancelPress"
          @click="toggleFavorite"
        >
          <ScIcon name="favorite" :filled="favorited" />
        </ScButton>
        <ScButton
          v-if="canDeleteCurrent"
          icon
          variant="text"
          class="song-delete"
          :title="$t('app.audioPlayer.deleteTrack')"
          :aria-label="$t('app.audioPlayer.deleteTrack')"
          :disabled="deleting"
          @click="askDeleteCurrent"
        >
          <ScIcon name="delete" />
        </ScButton>
      </div>

      <div class="seek-row">
        <span class="seek-time">{{ formatTime(currentTime) }}</span>
        <ScSlider
          v-model="seekValue"
          class="seek"
          :max="duration || 0"
          :step="0.1"
          :disabled="!duration"
          :aria-label="$t('common.action.play')"
          @input="onSeekInput"
          @change="onSeekChange"
        />
        <span class="seek-time">{{ formatTime(duration) }}</span>
      </div>

      <div class="controls">
        <button type="button" class="bar-btn" :aria-label="$t(mode)" @click="cycleMode">
          <ScIcon :name="modeIcon" />
        </button>
        <button type="button" class="bar-btn" :aria-label="$t('common.action.prev')" @click="prev">
          <ScIcon name="skip_previous" />
        </button>
        <button type="button" class="play-btn" :aria-label="playing ? $t('common.action.pause') : $t('common.action.play')"
          @click="togglePlay">
          <ScIcon :name="playing ? 'pause' : 'play_arrow'" />
        </button>
        <button type="button" class="bar-btn" :aria-label="$t('common.action.next')" @click="next">
          <ScIcon name="skip_next" />
        </button>
        <button type="button" class="bar-btn" :aria-label="$t('app.audioPlayer.playlist')"
          @click="playlistVisible = !playlistVisible">
          <ScIcon name="format_list_bulleted" />
        </button>
      </div>
      <p v-if="total > 1" class="queue-hint">
        {{ $t("app.audioPlayer.playing", { index: index + 1, count: total }) }}
      </p>
    </div>

    <div v-if="playlistVisible" class="playlist">
      <div class="playlist-head">
        <span>{{ $t("app.audioPlayer.playlist") }}（{{ total }}）</span>
        <button type="button" class="bar-btn small" @click="playlistVisible = false">
          <ScIcon name="close" />
        </button>
      </div>
      <div class="playlist-body">
        <p v-if="!total" class="playlist-empty">{{ $t("app.audioPlayer.playlistEmpty") }}</p>
        <div v-for="(item, at) in entries" :key="item.path" class="song-row" :class="{ active: at === index }"
          @click="switchTo(at, true)">
          <span class="song-index">{{ at + 1 }}</span>
          <span class="song-name">{{ item.name }}</span>
          <button type="button" class="song-remove" :aria-label="$t('app.audioPlayer.removeFromList')"
            @click.stop="removeAt(at)">
            <ScIcon name="close" :size="14" />
          </button>
        </div>
      </div>
    </div>
  </div>

  <ScDialog v-model:open="deleteOpen" :title="$t('app.audioPlayer.deleteTrack')">
    <p class="delete-tip">{{ $t("app.audioPlayer.deleteTrackConfirm", { name: current?.name || "" }) }}</p>
    <template #actions>
      <ScButton variant="text" @click="deleteOpen = false">{{ $t("common.action.cancel") }}</ScButton>
      <ScButton type="danger" :loading="deleting" @click="deleteCurrent">
        {{ $t("common.action.delete") }}
      </ScButton>
    </template>
  </ScDialog>

  <PlaylistPickerDialog v-model:open="pickerOpen" :track="pickerTrack" />
</template>

<style scoped>
.audio-viewer {
  display: flex;
  flex-direction: column;
  box-sizing: border-box;
  height: 100%;
  min-height: 0;
  background: var(--sc-background);
  color: var(--sc-on-surface);
}

.top-bar {
  display: flex;
  flex: none;
  align-items: center;
  gap: 4px;
  height: calc(48px + var(--inset-top));
  padding: var(--inset-top) 8px 0;
  background: var(--sc-primary);
}

.top-title {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  color: var(--sc-on-primary);
  font-size: 15px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.timer-left {
  flex: none;
  color: var(--sc-on-primary);
  font-size: 12px;
  opacity: 0.9;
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
  color: var(--sc-on-primary);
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
  background: linear-gradient(135deg, var(--sc-primary), var(--sc-primary-soft));
  color: var(--sc-on-primary);
  box-shadow: 0 10px 28px color-mix(in srgb, var(--sc-primary) 24%, transparent);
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

.song-meta {
  position: relative;
  width: 100%;
  max-width: 460px;
  margin-bottom: 20px;
}

.song-meta-text {
  max-width: calc(100% - 96px);
  margin: 0;
}

.song-title {
  margin: 0;
  max-width: 100%;
  overflow: hidden;
  font-size: 20px;
  font-weight: 600;
  text-align: left;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.song-artist {
  margin: 6px 0 0;
  color: var(--sc-on-surface-variant);
  font-size: 14px;
  text-align: left;
}

/* 双重类提高特异性，压过 ScButton 的 icon/text 变体，保持 44px 触控区与红色危险色 */
.song-delete.song-delete {
  position: absolute;
  top: 50%;
  right: 0;
  width: 44px;
  min-width: 44px;
  height: 44px;
  min-height: 44px;
  color: var(--sc-error);
  transform: translateY(-50%);
}

.song-delete.song-delete:not(:disabled):hover {
  color: var(--sc-error);
  background: var(--sc-error-soft);
}

/* 心形：短按收藏、长按选歌单；与删除按钮并排，保持 44px 触控区 */
.song-fav.song-fav {
  position: absolute;
  top: 50%;
  right: 48px;
  width: 44px;
  min-width: 44px;
  height: 44px;
  min-height: 44px;
  color: var(--sc-on-surface-hint);
  transform: translateY(-50%);
}

.song-fav.song-fav.is-fav {
  color: var(--sc-error);
}

.delete-tip {
  margin: 0;
  font-size: 13px;
  line-height: 1.6;
  color: var(--sc-on-surface-variant);
  word-break: break-word;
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
  color: var(--sc-on-surface-variant);
  font-size: var(--sc-font-xs);
  font-variant-numeric: tabular-nums;
  text-align: center;
}

/* 提高特异性，稳定压过 ScSlider 根元素的 width:100%；皮肤由组件承担 */
.seek-row .seek {
  flex: 1;
  min-width: 0;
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
  background: var(--sc-primary);
  color: var(--sc-on-primary);
  box-shadow: 0 6px 16px color-mix(in srgb, var(--sc-primary) 32%, transparent);
}

.play-btn svg {
  width: 28px;
  height: 28px;
}

.queue-hint {
  margin: 12px 0 0;
  color: var(--sc-on-surface-hint);
  font-size: 12px;
}

.playlist {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
  border-top: 1px solid var(--sc-outline);
  background: var(--sc-surface);
}

.playlist-head {
  display: flex;
  flex: none;
  align-items: center;
  justify-content: space-between;
  padding: 8px 12px;
  border-bottom: 1px solid var(--sc-outline);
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
  color: var(--sc-on-surface-hint);
  font-size: 14px;
  text-align: center;
}

.song-row {
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: 48px;
  padding: 8px 12px;
  border-bottom: 1px solid var(--sc-outline);
}

.song-row.active {
  background: var(--sc-primary-soft);
  color: var(--sc-primary);
}

.song-index {
  flex: none;
  width: 24px;
  color: var(--sc-on-surface-hint);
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
  color: var(--sc-on-surface-hint);
}

.song-remove svg {
  width: 16px;
  height: 16px;
}
</style>
