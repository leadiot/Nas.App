<!--
 * ScUpload —— sc 体系文件上传弹层（清单 + 进度 + 取消），纯展示与交互原语。
 * 职责边界：只渲染待上传清单、逐文件/整批进度与操作按钮，发 pick/add/remove/start/cancel/close；
 * 不感知远端空间、私密令牌与上传协议。隐藏 input[type=file] 内聚在组件内，
 * 通过 expose({ pick }) 供移动端原生文件选择触发；桌面系统对话框选择由页面在 @pick 中处理。
 * 关闭语义交给内层 ScDialog（返回键 / 遮罩 / 关闭按钮），本组件不重复注册 useBackHandler。
 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScProgress from "@/components/ScProgress.vue";
import ScSwitch from "@/components/ScSwitch.vue";
import { ref } from "vue";
import { UPLOAD_PHASE } from "@/enums";
import { formatSize } from "@/utils/format";

const open = defineModel("open", { type: Boolean, default: false });
const overwrite = defineModel("overwrite", { type: Boolean, default: false });

defineProps({
  /** 展示项：[{ key, name, size, issueText?, statusText?, percent?, type? }]；issueText 非空表示不可上传 */
  items: { type: Array, default: () => [] },
  /** 弹层阶段：confirm | running | done（UPLOAD_PHASE） */
  phase: { type: String, default: UPLOAD_PHASE.CONFIRM },
  /** 有效文件总字节数 / 整批百分比（由调用方汇总） */
  total: { type: Number, default: 0 },
  percent: { type: Number, default: 0 },
  /** 桌面拖放高亮态（由页面注入） */
  dragging: { type: Boolean, default: false },
  busy: { type: Boolean, default: false },
  message: { type: String, default: "" },
  notice: { type: String, default: "" },
});

const emit = defineEmits(["pick", "add", "remove", "start", "cancel", "close"]);

const fileInput = ref(null);

/** 触发内聚的原生文件选择器；由页面在 @pick 中按平台决定是否调用。 */
function pick() {
  fileInput.value?.click();
}

function onFilesSelected(event) {
  const files = Array.from(event.target.files || []);
  event.target.value = "";
  if (files.length) {
    emit("add", files);
  }
}

function requestClose() {
  open.value = false;
  emit("close");
}

function itemPercent(item) {
  return Math.min(100, Math.max(0, Number(item.percent) || 0));
}

function itemType(item) {
  return item.type || "primary";
}

defineExpose({ pick });
</script>

