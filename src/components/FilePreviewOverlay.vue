<!--
 * 文件预览弹层（桌面端）：与公共空间 PublicView 的 viewer-mask 结构、样式完全一致。
 * 配合 composables/useFilePreview 使用，状态由调用方传入，关闭通过 @close 抛出。
 -->
<script setup>
import ImageViewerView from "@/views/desktop/viewer/ImageViewerView.vue";
import AudioPlayerView from "@/views/desktop/viewer/AudioPlayerView.vue";
import VideoPlayerView from "@/views/desktop/viewer/VideoPlayerView.vue";
import TextViewerView from "@/views/desktop/viewer/TextViewerView.vue";

defineProps({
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

const emit = defineEmits(["close", "delete"]);
</script>

<template>
  <div v-if="viewer" class="viewer-mask" @click.self="emit('close')">
    <div class="viewer-box">
      <ImageViewerView v-if="viewer.kind === 'image'" class="viewer-player" :images="viewerImages"
        :default-index="viewer.index" :deletable="deletable" @close="emit('close')"
        @delete="emit('delete', $event)" />
      <div v-else-if="viewer.kind === 'text'" class="viewer-player text-stage">
        <p v-if="textLoading" class="viewer-loading">{{ $t("common.loading") }}</p>
        <TextViewerView v-else :text="textContent" :name="textName" @close="emit('close')" />
      </div>
      <AudioPlayerView v-else-if="viewer.kind === 'audio'" class="viewer-player" :src="viewerSrc"
        :name="viewer.rows[viewer.index]?.name" :tracks="viewerAudios" :default-index="viewer.index"
        :deletable="deletable" @close="emit('close')" @delete="emit('delete', $event)" />
      <VideoPlayerView v-else class="viewer-player" :src="viewerSrc" :name="viewer.rows[viewer.index]?.name"
        @close="emit('close')" />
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
  background: rgba(0, 0, 0, 0.55);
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
