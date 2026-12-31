<!-- 远端上传适配层：把 useUploadQueue 的状态机映射为通用 ScUpload，并注入桌面拖拽投放与双端文件选择分流。 -->
<script setup>
import { computed, ref } from "vue";
import ScUpload from "@/components/ScUpload.vue";
import { UPLOAD_PHASE } from "@/enums";
import { useFileDrop } from "@/composables/useFileDrop";
import { UPLOAD_ITEM_STATUS } from "@/composables/useUploadQueue";
import { t } from "@/i18n";
import { isMobile } from "@/platform";

const props = defineProps({
  state: { type: Object, required: true },
});

const upload = ref(null);

const STATUS_KEY = {
  [UPLOAD_ITEM_STATUS.PENDING]: "files.upload.statusPending",
  [UPLOAD_ITEM_STATUS.HASHING]: "files.upload.statusHashing",
  [UPLOAD_ITEM_STATUS.UPLOADING]: "files.upload.statusUploading",
  [UPLOAD_ITEM_STATUS.DONE]: "files.upload.statusDone",
  [UPLOAD_ITEM_STATUS.ERROR]: "files.upload.statusError",
  [UPLOAD_ITEM_STATUS.SKIPPED]: "files.upload.statusSkipped",
  [UPLOAD_ITEM_STATUS.CANCELED]: "files.upload.statusCanceled",
};

const items = computed(() => props.state.items.map((item) => {
  const issueText = item.issue ? t(item.issue) : "";
  return {
    key: item.key || item.path,
    name: item.name,
    size: item.size,
    issueText,
    statusText: issueText ? "" : t(STATUS_KEY[item.status]),
    percent: !item.size
      ? (item.status === UPLOAD_ITEM_STATUS.DONE ? 100 : 0)
      : Math.min(100, Math.round(((item.uploadedBytes || 0) / item.size) * 100)),
    type: item.status === UPLOAD_ITEM_STATUS.ERROR
      ? "danger"
      : item.status === UPLOAD_ITEM_STATUS.DONE ? "success" : "primary",
  };
}));

// 拖放只在弹层可见且处于确认阶段时追加文件，上传进行中忽略
const { dragging } = useFileDrop({
  onDrop: (paths) => {
    const state = props.state;
    if (!state.visible || state.busy || state.phase !== UPLOAD_PHASE.CONFIRM) {
      return;
    }
    state.add(paths);
  },
});

/** 移动端触发 ScUpload 内聚的原生 input；桌面端走 plugin-dialog 取绝对路径。 */
function onPick() {
  if (isMobile()) {
    upload.value?.pick();
  } else {
    props.state.pick();
  }
}
</script>

<template>
  <ScUpload
    ref="upload"
    v-model:open="state.visible"
    v-model:overwrite="state.overwrite"
    :phase="state.phase"
    :items="items"
    :total="state.total"
    :percent="state.percent"
    :dragging="dragging"
    :busy="state.busy"
    :message="state.message"
    :notice="state.notice"
    @pick="onPick"
    @add="state.add"
    @remove="state.remove"
    @start="state.start"
    @cancel="state.cancel"
    @close="state.close"
  />
</template>
