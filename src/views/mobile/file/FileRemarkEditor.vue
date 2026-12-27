<!-- 移动端文件备注编辑器：只读展示 + 多行编辑 + 字数统计 + 保存。 -->
<script setup>
import { ref, watch } from "vue";
import { loadFileRemark, saveFileRemark } from "@/composables/useFileMeta";
import { t } from "@/i18n";
import { toastError, toastSuccess } from "@/composables/useToast";
import { errorText } from "@/utils/format";

const props = defineProps({
  resId: { type: [String, Number], default: "" },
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
  <div class="mf-remark">
    <div class="mf-remark__head">
      <span class="mf-remark__title">{{ $t("files.meta.remark") }}</span>
      <button v-if="!editing && resId" type="button" class="mf-remark__edit" @click="startEdit">
        {{ $t("common.action.edit") }}
      </button>
    </div>

    <div v-if="loading" class="mf-remark__hint">{{ $t("common.state.loading") }}</div>
    <template v-else-if="editing">
      <textarea
        v-model="value"
        class="mf-remark__input"
        rows="4"
        :placeholder="$t('files.meta.remarkPlaceholder')"
      />
      <div class="mf-remark__foot">
        <span class="mf-remark__hint">{{ $t("files.meta.charCount", { count: value.length }) }}</span>
        <div class="mf-remark__actions">
          <button type="button" class="mf-remark__btn" @click="cancel">{{ $t("common.action.cancel") }}</button>
          <button type="button" class="mf-remark__btn mf-remark__btn--primary" :disabled="busy" @click="save">
            {{ $t("common.action.save") }}
          </button>
        </div>
      </div>
    </template>
    <p v-else class="mf-remark__value">{{ value || $t("files.meta.noRemark") }}</p>
  </div>
</template>

<style scoped>
.mf-remark {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.mf-remark__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.mf-remark__title {
  font-size: 15px;
  font-weight: 600;
}

.mf-remark__edit {
  padding: 6px 0;
  border: 0;
  background: transparent;
  color: var(--sc-primary);
  font-size: 14px;
}

.mf-remark__value {
  margin: 0;
  color: var(--sc-on-surface);
  font-size: 14px;
  line-height: 1.5;
  white-space: pre-wrap;
}

.mf-remark__hint {
  color: var(--sc-on-surface-hint);
  font-size: 12px;
}

.mf-remark__input {
  width: 100%;
  min-height: 96px;
  padding: 10px 12px;
  border: 1px solid var(--sc-outline);
  border-radius: 8px;
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  font: inherit;
  font-size: 15px;
}

.mf-remark__foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.mf-remark__actions {
  display: flex;
  gap: 8px;
}

.mf-remark__btn {
  min-height: 36px;
  padding: 0 14px;
  border: 1px solid var(--sc-outline);
  border-radius: 6px;
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  font-size: 14px;
}

.mf-remark__btn--primary {
  border-color: var(--sc-primary);
  background: var(--sc-primary);
  color: var(--sc-on-primary);
}
</style>