<template>
  <ScDialog :open="open" :title="$t('files.upload.title')" width="480px" @close="requestClose">
    <input ref="fileInput" type="file" multiple class="sc-upload__input" @change="onFilesSelected" />
    <button v-if="phase === UPLOAD_PHASE.CONFIRM" type="button" class="sc-upload__drop"
      :class="{ 'sc-upload__drop--dragging': dragging }" @click="emit('pick')">
      <ScIcon name="cloud_upload" :size="28" class="sc-upload__drop-icon" />
      <span class="sc-upload__drop-text">{{ $t("files.upload.dropOrPick") }}</span>
    </button>

    <template v-if="items.length">
      <p class="sc-upload__summary">
        {{ $t("files.upload.summary", { count: items.length, size: formatSize(total) }) }}
      </p>

      <ul class="sc-upload__list">
        <li v-for="item in items" :key="item.key" class="sc-upload__item">
          <div class="sc-upload__item-head">
            <span class="sc-upload__item-name" :title="item.name">{{ item.name }}</span>
            <span class="sc-upload__item-size">{{ formatSize(item.size) }}</span>
            <button v-if="phase === UPLOAD_PHASE.CONFIRM" type="button" class="sc-upload__item-remove"
              :aria-label="$t('files.upload.remove')" :title="$t('files.upload.remove')"
              @click="emit('remove', item.key)">
              <ScIcon name="close" :size="16" />
            </button>
          </div>
          <ScProgress v-if="!item.issueText && phase !== UPLOAD_PHASE.CONFIRM"
            :value="itemPercent(item)" :max="100" :type="itemType(item)" />
          <p class="sc-upload__item-meta">
            <span v-if="item.issueText" class="sc-upload__item-error">{{ item.issueText }}</span>
            <template v-else-if="phase !== UPLOAD_PHASE.CONFIRM">
              <span>{{ item.statusText }}</span>
              <span>{{ itemPercent(item) }}%</span>
            </template>
          </p>
        </li>
      </ul>
    </template>

    <div v-if="phase !== UPLOAD_PHASE.CONFIRM" class="sc-upload__overall">
      <ScProgress :value="percent" :max="100" type="primary" />
      <span class="sc-upload__overall-text">{{ percent }}%</span>
    </div>

    <label v-if="phase === UPLOAD_PHASE.CONFIRM" class="sc-upload__overwrite">
      <ScSwitch v-model="overwrite" />
      <span>{{ $t("files.upload.overwrite") }}</span>
    </label>

    <p v-if="notice" class="sc-upload__notice">{{ notice }}</p>
    <p v-if="message" class="sc-upload__message">{{ message }}</p>

    <template #actions>
      <template v-if="phase === UPLOAD_PHASE.CONFIRM">
        <ScButton :disabled="busy" @click="requestClose">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="primary" :disabled="!items.some((item) => !item.issueText)" @click="emit('start')">
          {{ $t("files.upload.start") }}
        </ScButton>
      </template>
      <template v-else-if="phase === UPLOAD_PHASE.RUNNING">
        <ScButton @click="emit('cancel')">{{ $t("files.upload.cancel") }}</ScButton>
      </template>
      <template v-else>
        <ScButton type="primary" @click="requestClose">{{ $t("common.action.close") }}</ScButton>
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

.sc-upload__input {
  display: none;
}

.sc-upload__drop {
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

.sc-upload__drop:hover,
.sc-upload__drop--dragging {
  border-color: var(--sc-primary);
  background: color-mix(in srgb, var(--sc-primary) 8%, transparent);
  color: var(--sc-primary);
}

.sc-upload__drop-icon {
  flex: none;
}

.sc-upload__drop-text {
  font-size: 13px;
}

.sc-upload__summary {
  flex: none;
  margin: 0;
  color: var(--sc-on-surface-variant);
  font-size: 13px;
}

.sc-upload__list {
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

.sc-upload__item {
  display: flex;
  flex-direction: column;
  gap: 6px;
  min-width: 0;
}

.sc-upload__item-head {
  display: flex;
  align-items: center;
  gap: var(--sc-space-2);
  min-width: 0;
}

.sc-upload__item-name {
  flex: 1;
  overflow: hidden;
  color: var(--sc-on-surface);
  font-size: 13px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.sc-upload__item-size {
  flex: none;
  color: var(--sc-on-surface-variant);
  font-size: 12px;
}

.sc-upload__item-remove {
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

.sc-upload__item-remove:hover {
  color: var(--sc-error);
}

.sc-upload__item-meta {
  display: flex;
  gap: var(--sc-space-2);
  margin: 0;
  color: var(--sc-on-surface-variant);
  font-size: 12px;
}

.sc-upload__item-error {
  color: var(--sc-error);
}

.sc-upload__overall {
  display: flex;
  flex: none;
  align-items: center;
  gap: var(--sc-space-2);
}

.sc-upload__overall-text {
  flex: none;
  color: var(--sc-on-surface-variant);
  font-size: 12px;
  font-variant-numeric: tabular-nums;
}

.sc-upload__overwrite {
  display: flex;
  flex: none;
  align-items: center;
  gap: var(--sc-space-2);
  color: var(--sc-on-surface);
  font-size: 13px;
}

.sc-upload__notice {
  flex: none;
  margin: 0;
  color: var(--sc-on-surface-variant);
  font-size: 12px;
}

.sc-upload__message {
  flex: none;
  margin: 0;
  color: var(--sc-error);
  font-size: 12px;
}
</style>
