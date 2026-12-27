<!-- 桌面端文件备注编辑器：只读展示 / 多行编辑 / 字数统计 / 保存取消。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import { ref, watch } from "vue";
import { loadFileRemark, saveFileRemark } from "@/composables/useFileMeta";
import { t } from "@/i18n";
import { toastError, toastSuccess } from "@/composables/useToast";
import { errorText } from "@/utils/format";

const props = defineProps({
  resId: { type: [String, Number], default: "" },
  /** 外部只读展示（嵌入信息栏时可直接传值，跳过加载）。 */
  remark: { type: String, default: null },
});
const emit = defineEmits(["saved"]);

const loading = ref(false);
const busy = ref(false);
const editing = ref(false);
const value = ref("");
const original = ref("");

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

function startEdit() {
  editing.value = true;
}

function cancel() {
  value.value = original.value;
  editing.value = false;
}

async function save() {
  if (!props.resId || busy.value) {
    return;
  }
  busy.value = true;
  try {
    await saveFileRemark(props.resId, value.value);
    original.value = value.value;
    editing.value = false;
    toastSuccess(t("common.state.saved"));
    emit("saved", value.value);
  } catch (e) {
    toastError(errorText(e));
  } finally {
    busy.value = false;
  }
}

watch(() => [props.resId, props.remark], load, { immediate: true });
</script>

<template>
  <div class="fm-remark">
    <div class="fm-remark__head">
      <span class="fm-remark__title">{{ $t("files.meta.remark") }}</span>
      <ScButton v-if="!editing && resId" variant="text" @click="startEdit">
        {{ $t("common.action.edit") }}
      </ScButton>
    </div>

    <div v-if="loading" class="fm-remark__hint">{{ $t("common.state.loading") }}</div>
    <template v-else-if="editing">
      <textarea
        v-model="value"
        class="fm-remark__input"
        rows="4"
        :placeholder="$t('files.meta.remarkPlaceholder')"
      />
      <div class="fm-remark__foot">
        <span class="fm-remark__hint">{{ $t("files.meta.charCount", { count: value.length }) }}</span>
        <div class="fm-remark__actions">
          <ScButton @click="cancel">{{ $t("common.action.cancel") }}</ScButton>
          <ScButton type="primary" :disabled="busy" @click="save">{{ $t("common.action.save") }}</ScButton>
        </div>
      </div>
    </template>
    <p v-else class="fm-remark__value">{{ value || $t("files.meta.noRemark") }}</p>
  </div>
</template>

<style scoped>
.fm-remark {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.fm-remark__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.fm-remark__title {
  font-size: 14px;
  font-weight: 600;
}

.fm-remark__value {
  margin: 0;
  color: var(--sc-on-surface);
  font-size: 13px;
  line-height: 1.5;
  white-space: pre-wrap;
}

.fm-remark__hint {
  color: var(--sc-on-surface-hint);
  font-size: 12px;
}

.fm-remark__input {
  width: 100%;
  padding: 8px 10px;
  border: 1px solid var(--sc-outline);
  border-radius: 6px;
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  font: inherit;
  font-size: 13px;
  resize: vertical;
}

.fm-remark__foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.fm-remark__actions {
  display: flex;
  gap: 8px;
}
</style>
