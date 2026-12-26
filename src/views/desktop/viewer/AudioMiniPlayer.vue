<!-- 桌面端底部迷你播放器：形态②，全控制 + 进度 + 音量 + 展开。 -->
<script setup>
import { computed } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import ScSlider from "@/components/ScSlider.vue";
import { useAudioPlayer } from "@/composables/useAudioPlayer";

const player = useAudioPlayer();
const {
  state,
  currentTrack,
  modeLabelKey,
  cycleMode,
  togglePlay,
  goPrev,
  goNext,
  setVolume,
  toggleMute,
  seek,
  openOverlay,
  formatTime,
  isFavorite,
  toggleFavorite,
} = player;

const modeIcon = computed(
  () =>
    ({
      sequential: "sequential",
      repeatAll: "repeat",
      repeatOne: "repeat-one",
      shuffle: "shuffle",
    })[state.mode] || "repeat",
);
const volumePercent = computed(() => Math.round((state.muted ? 0 : state.volume) * 100));

/** 收藏写入默认歌单（异步），失败时静默，避免迷你形态弹错打断播放。 */
async function favorite() {
  try {
    await toggleFavorite();
  } catch {
    // 未绑定或后端不可用时保持原状态
  }
}

function onSeek(event) {
  seek(Number(event.target.value) || 0);
}
function onVolumeInput(event) {
  setVolume(Math.min(1, Math.max(0, Number(event.target.value) / 100 || 0)));
}
</script>

<template>
  <div v-if="currentTrack" class="mini-wrap">
    <div class="mini">
      <div class="mini-left">
        <span class="cover"><ScIcon name="music_note" :size="20" color="var(--sc-on-brand)" /></span>
        <span class="meta">
          <b :title="currentTrack.name">{{ currentTrack.name }}</b>
          <small>{{ $t("app.audioPlayer.nowPlaying") }} · {{ state.index + 1 }} / {{ state.tracks.length }}</small>
        </span>
      </div>
      <div class="mini-center">
        <div class="ctrls">
          <button type="button" class="ib" :title="$t(modeLabelKey)" @click="cycleMode">
            <ScIcon :name="modeIcon" :size="16" />
          </button>
          <button type="button" class="ib" :title="$t('app.audioPlayer.prev')" @click="goPrev">
            <ScIcon name="skip_previous" :size="16" />
          </button>
          <button
            type="button"
            class="ib main"
            :title="state.playing ? $t('common.action.pause') : $t('common.action.play')"
            @click="togglePlay"
          >
            <ScIcon :name="state.playing ? 'pause' : 'play_arrow'" :size="18" color="var(--sc-on-brand)" />
          </button>
          <button type="button" class="ib" :title="$t('app.audioPlayer.next')" @click="goNext">
            <ScIcon name="skip_next" :size="16" />
          </button>
          <button
            type="button"
            class="ib"
            :class="{ 'is-fav': isFavorite(currentTrack) }"
            :title="isFavorite(currentTrack) ? $t('app.audioPlayer.unfavorite') : $t('app.audioPlayer.favorite')"
            @click="favorite"
          >
            <ScIcon name="favorite" :filled="isFavorite(currentTrack)" :size="16" />
          </button>
        </div>
        <div class="prog">
          <span class="time">{{ formatTime(state.position) }}</span>
          <ScSlider class="seek" :max="state.duration || 0" :step="0.1" :model-value="state.position" @input="onSeek" />
          <span class="time r">{{ formatTime(state.duration) }}</span>
        </div>
      </div>
      <div class="mini-right">
        <button type="button" class="ib" :title="$t('app.audioPlayer.volume')" @click="toggleMute">
          <ScIcon :name="volumePercent === 0 ? 'volume_off' : 'volume_up'" :size="16" />
        </button>
        <ScSlider class="vol" :max="100" :model-value="volumePercent" :aria-label="$t('app.audioPlayer.volume')" @input="onVolumeInput" />
        <button type="button" class="ib expand" :title="$t('app.audioPlayer.title')" @click="openOverlay">
          <ScIcon name="chevron_right" :size="16" class="expand-chevron" />
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.mini-wrap {
  position: fixed;
  /* 相对整个窗口居中，不再以侧边栏右侧的内容区为基准 */
  left: 0;
  right: 0;
  bottom: 26px;
  display: flex;
  justify-content: center;
  pointer-events: none;
  z-index: 45;
}
.mini {
  pointer-events: auto;
  display: grid;
  grid-template-columns: minmax(260px, 1fr) minmax(240px, 1.6fr) minmax(120px, 1fr);
  align-items: center;
  gap: 14px;
  width: min(680px, calc(100% - 48px));
  height: 62px;
  padding: 0 14px;
  border: 1px solid var(--border);
  border-radius: 12px;
  background: var(--panel);
  box-shadow: var(--sc-shadow-lg);
}
.mini-left { display: flex; align-items: center; gap: 10px; min-width: 0; }
.cover {
  width: 40px;
  height: 40px;
  flex: none;
  border-radius: 8px;
  display: grid;
  place-items: center;
  background: linear-gradient(135deg, var(--accent), var(--brand));
}
.meta { display: flex; flex-direction: column; min-width: 0; }
.meta b { font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.meta small { font-size: 11px; color: var(--muted); }
.mini-center { display: flex; flex-direction: column; gap: 3px; }
.ctrls { display: flex; align-items: center; justify-content: center; gap: 6px; }
.ib {
  width: 28px;
  height: 28px;
  border: none;
  border-radius: 50%;
  background: transparent;
  color: var(--text-soft);
  display: grid;
  place-items: center;
  cursor: pointer;
}
.ib:hover { background: var(--hover); color: var(--text); }
.ib.is-fav { color: var(--sc-favorite); }
.ib.main { width: 34px; height: 34px; background: var(--accent); color: var(--sc-on-primary); }
.expand-chevron { transform: rotate(-90deg); }
.prog { display: flex; align-items: center; gap: 8px; }
.time { font-size: 10px; color: var(--muted); font-variant-numeric: tabular-nums; min-width: 32px; }
.time.r { text-align: right; }
.mini-center .seek { flex: 1; min-width: 0; }
.mini-right { display: flex; align-items: center; justify-content: flex-end; gap: 4px; }
.mini-right .vol { width: 56px; flex: none; }
</style>
