<!--
 * 完整浮层播放器（桌面端）：三态中的「完整」形态，歌单式布局。
 * 纯视图壳——所有播放状态与引擎在 useAudioPlayer store，本组件只读 store 并派发命令。
 * 顶部（歌单名 / 数量 + 关闭）、中部（歌曲列表）、底部（当前信息 + 删除 + 进度 + 控制 + 音量）。
-->
<script setup>
import { computed, ref } from "vue";
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScSlider from "@/components/ScSlider.vue";
import { useAudioPlayer } from "@/composables/useAudioPlayer";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { toastSuccess, toastError } from "@/composables/useToast";
import { t } from "@/i18n";
import { errorText } from "@/utils/format";
import PlaylistPickerDialog from "@/views/common/PlaylistPickerDialog.vue";

const props = defineProps({
  // 回收站等场景只移除播放列表，不提供源文件删除
  deletable: { type: Boolean, default: true },
});

const emit = defineEmits(["close", "delete"]);

const player = useAudioPlayer();
const {
  state,
  currentTrack,
  favoritePlaylistName,
  hasQueue,
  modeLabelKey,
  cycleMode,
  togglePlay,
  toggleFavorite,
  isFavorite,
  setVolume,
  toggleMute,
  seek,
  goPrev,
  goNext,
  selectTrack,
  deleteCurrent,
  closeOverlay,
  stop,
  setForm,
  formatTime,
} = player;

// 快捷别名
const playing = computed(() => state.playing);
const index = computed(() => state.index);
const tracks = computed(() => state.tracks);
const currentTime = computed(() => state.position);
const duration = computed(() => state.duration);
const title = computed(() => currentTrack.value?.name || "");
const modeIcon = computed(
  () =>
    ({
      sequential: "sequential",
      repeatAll: "repeat",
      repeatOne: "repeat-one",
      shuffle: "shuffle",
    })[state.mode] || "repeat",
);

const deleteOpen = ref(false);
const deleting = ref(false);
const pickerOpen = ref(false);

// 加入歌单弹层需要的当前曲目快照（远端用 resId，本地文件用路径）。
const pickerTrack = computed(() => {
  const track = currentTrack.value;
  if (!track) return null;
  return {
    name: track.name || "",
    resId: String(track.resId || ""),
    local: Boolean(track.local),
    url: String(track.path || track.url || ""),
  };
});

/** 收藏切换是异步写库，失败时用轻提示反馈，避免未捕获的 rejection。 */
async function favorite() {
  try {
    const result = await toggleFavorite();
    toastSuccess(
      result
        ? t("app.music.addedTo", { name: favoritePlaylistName.value })
        : t("app.audioPlayer.unfavorite"),
    );
  } catch (e) {
    toastError(errorText(e));
  }
}

const canDeleteCurrent = computed(
  () =>
    props.deletable &&
    !currentTrack.value?.noDelete &&
    Boolean(currentTrack.value && (currentTrack.value.resId || currentTrack.value.deletePath)),
);
const volumePercent = computed(() => Math.round((state.muted ? 0 : state.volume) * 100));

function onSeek(event) {
  seek(Number(event.target.value) || 0);
}

function onVolumeInput(event) {
  setVolume(Math.min(1, Math.max(0, Number(event.target.value) / 100 || 0)));
}

// 关闭按钮表示退出播放：先停掉引擎并清空队列，再收起浮层。
function handleClose() {
  stop();
  closeOverlay();
  emit("close");
}

async function confirmDelete() {
  if (!canDeleteCurrent.value || deleting.value) return;
  deleting.value = true;
  // remove() 会先摘掉当前项，必须先留存被删项供父页刷新使用。
  const deleted = currentTrack.value;
  const deletedIndex = index.value;
  try {
    const ok = await deleteCurrent();
    if (!ok) return;
    deleteOpen.value = false;
    emit("delete", { item: deleted, index: deletedIndex });
    toastSuccess(t("app.audioPlayer.deleted"));
  } catch (e) {
    toastError(errorText(e));
  } finally {
    deleting.value = false;
  }
}

function onRemove(at) {
  player.remove(at);
  toastSuccess(t("app.audioPlayer.removedFromPlaylist"));
}
</script>

