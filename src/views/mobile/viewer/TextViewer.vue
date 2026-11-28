<!--
 * 移动端文本查看器：同步文件页点击文本文件后作为独立二级页打开。
 * 预览目标来自 common/filePreview 单例；后续定制（编辑、字号、目录等）只改本文件。
-->
<script setup>
import { computed } from "vue";
import TextViewerView from "@/views/desktop/viewer/TextViewerView.vue";
import { previewFile } from "@/views/common/filePreview";

const hasFile = computed(() => Boolean(previewFile.path || previewFile.content));
</script>

<template>
  <div class="viewer-page">
    <TextViewerView
      v-if="hasFile"
      :key="previewFile.token"
      :src="previewFile.content ? '' : previewFile.path"
      :text="previewFile.content"
      :name="previewFile.name"
    />
    <p v-else class="viewer-empty">{{ $t("files.preview.noFile") }}</p>
  </div>
</template>

<style scoped>
.viewer-page {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
  padding: 8px;
}

.viewer-page > :deep(*) {
  flex: 1;
  min-width: 0;
  min-height: 0;
}

.viewer-empty {
  margin: auto;
  color: #b9c0cc;
  font-size: 14px;
}
</style>
