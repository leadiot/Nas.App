<!-- 桌面端文件级标签编辑器：支持单文件与批量并集打标、标签字典管理。 -->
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
  /** 图片分析产生的只读自动标签，形如 [{ namec }]。 */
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
const available = computed(() => {
  const key = keyword.value.trim().toLowerCase();
  if (!key) {
    return dict.value;
  }
  return dict.value.filter((tag) => tag.namec.toLowerCase().includes(key));
});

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
  if (existing) {
    await addTag(existing);
    return;
  }
  await addTag({ namec: name });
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
  <div class="fm-tags">
    <div class="fm-tags__head">
      <span class="fm-tags__title">{{ $t("files.meta.tags") }}</span>
      <ScButton variant="text" @click="dictOpen = !dictOpen">
        <ScIcon name="edit" />
        {{ $t("files.meta.manageTags") }}
      </ScButton>
    </div>

    <div v-if="dictOpen" class="fm-tags__dict">
      <div v-for="tag in dict" :key="tag.id" class="fm-tags__dict-row">
        <span class="fm-tags__dict-name">{{ tag.namec }}</span>
        <span class="fm-tags__dict-qty">{{ tag.qty }}</span>
        <ScButton variant="text" icon :aria-label="$t('files.meta.renameTag')" @click="openDictEdit(tag)">
          <ScIcon name="edit" />
        </ScButton>
        <ScButton variant="text" icon :aria-label="$t('files.meta.deleteTag')" @click="openDictDelete(tag)">
          <ScIcon name="delete" />
        </ScButton>
      </div>
      <ScButton @click="openDictCreate">{{ $t("files.meta.newTag") }}</ScButton>
    </div>

    <div v-if="loading" class="fm-tags__hint">{{ $t("common.state.loading") }}</div>
    <div v-else class="fm-tags__chips">
      <span v-for="tag in union" :key="tag.tag_id" class="fm-chip">
        <ScIcon name="label" :size="14" />
        {{ tag.namec }}
        <button
          type="button"
          class="fm-chip__remove"
          :aria-label="$t('files.meta.removeTag')"
          @click="removeTag(tag)"
        >
          ×
        </button>
      </span>
      <span v-for="(tag, index) in autoTags" :key="`auto-${index}`" class="fm-chip fm-chip--auto">
        {{ tag.namec }}
        <span class="fm-chip__auto">{{ $t("files.meta.autoTag") }}</span>
      </span>
      <span v-if="!union.length && !autoTags.length" class="fm-tags__hint">{{ $t("files.meta.noTags") }}</span>
    </div>

    <div class="fm-tags__add">
      <input
        v-model="keyword"
        class="fm-tags__input"
        :placeholder="$t('files.meta.tagPlaceholder')"
        @keyup.enter="addByInput"
      />
      <ScButton type="primary" :disabled="busy || !keyword.trim()" @click="addByInput">
        {{ $t("files.meta.addTag") }}
      </ScButton>
    </div>
    <div v-if="available.length" class="fm-tags__suggest">
      <button
        v-for="tag in available"
        :key="tag.id"
        type="button"
        class="fm-tags__suggest-item"
        @click="addTag(tag)"
      >
        + {{ tag.namec }}
      </button>
    </div>

    <p class="fm-tags__note">{{ $t("files.meta.metaOnly") }}</p>

    <ScDialog :open="!!dictDialog" :title="dictDialog === 'edit' ? (dictForm.id ? $t('files.meta.renameTag') : $t('files.meta.newTag')) : $t('files.meta.deleteTag')" @close="dictDialog = null">
      <label v-if="dictDialog === 'edit'" class="fm-tags__field">
        <span>{{ $t("files.meta.tagName") }}</span>
        <input v-model="dictForm.namec" class="fm-tags__input" @keyup.enter="saveDict" />
      </label>
      <p v-else class="fm-tags__note">{{ $t("files.meta.deleteTagConfirm", { name: dictForm.namec }) }}</p>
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
.fm-tags {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.fm-tags__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.fm-tags__title {
  font-size: 14px;
  font-weight: 600;
}

.fm-tags__chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.fm-chip {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 4px 8px;
  border: 1px solid var(--sc-primary-border);
  border-radius: 14px;
  background: var(--sc-primary-container);
  color: var(--sc-on-primary-container);
  font-size: 12px;
}

.fm-chip--auto {
  border-color: var(--sc-outline);
  background: var(--sc-surface-variant);
  color: var(--sc-on-surface-variant);
}

.fm-chip__auto {
  opacity: 0.7;
}

.fm-chip__remove {
  padding: 0 2px;
  border: 0;
  background: transparent;
  color: inherit;
  cursor: pointer;
  font-size: 14px;
  line-height: 1;
}

.fm-tags__hint {
  color: var(--sc-on-surface-hint);
  font-size: 12px;
}

.fm-tags__add {
  display: flex;
  gap: 8px;
}

.fm-tags__input {
  flex: 1;
  min-width: 0;
  min-height: 36px;
  padding: 6px 10px;
  border: 1px solid var(--sc-outline);
  border-radius: 6px;
  background: var(--sc-surface);
  color: var(--sc-on-surface);
}

.fm-tags__suggest {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.fm-tags__suggest-item {
  padding: 4px 8px;
  border: 1px solid var(--sc-outline);
  border-radius: 12px;
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  cursor: pointer;
  font-size: 12px;
}

.fm-tags__suggest-item:hover {
  border-color: var(--sc-primary-border);
}

.fm-tags__dict {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 10px;
  border: 1px solid var(--sc-outline);
  border-radius: 8px;
  background: var(--sc-surface-variant);
}

.fm-tags__dict-row {
  display: flex;
  align-items: center;
  gap: 6px;
}

.fm-tags__dict-name {
  flex: 1;
  font-size: 13px;
}

.fm-tags__dict-qty {
  color: var(--sc-on-surface-hint);
  font-size: 12px;
}

.fm-tags__field {
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 13px;
}

.fm-tags__note {
  margin: 0;
  color: var(--sc-on-surface-hint);
  font-size: 12px;
}
</style>
