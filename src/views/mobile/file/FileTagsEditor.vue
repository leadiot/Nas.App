<!-- 移动端文件级标签编辑器：chip + 快捷标签 + 字典管理，交互按移动平台独立实现。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScIcon from "@/components/ScIcon.vue";
import { computed, ref, watch } from "vue";
import {
  attachTag,
  createTag,
  deleteTag,
  detachTags,
  loadBatchFileTags,
  loadTagDict,
  renameTag,
} from "@/composables/useFileMeta";
import { t } from "@/i18n";
import { toastError, toastSuccess } from "@/composables/useToast";
import { errorText } from "@/utils/format";

const props = defineProps({
  resIds: { type: Array, default: () => [] },
  autoTags: { type: Array, default: () => [] },
});
const emit = defineEmits(["changed"]);

const loading = ref(false);
const busy = ref(false);
const dict = ref([]);
const byId = ref({});
const union = ref([]);
const keyword = ref("");
const dictOpen = ref(false);
const dictDialog = ref(null);
const dictForm = ref({ id: "", namec: "" });

const ids = computed(() => [...new Set(props.resIds.map(String).filter(Boolean))]);

async function load() {
  if (!ids.value.length) {
    return;
  }
  loading.value = true;
  try {
    const [tags, batch] = await Promise.all([
      loadTagDict().catch(() => []),
      loadBatchFileTags(ids.value),
    ]);
    dict.value = Array.isArray(tags) ? tags : [];
    byId.value = batch.byId;
    union.value = batch.union;
  } catch (e) {
    toastError(errorText(e));
  } finally {
    loading.value = false;
  }
}

function refsForTag(tagId) {
  return ids.value.flatMap((resId) =>
    (byId.value[resId] ?? []).filter((ref) => String(ref.tag_id) === String(tagId)),
  );
}

async function addTag(tag) {
  if (busy.value) {
    return;
  }
  busy.value = true;
  try {
    await attachTag(ids.value, tag, byId.value);
    keyword.value = "";
    await load();
    emit("changed");
  } catch (e) {
    toastError(errorText(e));
  } finally {
    busy.value = false;
  }
}

async function addByInput() {
  const name = keyword.value.trim();
  if (!name) {
    return;
  }
  const existing = dict.value.find((tag) => tag.namec === name);
  await addTag(existing ?? { namec: name });
}

async function removeTag(tag) {
  const refs = refsForTag(tag.tag_id);
  if (!refs.length) {
    return;
  }
  busy.value = true;
  try {
    await detachTags(refs);
    await load();
    emit("changed");
  } catch (e) {
    toastError(errorText(e));
  } finally {
    busy.value = false;
  }
}

function openDictCreate() {
  dictForm.value = { id: "", namec: "" };
  dictDialog.value = "edit";
}

function openDictEdit(tag) {
  dictForm.value = { id: tag.id, namec: tag.namec };
  dictDialog.value = "edit";
}

function openDictDelete(tag) {
  dictForm.value = { id: tag.id, namec: tag.namec };
  dictDialog.value = "delete";
}

async function saveDict() {
  const name = dictForm.value.namec.trim();
  if (!name) {
    return;
  }
  busy.value = true;
  try {
    if (dictForm.value.id) {
      await renameTag(dictForm.value.id, name);
    } else {
      await createTag(name);
    }
    dictDialog.value = null;
    toastSuccess(t("common.state.saved"));
    await load();
  } catch (e) {
    toastError(errorText(e));
  } finally {
    busy.value = false;
  }
}

async function confirmDeleteDict() {
  busy.value = true;
  try {
    await deleteTag([String(dictForm.value.id)]);
    dictDialog.value = null;
    await load();
    emit("changed");
  } catch (e) {
    toastError(errorText(e));
  } finally {
    busy.value = false;
  }
}

watch(() => props.resIds.join(","), load, { immediate: true });
</script>