<template>
  <div v-if="!hasQueue" class="viewer-empty-page">
    <p>{{ $t("files.preview.noFile") }}</p>
    <ScButton @click="goTo(PAGE_KEYS.folders)">{{ $t("menu.space.folders") }}</ScButton>
  </div>

  <div v-else class="audio-player">
    <div class="au-top">
      <span class="au-title">{{ $t("app.audioPlayer.audioTitle") }}</span>
      <span class="au-count">{{ $t("app.audioPlayer.audioCount", { count: tracks.length }) }}</span>
      <span class="au-spacer"></span>
      <button type="button" class="au-btn" :title="$t('app.audioPlayer.topbarMode')" @click="setForm('topbar')">
        <ScIcon name="chevron_right" :size="16" class="topbar-chevron" />
      </button>
      <button type="button" class="au-btn" :title="$t('app.audioPlayer.miniMode')" @click="setForm('mini')">
        <ScIcon name="chevron_right" :size="16" class="mini-chevron" />
      </button>
      <button type="button" class="au-close" :aria-label="$t('common.action.close')" @click="handleClose">
        <ScIcon name="close" />
      </button>
    </div>

    <div class="au-list">
      <div v-for="(track, at) in tracks" :key="`${track.url || track.path}-${at}`" class="au-track-row">
        <button
          type="button"
          class="au-track"
          :class="{ active: at === index }"
          :title="track.name"
          @click="selectTrack(at)"
        >
          <span class="au-track-index">{{ at + 1 }}</span>
          <span class="au-track-name">{{ track.name }}</span>
          <ScIcon v-if="at === index" :name="playing ? 'pause' : 'play_arrow'" :size="16"
            color="var(--sc-primary)" />
        </button>
        <ScButton
          icon
          variant="text"
          class="au-track-remove"
          :title="$t('app.audioPlayer.removeFromList')"
          :aria-label="$t('app.audioPlayer.removeFromList')"
          @click="onRemove(at)"
        >
          <ScIcon name="close" :size="14" />
        </ScButton>
      </div>
    </div>

    <div class="au-bottom">
      <div class="au-info">
        <span class="au-art"><ScIcon name="music_note" /></span>
        <span class="au-meta">
          <span class="au-name" :title="title">{{ title }}</span>
          <span class="au-sub">
            {{ playing ? $t("app.audioPlayer.nowPlaying") : $t("common.state.paused") }}
          </span>
        </span>
        <ScButton
          v-if="canDeleteCurrent"
          icon
          variant="text"
          class="au-delete"
          :title="$t('app.audioPlayer.deleteTrack')"
          :aria-label="$t('app.audioPlayer.deleteTrack')"
          :disabled="deleting"
          @click="deleteOpen = true"
        >
          <ScIcon name="delete" />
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
        <button type="button" class="au-btn" :title="$t(modeLabelKey)" @click="cycleMode">
          <ScIcon :name="modeIcon" />
        </button>
        <button type="button" class="au-btn" :title="$t('app.audioPlayer.prev')" @click="goPrev">
          <ScIcon name="skip_previous" />
        </button>
        <button
          type="button"
          class="au-btn au-btn-main"
          :title="playing ? $t('common.action.pause') : $t('common.action.play')"
          @click="togglePlay"
        >
          <ScIcon :name="playing ? 'pause' : 'play_arrow'" />
        </button>
        <button type="button" class="au-btn" :title="$t('app.audioPlayer.next')" @click="goNext">
          <ScIcon name="skip_next" />
        </button>
        <button
          type="button"
          class="au-btn"
          :class="{ 'is-fav': isFavorite(currentTrack) }"
          :title="isFavorite(currentTrack) ? $t('app.audioPlayer.unfavorite') : $t('app.audioPlayer.favorite')"
          @click="favorite"
        >
          <ScIcon name="favorite" :filled="isFavorite(currentTrack)" />
        </button>
        <button type="button" class="au-btn" :title="$t('app.music.addTo')" @click="pickerOpen = true">
          <ScIcon name="library_music" />
        </button>
        <span class="au-spacer"></span>
        <button type="button" class="au-btn" :title="$t('app.audioPlayer.volume')" @click="toggleMute">
          <ScIcon :name="volumePercent === 0 ? 'volume_off' : 'volume_up'" />
        </button>
        <ScSlider
          class="au-volume"
          variant="dark"
          :max="100"
          :model-value="volumePercent"
          :aria-label="$t('app.audioPlayer.volume')"
          @input="onVolumeInput"
        />
      </div>
    </div>
  </div>

  <ScDialog v-model:open="deleteOpen" :title="$t('app.audioPlayer.deleteTrack')" width="380px">
    <p class="delete-tip">{{ $t("app.audioPlayer.deleteTrackConfirm", { name: title }) }}</p>
    <template #actions>
      <ScButton variant="text" @click="deleteOpen = false">{{ $t("common.action.cancel") }}</ScButton>
      <ScButton type="danger" :loading="deleting" @click="confirmDelete">
        {{ $t("common.action.delete") }}
      </ScButton>
    </template>
  </ScDialog>

  <PlaylistPickerDialog v-model:open="pickerOpen" :track="pickerTrack" />
