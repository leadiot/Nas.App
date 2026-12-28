<!-- 桌面端文件级标签编辑器：打开即展示已打标签，关闭按钮直接移除；输入与添加使用 ScInputGroup。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScInput from "@/components/ScInput.vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
import { computed, nextTick, ref, watch } from "vue";
import {
  attachTag,
  detachTags,
  loadBatchFileTags,
  loadTagDict,
} from "@/composables/useFileMeta";
import { toastError } from "@/composables/useToast";
import { errorText } from "@/utils/format";

const props = defineProps({
  resIds: { type: Array, default: () => [] },
  /** 图片分析产生的只读自动标签，形如 [{ namec }]。 */
  autoTags: { type: Array, default: () => [] },
  /** 独立弹层内已有标题时隐藏区块标题。 */
  showTitle: { type: Boolean, default: true },
});
const emit = defineEmits(["changed"]);

/** 快速标签最多平铺的个数，超出以提示文案引导输入关键字缩小范围。 */
const QUICK_TAG_LIMIT = 10;

const loading = ref(false);
const busy = ref(false);
const dict = ref([]);
const byId = ref({});
const union = ref([]);
const keyword = ref("");
const inputRef = ref(null);

const ids = computed(() => [...new Set(props.resIds.map(String).filter(Boolean))]);
/** 单文件才展示「已添加标签」；批量打标只提供输入与快速标签，避免误以为展示的是交集。 */
const single = computed(() => ids.value.length === 1);
const assignedIds = computed(() =>
  new Set(union.value.map((tag) => String(tag.tag_id ?? tag.tagId))),
);
const matchedSuggestions = computed(() => {
  const key = keyword.value.trim().toLowerCase();
  const assigned = single.value ? assignedIds.value : new Set();
  return dict.value.filter(
    (tag) =>
      !assigned.has(String(tag.id)) &&
      (!key || tag.namec.toLowerCase().includes(key)),
  );
});
const suggestions = computed(() => matchedSuggestions.value.slice(0, QUICK_TAG_LIMIT));
const hiddenSuggestionCount = computed(() =>
  Math.max(0, matchedSuggestions.value.length - QUICK_TAG_LIMIT),
);

/** silent=true 时保留现有 chips 布局，待响应返回后一次性替换数据，避免增删标签时闪动。 */
async function load(silent = false) {
  if (!ids.value.length) {
    union.value = [];
    byId.value = {};
    return;
  }
  if (!silent) {
    loading.value = true;
  }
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
    if (!silent) {
      loading.value = false;
    }
  }
}

function refsForTag(tagId) {
  return ids.value.flatMap((resId) =>
    (byId.value[resId] ?? []).filter(
      (ref) => String(ref.tag_id ?? ref.tagId) === String(tagId),
    ),
  );
}

/** 添加后（含通过快速标签添加）把焦点交回输入框，方便连续打标。 */
function focusInput() {
  nextTick(() => inputRef.value?.$el?.querySelector("input")?.focus());
}

