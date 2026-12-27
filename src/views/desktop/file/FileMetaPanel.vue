<!-- 桌面端查看器侧栏嵌入的文件元数据面板：标签 + 备注，不打开独立弹层。 -->
<script setup>
import { computed } from "vue";
import { fileMetaCaps } from "@/composables/useFileMeta";
import FileTagsEditor from "./FileTagsEditor.vue";
import FileRemarkEditor from "./FileRemarkEditor.vue";

const props = defineProps({
  resId: { type: [String, Number], default: "" },
  autoTags: { type: Array, default: () => [] },
});
const emit = defineEmits(["changed"]);

const ids = computed(() => (props.resId ? [String(props.resId)] : []));
</script>

<template>
  <div v-if="fileMetaCaps.tags || fileMetaCaps.remark" class="fm-panel">
    <FileTagsEditor
      v-if="fileMetaCaps.tags && ids.length"
      :res-ids="ids"
      :auto-tags="autoTags"
      @changed="emit('changed')"
    />
    <FileRemarkEditor
      v-if="fileMetaCaps.remark && ids.length"
      :res-id="ids[0]"
      @saved="emit('changed')"
    />
  </div>
</template>

<style scoped>
.fm-panel {
  display: flex;
  flex-direction: column;
  gap: 18px;
}
</style>
