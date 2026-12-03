/**
 * 视频播放器
 * 传入 src 时作为通用播放器；作为页面打开（搜索结果/最近更新）时从全局预览请求取路径。
 */
<script setup>
import { computed } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import MediaView from "@/components/MediaView.vue";
import { previewFile } from "@/views/common/filePreview";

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

// 未传 src（页签页面方式打开）时使用全局预览请求，与移动端查看器数据源一致。
const pagePreview = computed(() => (previewFile.kind === "video" ? previewFile : null));
const source = computed(() => props.src || pagePreview.value?.path || "");

const playSrc = computed(() => {
  if (!source.value) {
    return "";
  }
  if (/^(https?:|data:|blob:|file:)/i.test(source.value)) {
    return source.value;
  }
  try {
    return convertFileSrc(source.value);
  } catch {
    return source.value;
  }
});
</script>

<template>
  <MediaView v-if="!source" kind="video" />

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
