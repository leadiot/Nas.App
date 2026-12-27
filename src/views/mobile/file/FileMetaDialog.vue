<!-- 移动端「标签与备注」全屏弹层：单文件与批量共用，按平台交互独立实现。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScFullscreenDialog from "@/components/ScFullscreenDialog.vue";
import { computed } from "vue";
import { fileMetaCaps } from "@/composables/useFileMeta";
import { t } from "@/i18n";
import FileTagsEditor from "./FileTagsEditor.vue";
import FileRemarkEditor from "./FileRemarkEditor.vue";

const open = defineModel("open", { type: Boolean, default: false });

const props = defineProps({
  resIds: { type: Array, default: () => [] },
  autoTags: { type: Array, default: () => [] },
  fileName: { type: String, default: "" },
});
const emit = defineEmits(["changed"]);

const ids = computed(() => [...new Set(props.resIds.map(String).filter(Boolean))]);
const single = computed(() => ids.value.length === 1);
</script>

<template>
  <ScFullscreenDialog v-model:open="open" :title="$t('files.meta.title')">
    <div class="mf-dialog">
      <p v-if="fileName" class="mf-dialog__name">{{ fileName }}</p>
      <p v-if="!single" class="mf-dialog__batch">
        {{ $t("files.meta.batchHint", { count: ids.length }) }}
      </p>
      <p v-if="!fileMetaCaps.tags && !fileMetaCaps.remark" class="mf-dialog__batch">
        {{ $t("files.meta.unavailable") }}
      </p>

      <FileTagsEditor
        v-if="fileMetaCaps.tags && ids.length"
        :res-ids="ids"
        :auto-tags="autoTags"
        @changed="emit('changed')"
      />
      <FileRemarkEditor
        v-if="fileMetaCaps.remark && single"
        :res-id="ids[0]"
        @saved="emit('changed')"
      />
    </div>

    <template #footer>
      <ScButton type="primary" @click="open = false">{{ $t("common.action.close") }}</ScButton>
    </template>
  </ScFullscreenDialog>
</template>

<style scoped>
.mf-dialog {
  display: flex;
  flex-direction: column;
  gap: 20px;
  padding: 16px;
}

.mf-dialog__name {
  margin: 0;
  font-size: 14px;
  font-weight: 600;
}

.mf-dialog__batch {
  margin: 0;
  padding: 10px 12px;
  border-radius: 8px;
  background: var(--sc-surface-variant);
  color: var(--sc-on-surface-variant);
  font-size: 13px;
}
</style>