<template>
  <div class="mf-tags">
    <div class="mf-tags__head">
      <span class="mf-tags__title">{{ $t("files.meta.tags") }}</span>
      <button type="button" class="mf-tags__manage" @click="dictOpen = !dictOpen">
        {{ $t("files.meta.manageTags") }}
      </button>
    </div>

    <div v-if="dictOpen" class="mf-tags__dict">
      <div v-for="tag in dict" :key="tag.id" class="mf-tags__dict-row">
        <span class="mf-tags__dict-name">{{ tag.namec }} ({{ tag.qty }})</span>
        <button type="button" @click="openDictEdit(tag)">{{ $t("common.action.edit") }}</button>
        <button type="button" @click="openDictDelete(tag)">{{ $t("common.action.delete") }}</button>
      </div>
      <ScButton @click="openDictCreate">{{ $t("files.meta.newTag") }}</ScButton>
    </div>

    <div v-if="loading" class="mf-tags__hint">{{ $t("common.state.loading") }}</div>
    <div v-else class="mf-tags__chips">
      <span v-for="tag in union" :key="tag.tag_id" class="mf-chip">
        <ScIcon name="label" :size="14" />
        {{ tag.namec }}
        <button type="button" class="mf-chip__remove" :aria-label="$t('files.meta.removeTag')" @click="removeTag(tag)">
          ×
        </button>
      </span>
      <span v-for="(tag, index) in autoTags" :key="`auto-${index}`" class="mf-chip mf-chip--auto">
        {{ tag.namec }}
        <span class="mf-chip__auto">{{ $t("files.meta.autoTag") }}</span>
      </span>
      <span v-if="!union.length && !autoTags.length" class="mf-tags__hint">{{ $t("files.meta.noTags") }}</span>
    </div>

    <div class="mf-tags__add">
      <input
        v-model="keyword"
        class="mf-tags__input"
        :placeholder="$t('files.meta.tagPlaceholder')"
        @keyup.enter="addByInput"
      />
      <ScButton type="primary" :disabled="busy || !keyword.trim()" @click="addByInput">
        {{ $t("files.meta.addTag") }}
      </ScButton>
    </div>

    <div v-if="dict.length" class="mf-tags__suggest">
      <button
        v-for="tag in dict"
        :key="tag.id"
        type="button"
        class="mf-tags__suggest-item"
        @click="addTag(tag)"
      >
        + {{ tag.namec }}
      </button>
    </div>

    <p class="mf-tags__note">{{ $t("files.meta.metaOnly") }}</p>

    <ScDialog :open="!!dictDialog" :title="dictDialog === 'edit' ? (dictForm.id ? $t('files.meta.renameTag') : $t('files.meta.newTag')) : $t('files.meta.deleteTag')" @close="dictDialog = null">
      <label v-if="dictDialog === 'edit'" class="mf-tags__field">
        <span>{{ $t("files.meta.tagName") }}</span>
        <input v-model="dictForm.namec" class="mf-tags__input" @keyup.enter="saveDict" />
      </label>
      <p v-else class="mf-tags__note">{{ $t("files.meta.deleteTagConfirm", { name: dictForm.namec }) }}</p>
      <template #actions>
        <ScButton @click="dictDialog = null">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton v-if="dictDialog === 'edit'" type="primary" :disabled="busy" @click="saveDict">
          {{ $t("common.action.save") }}
        </ScButton>
        <ScButton v-else type="danger" :disabled="busy" @click="confirmDeleteDict">
          {{ $t("common.action.delete") }}
        </ScButton>
      </template>
    </ScDialog>
  </div>
</template>

<style scoped>
.mf-tags {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.mf-tags__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.mf-tags__title {
  font-size: 15px;
  font-weight: 600;
}

.mf-tags__manage {
  padding: 6px 0;
  border: 0;
  background: transparent;
  color: var(--sc-primary);
  font-size: 13px;
}

.mf-tags__chips,
.mf-tags__suggest {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.mf-chip {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  min-height: 32px;
  padding: 4px 10px;
  border: 1px solid var(--sc-primary-border);
  border-radius: 16px;
  background: var(--sc-primary-container);
  color: var(--sc-on-primary-container);
  font-size: 13px;
}

.mf-chip--auto {
  border-color: var(--sc-outline);
  background: var(--sc-surface-variant);
  color: var(--sc-on-surface-variant);
}

.mf-chip__auto {
  opacity: 0.7;
  font-size: 11px;
}

.mf-chip__remove {
  padding: 0 2px;
  border: 0;
  background: transparent;
  color: inherit;
  cursor: pointer;
  font-size: 16px;
}

.mf-tags__hint,
.mf-tags__note {
  margin: 0;
  color: var(--sc-on-surface-hint);
  font-size: 12px;
}

.mf-tags__add {
  display: flex;
  gap: 8px;
}

.mf-tags__input {
  flex: 1;
  min-width: 0;
  min-height: 44px;
  padding: 8px 12px;
  border: 1px solid var(--sc-outline);
  border-radius: 8px;
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  font-size: 15px;
}

.mf-tags__suggest-item {
  min-height: 34px;
  padding: 4px 10px;
  border: 1px solid var(--sc-outline);
  border-radius: 17px;
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  cursor: pointer;
  font-size: 13px;
}

.mf-tags__dict {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 10px;
  border: 1px solid var(--sc-outline);
  border-radius: 8px;
  background: var(--sc-surface-variant);
}

.mf-tags__dict-row {
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: 40px;
}

.mf-tags__dict-name {
  flex: 1;
  font-size: 14px;
}

.mf-tags__dict-row button {
  border: 0;
  background: transparent;
  color: var(--sc-primary);
  font-size: 13px;
}

.mf-tags__field {
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 13px;
}
</style>
