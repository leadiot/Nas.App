/**
 * 视频播放器
 * 传入 src 时作为通用播放器；未传时退回目录浏览模式（菜单页入口）。
 */
<script setup>
import { computed } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import MediaView from "@/components/MediaView.vue";

const props = defineProps({
  // 视频地址：本地路径或 http/data/blob/file URL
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
  <MediaView v-if="!src" kind="video" />

  <div v-else class="video-player">
    <video class="video-stage" :src="playSrc" controls autoplay />
  </div>
</template>

<style scoped>
.video-player {
  display: flex;
  flex: 1;
  align-items: center;
  justify-content: center;
  min-height: 200px;
  overflow: hidden;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: #11151c;
}

.video-stage {
  max-width: 100%;
  max-height: 100%;
}
</style>
