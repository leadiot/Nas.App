<!-- 桌面端顶部极简播放器：形态①，最小交互（封面 + 歌名 + 播放暂停 + 展开），底部极细进度线。 -->
<script setup>
import { computed } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import { useAudioPlayer } from "@/composables/useAudioPlayer";

const player = useAudioPlayer();
const { state, currentTrack, togglePlay, openOverlay } = player;

const name = computed(() => currentTrack.value?.name || "");
const progress = computed(() => {
  const total = state.duration || 0;
  return total > 0 ? Math.min(100, (state.position / total) * 100) : 0;
});
</script>

<template>
  <button
    v-if="currentTrack"
    type="button"
    class="tp"
    :title="`${name} — ${$t('app.audioPlayer.nowPlaying')}`"
    @click="openOverlay"
  >
    <span class="tp-cover"><ScIcon name="music_note" :size="12" /></span>
    <span class="tp-name">{{ name }}</span>
    <span
      class="tp-ctrl"
      role="button"
      :aria-label="state.playing ? $t('common.action.pause') : $t('common.action.play')"
      @click.stop="togglePlay"
    >
      <ScIcon :name="state.playing ? 'pause' : 'play_arrow'" :size="13" color="#fff" />
    </span>
    <span class="tp-more"><ScIcon name="chevron_right" :size="14" color="#fff" class="tp-chevron" /></span>
    <span class="tp-prog" :style="{ width: `${progress}%` }"></span>
  </button>
</template>

<style scoped>
.tp {
  position: relative;
  display: flex;
  align-items: center;
  gap: 8px;
  width: 232px;
  height: 30px;
  flex: none;
  margin-left: auto;
  padding: 0 5px 0 6px;
  border: 1px solid rgba(255, 255, 255, 0.34);
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.14);
  overflow: hidden;
  transition: background 0.15s, border-color 0.15s;
}
.tp:hover { background: rgba(255, 255, 255, 0.24); border-color: rgba(255, 255, 255, 0.6); }
.tp-cover {
  width: 20px;
  height: 20px;
  flex: none;
  border-radius: 5px;
  display: grid;
  place-items: center;
  background: linear-gradient(135deg, var(--sc-primary-strong), var(--sc-primary));
  color: #fff;
}
.tp-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 12px;
  color: #fff;
  text-align: left;
}
.tp-ctrl {
  width: 24px;
  height: 24px;
  flex: none;
  border-radius: 50%;
  background: rgba(255, 255, 255, 0.18);
  display: grid;
  place-items: center;
  cursor: pointer;
}
.tp-ctrl:hover { background: rgba(255, 255, 255, 0.34); }
.tp-more { width: 22px; height: 24px; flex: none; display: grid; place-items: center; }
.tp-chevron { transform: rotate(90deg); }
.tp-prog { position: absolute; left: 0; bottom: 0; height: 2px; background: rgba(255, 255, 255, 0.85); }
</style>