</template>

<style scoped>
.audio-player {
  display: flex;
  flex: 1;
  flex-direction: column;
  width: 420px;
  max-width: 100%;
  margin: 0 auto;
  min-height: 200px;
  overflow: hidden;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--sc-immersive-bg);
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

.au-title { font-size: 14px; font-weight: 600; }
.au-count { font-size: 12px; color: #8d94a1; }
.au-spacer { flex: 1; }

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
.au-close:hover { background: rgba(255, 255, 255, 0.12); }
.au-close :deep(svg) { width: 18px; height: 18px; }

.au-list {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 2px;
  min-height: 0;
  padding: 8px;
  overflow-y: auto;
  scrollbar-width: thin;
  scrollbar-color: rgba(255, 255, 255, 0.22) transparent;
}
.au-list::-webkit-scrollbar { width: 8px; }
.au-list::-webkit-scrollbar-track { background: transparent; }
.au-list::-webkit-scrollbar-thumb {
  border: 2px solid transparent;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.18);
  background-clip: padding-box;
}
.au-list::-webkit-scrollbar-thumb:hover { background: rgba(255, 255, 255, 0.32); background-clip: padding-box; }
.au-list::-webkit-scrollbar-corner { background: transparent; }

.au-track-row { display: flex; flex: none; align-items: center; gap: 2px; }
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
.au-track:hover { background: rgba(255, 255, 255, 0.06); }
.au-track.active { background: rgba(255, 255, 255, 0.1); color: #fff; }
.au-track-index { flex: none; width: 22px; color: #8d94a1; font-size: 12px; text-align: right; }
.au-track-name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.au-track-remove { flex: none; width: 28px; height: 28px; color: #8d94a1; }
.au-track-remove:hover { color: var(--sc-favorite); }
.au-track-remove :deep(svg) { width: 14px; height: 14px; }

.au-bottom {
  display: flex;
  flex: none;
  flex-direction: column;
  gap: 8px;
  padding: 10px 16px 12px;
  border-top: 1px solid rgba(255, 255, 255, 0.08);
  background: rgba(20, 22, 28, 0.92);
}
.au-info { display: flex; align-items: center; gap: 10px; min-width: 0; }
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
.au-art :deep(svg) { width: 22px; height: 22px; }
.au-meta { display: flex; flex: 1; flex-direction: column; gap: 2px; min-width: 0; }
.au-name { overflow: hidden; font-size: 13px; font-weight: 600; text-overflow: ellipsis; white-space: nowrap; }
.au-sub { font-size: 12px; color: #8d94a1; }

.au-delete.au-delete { flex: none; color: var(--sc-error); }
.au-delete.au-delete:not(:disabled):hover { color: var(--sc-error); background: var(--sc-error-soft); }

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
  background: var(--sc-immersive-bg);
  border-radius: 4px;
}
.au-time {
  color: #e6e9ef;
  font-size: 12px;
  font-weight: 500;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
  background: transparent;
}
.au-time:last-child { text-align: right; }

.au-controls { display: flex; align-items: center; gap: 4px; }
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
.au-btn:hover { background: rgba(255, 255, 255, 0.1); }
.au-btn.is-fav { color: var(--sc-favorite); }
.au-btn :deep(svg) { width: 18px; height: 18px; }
.topbar-chevron { transform: rotate(-90deg); }
.mini-chevron { transform: rotate(90deg); }
.au-btn-main { width: 44px; height: 44px; background: rgba(255, 255, 255, 0.1); color: #fff; }
.au-btn-main :deep(svg) { width: 22px; height: 22px; }
.au-controls .au-volume { flex: none; width: 90px; }
</style>
