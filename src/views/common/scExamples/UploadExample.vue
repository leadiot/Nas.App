<script setup>
import { computed, onBeforeUnmount, ref } from "vue";
import ScButton from "@/components/ScButton.vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScUpload from "@/components/ScUpload.vue";
import { UPLOAD_PHASE } from "@/enums";
import { formatSize } from "@/utils/format";

const open = ref(false);
const phase = ref(UPLOAD_PHASE.CONFIRM);
const overwrite = ref(false);
const percent = ref(0);
const message = ref("");
const notice = ref("");
const files = ref([]);
const upload = ref(null);
let timer = null;

const items = computed(() => files.value.map((file) => ({
  key: `${file.name}:${file.size}`,
  name: file.name,
  size: file.size,
  percent: phase.value === UPLOAD_PHASE.CONFIRM ? 0 : percent.value,
  statusText: phase.value === UPLOAD_PHASE.DONE
    ? "files.upload.statusDone"
    : "files.upload.statusUploading",
  type: phase.value === UPLOAD_PHASE.DONE ? "success" : "primary",
})));

const total = computed(() => files.value.reduce((sum, file) => sum + file.size, 0));

function clearTimer() {
  if (timer) {
    clearInterval(timer);
    timer = null;
  }
}

function onAdd(picked) {
  const known = new Set(files.value.map((file) => `${file.name}:${file.size}`));
  for (const file of picked) {
    const key = `${file.name}:${file.size}`;
    if (!known.has(key)) {
      known.add(key);
      files.value.push({ name: file.name, size: file.size });
    }
  }
  message.value = "";
}

function onRemove(key) {
  files.value = files.value.filter((file) => `${file.name}:${file.size}` !== key);
}

function onStart() {
  if (!files.value.length) return;
  phase.value = UPLOAD_PHASE.RUNNING;
  percent.value = 0;
  message.value = "";
  notice.value = "";
  clearTimer();
  timer = setInterval(() => {
    percent.value = Math.min(100, percent.value + 10);
    if (percent.value >= 100) {
      clearTimer();
      phase.value = UPLOAD_PHASE.DONE;
    }
  }, 180);
}

function onCancel() {
  clearTimer();
  phase.value = UPLOAD_PHASE.DONE;
  message.value = "files.upload.statusCanceled";
}

function onClose() {
  clearTimer();
  phase.value = UPLOAD_PHASE.CONFIRM;
  percent.value = 0;
  files.value = [];
  overwrite.value = false;
  message.value = "";
  notice.value = "";
}

onBeforeUnmount(clearTimer);

const code = `<script setup>
import { ref } from "vue";
import ScUpload from "@/components/ScUpload.vue";
import { UPLOAD_PHASE } from "@/enums";

const open = ref(false);
const phase = ref(UPLOAD_PHASE.CONFIRM);
const overwrite = ref(false);
const items = ref([]);
const percent = ref(0);
const total = ref(0);
const upload = ref(null);

function onPick() {
  // 移动端调 expose 的 pick()；桌面端可在此改调 plugin-dialog 取路径后 add(paths)
  upload.value?.pick();
}
<\/script>

<template>
  <ScButton type="primary" @click="open = true">打开上传弹层</ScButton>
  <ScUpload
    ref="upload"
    v-model:open="open"
    v-model:overwrite="overwrite"
    :phase="phase"
    :items="items"
    :total="total"
    :percent="percent"
    @pick="onPick"
    @add="items = $event"
    @remove="items = items.filter((item) => item.key !== $event)"
    @start="startUpload"
    @cancel="cancelUpload"
    @close="reset"
  />
</template>`;

const propsInfo = [
  { name: "v-model:open", type: "boolean", default: "false", desc: "显隐状态（defineModel），关闭语义由内层 ScDialog 提供" },
  { name: "v-model:overwrite", type: "boolean", default: "false", desc: "同名覆盖开关状态（defineModel），仅 confirm 阶段展示" },
  { name: "items", type: "Array", default: "[]", desc: "[{ key, name, size, issueText?, statusText?, percent?, type? }]，issueText 非空表示该条目不可上传" },
  { name: "phase", type: "string", default: '"confirm"', desc: "confirm | running | done（UPLOAD_PHASE），驱动清单、进度与底部按钮" },
  { name: "total / percent", type: "number", default: "0 / 0", desc: "有效文件总字节数与整批百分比，由调用方汇总" },
  { name: "dragging / busy", type: "boolean", default: "false", desc: "桌面拖放高亮态（页面注入）与进行中标记" },
  { name: "message / notice", type: "string", default: '""', desc: "错误提示 / 跳过等普通提示文本" },
  { name: "expose.pick()", type: "function", default: "—", desc: "触发内聚的隐藏 input[type=file]；由页面在 @pick 中按平台决定是否调用" },
  { name: "@pick", type: "event", default: "—", desc: "点击选择区域时触发，由页面决定走原生 input 还是系统对话框" },
  { name: "@add / @remove", type: "event", default: "—", desc: "追加 File[] 或路径数组 / 移除指定 key" },
  { name: "@start / @cancel / @close", type: "event", default: "—", desc: "开始上传 / 请求取消 / 请求关闭（v-model:open 已同步置 false）" },
];
</script>

<template>
  <ScExampleBlock
    title="ScUpload"
    description="sc 体系文件上传弹层（清单 + 进度 + 取消），纯展示与交互原语。只管待上传清单、逐文件与整批进度、同名覆盖开关和操作按钮，发 pick/add/remove/start/cancel/close；不感知远端空间、私密令牌与上传协议。隐藏 input[type=file] 内聚在组件内并通过 expose({ pick }) 暴露，桌面系统对话框选择由页面在 @pick 中处理。远端空间的 useUploadQueue 按平台分流路径版与字节版，RemoteUploadDialog 仅做状态适配。"
    :code="code"
    :props-info="propsInfo"
  >
    <div style="display: flex; flex-direction: column; gap: 12px; align-items: flex-start">
      <ScButton type="primary" @click="open = true">打开上传弹层</ScButton>
      <p style="margin: 0; color: var(--sc-on-surface-variant); font-size: var(--sc-font-sm)">
        已选 {{ items.length }} 个文件，合计 {{ formatSize(total) }}；演示仅模拟进度，不实际上传。
      </p>
    </div>
    <ScUpload
      ref="upload"
      v-model:open="open"
      v-model:overwrite="overwrite"
      :phase="phase"
      :items="items"
      :total="total"
      :percent="percent"
      :message="message"
      :notice="notice"
      @pick="upload?.pick()"
      @add="onAdd"
      @remove="onRemove"
      @start="onStart"
      @cancel="onCancel"
      @close="onClose"
    />
  </ScExampleBlock>
</template>
