<!-- 远端上传统一弹层：确认（文件清单 / 大小 / 同名覆盖）→ 进行中（每文件与整批进度、取消）→ 完成。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScProgress from "@/components/ScProgress.vue";
import ScSwitch from "@/components/ScSwitch.vue";
import { UPLOAD_ITEM_STATUS, UPLOAD_PHASE } from "@/composables/useUploadQueue";
import { formatSize } from "@/utils/format";

defineProps({
  state: { type: Object, required: true },
});

const STATUS_KEY = {
  [UPLOAD_ITEM_STATUS.PENDING]: "files.upload.statusPending",
  [UPLOAD_ITEM_STATUS.HASHING]: "files.upload.statusHashing",
  [UPLOAD_ITEM_STATUS.UPLOADING]: "files.upload.statusUploading",
  [UPLOAD_ITEM_STATUS.DONE]: "files.upload.statusDone",
  [UPLOAD_ITEM_STATUS.ERROR]: "files.upload.statusError",
  [UPLOAD_ITEM_STATUS.SKIPPED]: "files.upload.statusSkipped",
  [UPLOAD_ITEM_STATUS.CANCELED]: "files.upload.statusCanceled",
};

function itemPercent(item) {
  if (!item.size) {
    return item.status === UPLOAD_ITEM_STATUS.DONE ? 100 : 0;
  }
  return Math.min(100, Math.round(((item.uploadedBytes || 0) / item.size) * 100));
}

function itemType(item) {
  if (item.status === UPLOAD_ITEM_STATUS.ERROR) {
    return "danger";
  }
  return item.status === UPLOAD_ITEM_STATUS.DONE ? "success" : "primary";
}
</script>

<template>
  <ScDialog :open="state.visible" :title="$t('files.upload.title')" width="480px" @close="state.close">
    <p class="upload-summary">
      {{ $t("files.upload.summary", { count: state.items.length, size: formatSize(state.total) }) }}
    </p>

    <ul class="upload-list">
      <li v-for="item in state.items" :key="item.path" class="upload-item">
        <div class="upload-item__head">
          <span class="upload-item__name" :title="item.name">{{ item.name }}</span>
          <span class="upload-item__size">{{ formatSize(item.size) }}</span>
        </div>
        <ScProgress v-if="!item.issue" :value="itemPercent(item)" :max="100" :type="itemType(item)" />
        <p class="upload-item__meta">
          <span v-if="item.issue" class="is-error">{{ $t(item.issue) }}</span>
          <template v-else-if="state.phase !== UPLOAD_PHASE.CONFIRM">
            <span>{{ $t(STATUS_KEY[item.status]) }}</span>
            <span>{{ itemPercent(item) }}%</span>
          </template>
        </p>
      </li>
    </ul>

    <div v-if="state.phase !== UPLOAD_PHASE.CONFIRM" class="upload-overall">
      <ScProgress :value="state.percent" :max="100" type="primary" />
      <span class="upload-overall__text">{{ state.percent }}%</span>
    </div>

    <label v-if="state.phase === UPLOAD_PHASE.CONFIRM" class="upload-overwrite">
      <ScSwitch v-model="state.overwrite" />
      <span>{{ $t("files.upload.overwrite") }}</span>
    </label>

    <p v-if="state.notice" class="upload-notice">{{ state.notice }}</p>
    <p v-if="state.message" class="upload-message">{{ state.message }}</p>

    <template #actions>
      <template v-if="state.phase === UPLOAD_PHASE.CONFIRM">
        <ScButton :disabled="state.busy" @click="state.close">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="primary" :disabled="!state.items.some((item) => !item.issue)" @click="state.start">
          {{ $t("files.upload.start") }}
        </ScButton>
      </template>
      <template v-else-if="state.phase === UPLOAD_PHASE.RUNNING">
        <ScButton @click="state.cancel">{{ $t("files.upload.cancel") }}</ScButton>
      </template>
      <template v-else>
        <ScButton type="primary" @click="state.close">{{ $t("common.action.close") }}</ScButton>
      </template>
    </template>
  </ScDialog>
</template>

<style scoped>
.upload-summary {
  margin: 0;
  color: var(--sc-on-surface-variant);
  font-size: 13px;
}

.upload-list {
  display: flex;
  flex-direction: column;
  gap: var(--sc-space-3);
  max-height: 44vh;
  margin: 0;
  padding: 0;
  overflow-y: auto;
  list-style: none;
}

.upload-item {
  display: flex;
  flex-direction: column;
  gap: 6px;
  min-width: 0;
}

.upload-item__head {
  display: flex;
  align-items: baseline;
  gap: var(--sc-space-2);
  min-width: 0;
}

.upload-item__name {
  flex: 1;
  overflow: hidden;
  color: var(--sc-on-surface);
  font-size: 13px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.upload-item__size {
  flex: none;
  color: var(--sc-on-surface-variant);
  font-size: 12px;
}

.upload-item__meta {
  display: flex;
  gap: var(--sc-space-2);
  margin: 0;
  color: var(--sc-on-surface-variant);
  font-size: 12px;
}

.upload-item__meta .is-error {
  color: var(--sc-error);
}

.upload-overall {
  display: flex;
  align-items: center;
  gap: var(--sc-space-2);
}

.upload-overall__text {
  flex: none;
  color: var(--sc-on-surface-variant);
  font-size: 12px;
  font-variant-numeric: tabular-nums;
}

.upload-overwrite {
  display: flex;
  align-items: center;
  gap: var(--sc-space-2);
  color: var(--sc-on-surface);
  font-size: 13px;
}

.upload-message {
  margin: 0;
  color: var(--sc-error);
  font-size: 12px;
}

.upload-notice {
  margin: 0;
  color: var(--sc-on-surface-variant);
  font-size: 12px;
}
</style>