async function addTag(tag) {
  if (busy.value) {
    return;
  }
  busy.value = true;
  try {
    await attachTag(ids.value, tag, byId.value);
    keyword.value = "";
    await load(true);
    emit("changed");
  } catch (e) {
    toastError(errorText(e));
  } finally {
    busy.value = false;
    focusInput();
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

/** 关闭即解除关联，仅改元数据，不删除标签字典或原文件。 */
async function removeTag(tag) {
  const refs = refsForTag(tag.tag_id);
  if (!refs.length || busy.value) {
    return;
  }
  busy.value = true;
  try {
    await detachTags(refs);
    await load(true);
    emit("changed");
  } catch (e) {
    toastError(errorText(e));
  } finally {
    busy.value = false;
  }
}

watch(() => props.resIds.join(","), () => load(), { immediate: true });
</script>

<template>
  <div class="fm-tags">
    <div v-if="showTitle" class="fm-tags__title">{{ $t("files.meta.tags") }}</div>

    <section v-if="single" class="fm-tags__section">
      <h4 class="fm-tags__label">{{ $t("files.meta.assignedTags") }}</h4>
      <div v-if="loading" class="fm-tags__hint">{{ $t("common.state.loading") }}</div>
      <div v-else class="fm-tags__chips">
        <span v-for="tag in union" :key="tag.tag_id" class="fm-chip">
          <ScIcon name="label" :size="14" />
          <span class="fm-chip__name">{{ tag.namec }}</span>
          <button
            type="button"
            class="fm-chip__remove"
            :disabled="busy"
            :aria-label="$t('files.meta.removeTag')"
            :title="$t('files.meta.removeTag')"
            @click="removeTag(tag)"
          >
            <ScIcon name="close" :size="14" />
          </button>
        </span>
        <span v-for="(tag, index) in autoTags" :key="`auto-${index}`" class="fm-chip fm-chip--auto">
          {{ tag.namec }}
          <span class="fm-chip__auto">{{ $t("files.meta.autoTag") }}</span>
        </span>
        <span v-if="!union.length && !autoTags.length" class="fm-tags__hint">
          {{ $t("files.meta.noTags") }}
        </span>
      </div>
    </section>

    <section class="fm-tags__section">
      <h4 class="fm-tags__label">{{ $t("files.meta.addTagTitle") }}</h4>
      <form class="fm-tags__add" @submit.prevent="addByInput">
        <ScInputGroup class="fm-tags__group">
          <ScInput
            ref="inputRef"
            v-model="keyword"
            class="fm-tags__input"
            :placeholder="$t('files.meta.tagPlaceholder')"
            :disabled="busy"
            clearable
          />
          <ScButton
            type="primary"
            native-type="submit"
            icon
            class="fm-tags__add-btn"
            :disabled="busy || !keyword.trim()"
            :title="$t('files.meta.addTag')"
            :aria-label="$t('files.meta.addTag')"
          >
            <ScIcon name="add" :size="16" />
          </ScButton>
        </ScInputGroup>
      </form>
      <div v-if="suggestions.length" class="fm-tags__suggest">
        <span class="fm-tags__suggest-label">{{ $t("files.meta.existingTags") }}</span>
        <div class="fm-tags__suggest-list">
          <button
            v-for="tag in suggestions"
            :key="tag.id"
            type="button"
            class="fm-tags__suggest-item"
            :disabled="busy"
            @click="addTag(tag)"
          >
            <ScIcon name="add" :size="14" />
            {{ tag.namec }}
          </button>
        </div>
        <span v-if="hiddenSuggestionCount" class="fm-tags__suggest-more">
          {{ $t("files.meta.moreTags", { count: hiddenSuggestionCount }) }}
        </span>
      </div>
    </section>
  </div>
</template>

<style scoped>
.fm-tags {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.fm-tags__title {
  font-size: 14px;
  font-weight: 600;
}

.fm-tags__section {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.fm-tags__label {
  margin: 0;
  color: var(--sc-on-surface-variant);
  font-size: 12px;
  font-weight: 600;
}

.fm-tags__chips {
  display: flex;
  flex-wrap: wrap;
  align-content: flex-start;
  gap: 8px;
  min-height: 32px;
  /* 标签过多时列表内滚动，避免撑开标签对话框 */
  max-height: 160px;
  overflow-y: auto;
  padding: 8px;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-sm);
  background: var(--sc-surface-variant);
}

.fm-chip {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 4px 6px 4px 8px;
  border: 1px solid var(--sc-primary-border);
  border-radius: 14px;
  background: var(--sc-primary-soft);
  color: var(--sc-primary-strong);
  font-size: 12px;
}

.fm-chip__name {
  max-width: 160px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.fm-chip--auto {
  padding: 4px 8px;
  border-color: var(--sc-outline);
  background: var(--sc-surface);
  color: var(--sc-on-surface-variant);
}

.fm-chip__auto {
  opacity: 0.7;
}

.fm-chip__remove {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 18px;
  height: 18px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: inherit;
  cursor: pointer;
  opacity: 0.75;
}

.fm-chip__remove:hover {
  background: var(--sc-hover);
  opacity: 1;
}

.fm-chip__remove:disabled {
  cursor: not-allowed;
  opacity: 0.4;
}

.fm-tags__hint {
  color: var(--sc-on-surface-hint);
  font-size: 12px;
}

.fm-tags__add {
  width: 100%;
}

.fm-tags__group {
  display: flex;
  width: 100%;
}

.fm-tags__group :deep(.sc-input) {
  flex: 1;
}

/* 图标按钮与输入框等高，提高特异性避免被 ScButton 的 --icon 规则覆盖 */
.fm-tags__group :deep(.fm-tags__add-btn) {
  width: 32px;
  min-width: 32px;
  height: 32px;
  min-height: 32px;
}

.fm-tags__suggest {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.fm-tags__suggest-label {
  color: var(--sc-on-surface-hint);
  font-size: 12px;
}

.fm-tags__suggest-list {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.fm-tags__suggest-item {
  display: inline-flex;
  align-items: center;
  gap: 2px;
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

.fm-tags__suggest-item:disabled {
  cursor: not-allowed;
  opacity: 0.5;
}

.fm-tags__suggest-more {
  color: var(--sc-on-surface-hint);
  font-size: 12px;
}
</style>
