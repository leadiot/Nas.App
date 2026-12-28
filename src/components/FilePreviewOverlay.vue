<!--
 * 文件预览弹层（桌面端）：与公共空间 PublicView 的 viewer-mask 结构、样式完全一致。
 * 配合 composables/useFilePreview 使用，状态由调用方传入，关闭通过 @close 抛出。
 -->
<script setup>
import { watch } from "vue";
import ImageViewerView from "@/views/desktop/viewer/ImageViewerView.vue";
import VideoPlayerView from "@/views/desktop/viewer/VideoPlayerView.vue";
import TextViewerView from "@/views/desktop/viewer/TextViewerView.vue";
import { useAudioPlayer } from "@/composables/useAudioPlayer";

const props = defineProps({
  viewer: { type: Object, default: null },
  viewerImages: { type: Array, default: () => [] },
  viewerAudios: { type: Array, default: () => [] },
  viewerSrc: { type: String, default: "" },
  textContent: { type: String, default: "" },
  textName: { type: String, default: "" },
  textLoading: { type: Boolean, default: false },
  // 回收站等场景不允许删除（软删除接口对回收站项无意义）
  deletable: { type: Boolean, default: true },
});

const emit = defineEmits(["close", "delete", "metaChanged"]);
const audio = useAudioPlayer();
let audioQueueId = "";

// 音频统一走全局三态播放器：把队列写进 store 并打开完整浮层，随后关闭本遮罩。
watch(
  () => props.viewer,
  (viewer) => {
    if (viewer?.kind !== "audio") return;
    const tracks = props.viewerAudios.map((item) => ({ ...item, noDelete: !props.deletable }));
    audio.loadQueue(tracks, viewer.index || 0);
    audioQueueId = audio.state.queueId;
    audio.openOverlay();
    emit("close");
  },
  { immediate: true },
);

// 浮层删除源文件后转发当前页的刷新事件；只认本页载入的队列，避免其它页删歌误刷新。
watch(
  () => audio.state.deleteSeq,
  () => {
    if (audioQueueId && audio.state.queueId === audioQueueId) emit("delete");
  },
);
</script>

<template>
  <div v-if="viewer" class="viewer-mask" @click.self="emit('close')">
    <div class="viewer-box">
      <ImageViewerView v-if="viewer.kind === 'image'" class="viewer-player-image" :images="viewerImages"
        :default-index="viewer.index" :deletable="deletable" @close="emit('close')"
        @delete="emit('delete', $event)"
        @meta-changed="emit('metaChanged')" />
      <div v-else-if="viewer.kind === 'text'" class="viewer-player text-stage">
        <p v-if="textLoading" class="viewer-loading">{{ $t("common.state.loading") }}</p>
        <TextViewerView v-else :text="textContent" :name="textName" @close="emit('close')" />
      </div>
      <VideoPlayerView v-else-if="viewer.kind === 'video'" class="viewer-player" :src="viewerSrc"
        :name="viewer.rows[viewer.index]?.name" @close="emit('close')" />
    </div>
  </div>
</template>

<style scoped>
.viewer-mask {
  position: fixed;
  inset: 0;
  z-index: 55;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 24px;
  background: var(--sc-overlay-strong);
}

.viewer-box {
  display: flex;
  flex-direction: column;
  gap: 8px;
  width: min(1100px, 94vw);
  height: min(820px, 88vh);
}

.viewer-player {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
}

/* 图片播放器自带 row 布局（图片区 + 右侧信息栏），不要套用上面的 column。 */
.viewer-player-image {
  display: flex;
  flex: 1;
  min-width: 0;
  min-height: 0;
}

.text-stage {
  background: var(--panel);
  border-radius: 8px;
}

.viewer-loading {
  display: flex;
  flex: 1;
  align-items: center;
  justify-content: center;
  color: var(--muted);
  font-size: 13px;
}
</style>
