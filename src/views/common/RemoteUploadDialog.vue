<!-- 远端上传统一弹层：拖拽 / 选择文件到清单 → 确定开始上传（每文件与整批进度、取消）→ 结果。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScProgress from "@/components/ScProgress.vue";
import ScSwitch from "@/components/ScSwitch.vue";
import { useFileDrop } from "@/composables/useFileDrop";
import { UPLOAD_ITEM_STATUS, UPLOAD_PHASE } from "@/composables/useUploadQueue";
import { formatSize } from "@/utils/format";

const props = defineProps({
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

// 拖放只在弹层可见且处于确认阶段时追加文件，上传进行中忽略
const { dragging } = useFileDrop({
  onDrop: (paths) => {
    if (!props.state.visible || props.state.busy || props.state.phase !== UPLOAD_PHASE.CONFIRM) {
      return;
    }
    props.state.add(paths);
  },
});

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
    <button v-if="state.phase === UPLOAD_PHASE.CONFIRM" type="button" class="upload-drop"
      :class="{ 'is-dragging': dragging }" @click="state.pick()">
      <ScIcon name="cloud_upload" :size="28" class="upload-drop__icon" />
      <span class="upload-drop__text">{{ $t("files.upload.dropOrPick") }}</span>
    </button>

    <template v-if="state.items.length">
      <p class="upload-summary">
        {{ $t("files.upload.summary", { count: state.items.length, size: formatSize(state.total) }) }}
      </p>

      <ul class="upload-list">
        <li v-for="item in state.items" :key="item.path" class="upload-item">
          <div class="upload-item__head">
            <span class="upload-item__name" :title="item.name">{{ item.name }}</span>
            <span class="upload-item__size">{{ formatSize(item.size) }}</span>
            <button v-if="state.phase === UPLOAD_PHASE.CONFIRM" type="button" class="upload-item__remove"
              :aria-label="$t('files.upload.remove')" :title="$t('files.upload.remove')"
              @click="state.remove(item.path)">
              <ScIcon name="close" :size="16" />
            </button>
          </div>
          <ScProgress v-if="!item.issue && state.phase !== UPLOAD_PHASE.CONFIRM" :value="itemPercent(item)"
            :max="100" :type="itemType(item)" />
          <p class="upload-item__meta">
            <span v-if="item.issue" class="is-error">{{ $t(item.issue) }}</span>
            <template v-else-if="state.phase !== UPLOAD_PHASE.CONFIRM">
              <span>{{ $t(STATUS_KEY[item.status]) }}</span>
              <span>{{ itemPercent(item) }}%</span>
            </template>
          </p>
        </li>
      </ul>
    </template>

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
/* 内容区自身不滚动：高度交给文件列表内部消化，避免外层出现第二条滚动条 */
:deep(.sc-dialog__content) {
  display: flex;
  flex-direction: column;
  gap: var(--sc-space-2);
  overflow: hidden;
}

.upload-drop {
  display: flex;
  flex: none;
  margin-bottom: var(--sc-space-2);
  flex-direction: column;
  align-items: center;
  gap: 6px;
  width: 100%;
  padding: var(--sc-space-4);
  border: 1px dashed var(--sc-outline);
  border-radius: var(--sc-radius-md);
  background: transparent;
  color: var(--sc-on-surface-variant);
  cursor: pointer;
  transition: border-color 0.15s, background 0.15s;
}

.upload-drop:hover,
.upload-drop.is-dragging {
  border-color: var(--sc-primary);
  background: color-mix(in srgb, var(--sc-primary) 8%, transparent);
  color: var(--sc-primary);
}

.upload-drop__icon {
  flex: none;
}

.upload-drop__text {
  font-size: 13px;
}

.upload-summary {
  flex: none;
  margin: 0;
  color: var(--sc-on-surface-variant);
  font-size: 13px;
}

.upload-list {
  display: flex;
  flex: 1 1 auto;
  flex-direction: column;
  gap: var(--sc-space-3);
  min-height: 0;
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
  align-items: center;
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

.upload-item__remove {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--sc-on-surface-hint);
  cursor: pointer;
}

.upload-item__remove:hover {
  color: var(--sc-error);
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
  flex: none;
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
  flex: none;
  align-items: center;
  gap: var(--sc-space-2);
  color: var(--sc-on-surface);
  font-size: 13px;
}

.upload-message {
  flex: none;
  margin: 0;
  color: var(--sc-error);
  font-size: 12px;
}

.upload-notice {
  flex: none;
  margin: 0;
  color: var(--sc-on-surface-variant);
  font-size: 12px;
}
</style>
