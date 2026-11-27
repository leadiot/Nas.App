/**
 * 音频播放器
 * 传入 src 时作为通用播放器；未传时退回目录浏览模式（菜单页入口）。
 */
<script setup>
import { computed } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import MediaView from "@/components/MediaView.vue";

const props = defineProps({
  // 音频地址：本地路径或 http/data/blob/file URL
  src: {
    type: String,
    default: "",
  },
  name: {
    type: String,
    default: "",
  },
});

const playSrc = computed(() => {
  if (!props.src) {
    return "";
  }
  if (/^(https?:|data:|blob:|file:)/i.test(props.src)) {
    return props.src;
  }
  try {
    return convertFileSrc(props.src);
  } catch {
    return props.src;
  }
});
</script>

<template>
  <MediaView v-if="!src" kind="audio" />

  <div v-else class="audio-player">
    <p v-if="name" class="audio-name" :title="name">{{ name }}</p>
    <audio class="audio-stage" :src="playSrc" controls autoplay />
  </div>
</template>

<style scoped>
.audio-player {
  display: flex;
  flex: 1;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 12px;
  min-height: 200px;
  padding: 24px;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--panel);
}

.audio-name {
  margin: 0;
  max-width: 100%;
  overflow: hidden;
  font-size: 13px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.audio-stage {
  width: min(520px, 100%);
}
</style>
