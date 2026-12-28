<!-- 桌面端文件备注编辑器：默认可编辑，输入后自动保存，无保存/取消按钮。 -->
<script setup>
import { onBeforeUnmount, ref, watch } from "vue";
import { loadFileRemark, saveFileRemark } from "@/composables/useFileMeta";
import { toastError } from "@/composables/useToast";
import { errorText } from "@/utils/format";

const props = defineProps({
  resId: { type: [String, Number], default: "" },
  /** 外部传入展示值（跳过加载），编辑后仍按 resId 自动保存。 */
  remark: { type: String, default: null },
  showTitle: { type: Boolean, default: true },
});
const emit = defineEmits(["saved"]);

const loading = ref(false);
const value = ref("");
const original = ref("");
const status = ref("");

let timer = null;
let queue = Promise.resolve();

async function load() {
  if (!props.resId || props.remark !== null) {
    value.value = props.remark ?? "";
    original.value = value.value;
    return;
  }
  loading.value = true;
  try {
    value.value = await loadFileRemark(props.resId);
    original.value = value.value;
  } catch (e) {
    toastError(errorText(e));
  } finally {
    loading.value = false;
  }
}

function scheduleSave() {
  status.value = "";
  if (timer) {
    clearTimeout(timer);
  }
  timer = setTimeout(() => {
    timer = null;
    commit();
  }, 600);
}

function commit() {
  commitTo(props.resId, value.value);
}

/** 串行落盘，避免连续输入时后一次保存先于前一次完成。 */
function commitTo(resId, text) {
  if (timer) {
    clearTimeout(timer);
    timer = null;
  }
  if (!resId || loading.value || text === original.value) {
    return;
  }
  status.value = "saving";
  queue = queue
    .catch(() => {})
    .then(async () => {
      await saveFileRemark(resId, text);
      if (String(props.resId) === String(resId) && value.value === text) {
        original.value = text;
        status.value = "saved";
      }
      emit("saved", text);
    })
    .catch((e) => {
      if (String(props.resId) === String(resId)) {
        status.value = "";
      }
      toastError(errorText(e));
    });
}

watch(
  () => [String(props.resId ?? ""), props.remark],
  async (next, prev) => {
    if (prev && prev[0] && prev[0] !== next[0] && value.value !== original.value) {
      commitTo(prev[0], value.value);
    }
    await load();
  },
  { immediate: true },
);

onBeforeUnmount(() => {
  if (timer) {
    clearTimeout(timer);
    timer = null;
    commit();
  }
});
</script>

<template>
  <div class="fm-remark">
    <h4 v-if="showTitle" class="fm-remark__title">{{ $t("files.meta.remark") }}</h4>
    <textarea
      v-model="value"
      class="fm-remark__input"
      rows="6"
      :placeholder="$t('files.meta.remarkPlaceholder')"
      :disabled="loading"
      @input="scheduleSave"
      @blur="commit"
    />
    <div class="fm-remark__foot">
      <span class="fm-remark__hint">{{ $t("files.meta.charCount", { count: value.length }) }}</span>
      <span v-if="status" class="fm-remark__status">
        {{ $t(status === "saving" ? "files.meta.saving" : "files.meta.autoSaved") }}
      </span>
    </div>
  </div>
</template>

<style scoped>
.fm-remark {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.fm-remark__title {
  margin: 0;
  font-size: 14px;
  font-weight: 600;
}

.fm-remark__input {
  width: 100%;
  box-sizing: border-box;
  padding: 8px 10px;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-sm);
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  font: inherit;
  font-size: 13px;
  line-height: 1.5;
  resize: vertical;
}

.fm-remark__input:focus {
  outline: none;
  border-color: var(--sc-focus-ring);
}

.fm-remark__foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.fm-remark__hint {
  color: var(--sc-on-surface-hint);
  font-size: 12px;
}

.fm-remark__status {
  color: var(--sc-primary);
  font-size: 12px;
}
</style>
