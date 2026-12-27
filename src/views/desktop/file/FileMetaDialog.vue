<!-- 桌面端「标签与备注」统一弹层：单文件与批量共用，按能力开关展示对应区块。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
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
  <ScDialog
    v-model:open="open"
    :title="$t('files.meta.title')"
    width="520px"
    @close="open = false"
  >
    <div class="fm-dialog">
      <p v-if="fileName" class="fm-dialog__name">{{ fileName }}</p>
      <p v-if="!single" class="fm-dialog__batch">
        {{ $t("files.meta.batchHint", { count: ids.length }) }}
      </p>
      <p v-if="!fileMetaCaps.tags && !fileMetaCaps.remark" class="fm-dialog__batch">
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

    <template #actions>
      <ScButton type="primary" @click="open = false">{{ $t("common.action.close") }}</ScButton>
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

.fm-dialog__name {
  margin: 0;
  font-size: 13px;
  font-weight: 600;
}

.fm-dialog__batch {
  margin: 0;
  padding: 8px 10px;
  border-radius: 6px;
  background: var(--sc-surface-variant);
  color: var(--sc-on-surface-variant);
  font-size: 12px;
}
</style>
