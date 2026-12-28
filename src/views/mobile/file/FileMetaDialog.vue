<!-- 移动端文件元数据全屏弹层：mode=tags / remark 分别打开标签窗口与备注窗口。 -->
<script setup>
import ScFullscreenDialog from "@/components/ScFullscreenDialog.vue";
import ScIcon from "@/components/ScIcon.vue";
import { computed, ref, watch } from "vue";
import { fileMetaCaps } from "@/composables/useFileMeta";
import FileTagsEditor from "./FileTagsEditor.vue";
import FileRemarkEditor from "./FileRemarkEditor.vue";

const open = defineModel("open", { type: Boolean, default: false });

const props = defineProps({
  mode: { type: String, default: "tags" },
  resIds: { type: Array, default: () => [] },
  autoTags: { type: Array, default: () => [] },
  fileName: { type: String, default: "" },
});
const emit = defineEmits(["changed"]);

const ids = computed(() => [...new Set(props.resIds.map(String).filter(Boolean))]);
const single = computed(() => ids.value.length === 1);
const isTags = computed(() => props.mode !== "remark");
const title = computed(() => (isTags.value ? "files.meta.tagsTitle" : "files.meta.remarkTitle"));
const enabled = computed(() => (isTags.value ? fileMetaCaps.tags : fileMetaCaps.remark));

// 每次打开重新挂载编辑器，确保展示打开时最新的已打标签 / 备注。
const editorKey = ref(0);
watch(open, (value) => {
  if (value) editorKey.value += 1;
});
</script>

<template>
  <ScFullscreenDialog v-model:open="open" :title="$t(title)">
    <div class="mf-dialog">
      <div v-if="fileName" class="mf-dialog__file" :title="fileName">
        <ScIcon name="description" :size="16" />
        <span>{{ fileName }}</span>
      </div>
      <p v-if="isTags && !single" class="mf-dialog__hint">
        {{ $t("files.meta.batchHint", { count: ids.length }) }}
      </p>
      <p v-if="!enabled" class="mf-dialog__hint">{{ $t("files.meta.unavailable") }}</p>

      <FileTagsEditor
        v-if="isTags && enabled && ids.length"
        :key="`tags-${editorKey}-${ids.join(',')}`"
        :res-ids="ids"
        :auto-tags="autoTags"
        :show-title="false"
        @changed="emit('changed')"
      />
      <FileRemarkEditor
        v-else-if="!isTags && enabled && single"
        :key="`remark-${editorKey}-${ids.join(',')}`"
        :res-id="ids[0]"
        :show-title="false"
        @saved="emit('changed')"
      />
    </div>
  </ScFullscreenDialog>
</template>

<style scoped>
.mf-dialog {
  display: flex;
  flex-direction: column;
  gap: 16px;
  padding: 16px;
}

.mf-dialog__file {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 10px 12px;
  border-radius: 8px;
  background: var(--sc-surface-variant);
  color: var(--sc-on-surface-variant);
  font-size: 14px;
  font-weight: 600;
}

.mf-dialog__file span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.mf-dialog__hint {
  margin: 0;
  padding: 10px 12px;
  border-radius: 8px;
  background: var(--sc-surface-variant);
  color: var(--sc-on-surface-variant);
  font-size: 13px;
}
</style>
