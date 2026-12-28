<!-- 桌面端文件元数据独立弹层：mode=tags / remark 分别打开标签窗口与备注窗口。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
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
const remarkEditor = ref(null);
const saving = ref(false);
watch(open, (value) => {
  if (value) editorKey.value += 1;
});

/** 备注只在点击「保存」后落盘；取消 / 关闭对话框丢弃草稿。 */
async function saveRemark() {
  if (saving.value) {
    return;
  }
  saving.value = true;
  try {
    const ok = await remarkEditor.value?.save();
    if (ok !== false) {
      emit("changed");
      open.value = false;
    }
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <ScDialog
    v-model:open="open"
    :title="$t(title)"
    width="480px"
    @close="open = false"
  >
    <div class="fm-dialog">
      <div v-if="fileName" class="fm-dialog__file" :title="fileName">
        <ScIcon name="description" :size="16" />
        <span>{{ fileName }}</span>
      </div>
      <p v-if="isTags && !single" class="fm-dialog__hint">
        {{ $t("files.meta.batchHint", { count: ids.length }) }}
      </p>
      <p v-if="!enabled" class="fm-dialog__hint">{{ $t("files.meta.unavailable") }}</p>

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
        ref="remarkEditor"
        :key="`remark-${editorKey}-${ids.join(',')}`"
        :res-id="ids[0]"
        :show-title="false"
      />
    </div>

    <template #actions>
      <template v-if="isTags">
        <ScButton type="primary" @click="open = false">{{ $t("common.action.close") }}</ScButton>
      </template>
      <template v-else>
        <ScButton @click="open = false">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton
          type="primary"
          :loading="saving"
          :disabled="!enabled || !single"
          @click="saveRemark"
        >
          {{ $t("common.action.save") }}
        </ScButton>
      </template>
    </template>
  </ScDialog>
</template>

<style scoped>
.fm-dialog {
  display: flex;
  flex-direction: column;
  gap: 16px;
  max-height: 62vh;
  overflow-y: auto;
}

.fm-dialog__file {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 10px;
  border-radius: var(--sc-radius-sm);
  background: var(--sc-surface-variant);
  color: var(--sc-on-surface-variant);
  font-size: 13px;
  font-weight: 600;
}

.fm-dialog__file span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.fm-dialog__hint {
  margin: 0;
  padding: 8px 10px;
  border-radius: var(--sc-radius-sm);
  background: var(--sc-surface-variant);
  color: var(--sc-on-surface-variant);
  font-size: 12px;
}
</style>
