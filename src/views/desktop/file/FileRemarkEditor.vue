<!-- 桌面端文件备注编辑器：默认可编辑，由外部对话框的「保存」按钮确认落盘，不自动保存。 -->
<script setup>
import { computed, ref, watch } from "vue";
import { loadFileRemark, saveFileRemark } from "@/composables/useFileMeta";
import { toastError } from "@/composables/useToast";
import { errorText } from "@/utils/format";

const props = defineProps({
  resId: { type: [String, Number], default: "" },
  /** 外部传入展示值（跳过加载），保存仍按 resId 落盘。 */
  remark: { type: String, default: null },
  /** 只读展示模式（侧栏备注 TAB 用），编辑请打开备注对话框。 */
  readonly: { type: Boolean, default: false },
  showTitle: { type: Boolean, default: true },
});
const emit = defineEmits(["saved"]);

const loading = ref(false);
const saving = ref(false);
const value = ref("");
const original = ref("");
const status = ref("");

const dirty = computed(() => !props.readonly && value.value !== original.value);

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
    status.value = "";
  } catch (e) {
    toastError(errorText(e));
  } finally {
    loading.value = false;
  }
}

/** 由对话框「保存」按钮调用；无改动直接返回 true，失败返回 false 供对话框保持打开。 */
async function save() {
  if (props.readonly || !props.resId || loading.value || saving.value) {
    return true;
  }
  if (!dirty.value) {
    return true;
  }
  saving.value = true;
  status.value = "saving";
  try {
    await saveFileRemark(props.resId, value.value);
    original.value = value.value;
    status.value = "saved";
    emit("saved", value.value);
    return true;
  } catch (e) {
    status.value = "error";
    toastError(errorText(e));
    return false;
  } finally {
    saving.value = false;
  }
}

watch(
  () => [String(props.resId ?? ""), props.remark],
  () => load(),
  { immediate: true },
);

defineExpose({ save, dirty, load });
</script>

<template>
  <div class="fm-remark">
    <h4 v-if="showTitle" class="fm-remark__title">{{ $t("files.meta.remark") }}</h4>
    <textarea
      v-model="value"
      class="fm-remark__input"
      :class="{ 'is-readonly': readonly }"
      rows="6"
      :placeholder="$t('files.meta.remarkPlaceholder')"
      :readonly="readonly"
      :disabled="loading"
    />
    <div class="fm-remark__foot">
      <span class="fm-remark__hint">{{ $t("files.meta.charCount", { count: value.length }) }}</span>
      <span v-if="status === 'saving'" class="fm-remark__status">
        {{ $t("files.meta.saving") }}
      </span>
      <span v-else-if="status === 'error'" class="fm-remark__status is-error">
        {{ $t("files.meta.saveFailed") }}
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

.fm-remark__input.is-readonly {
  background: var(--sc-surface-variant);
  color: var(--sc-on-surface-variant);
  resize: none;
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

.fm-remark__status.is-error {
  color: var(--sc-error);
}
</style>
