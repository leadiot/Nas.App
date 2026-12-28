/**
 * 笔记视图
 */
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
import ScPopupMenu from "@/components/ScPopupMenu.vue";
import ScSelect from "@/components/ScSelect.vue";
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import ScDialog from "@/components/ScDialog.vue";
import ScPage from "@/components/ScPage.vue";
import { noteDelete, noteGet, noteList, noteSave, noteSync } from "@/api";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { NOTE_TYPE } from "@/enums";
import { errorText } from "@/utils/format";
import MarkdownEditor from "./MarkdownEditor.vue";
import PlainTextEditor from "./PlainTextEditor.vue";
import RichTextEditor from "./RichTextEditor.vue";

const SAVE_STATE = {
  saved: "common.state.saved",
  unsaved: "app.notes.unsaved",
  saving: "common.state.saving",
};

const notes = ref([]);
const keyword = ref("");
const loading = ref(false);
const error = ref("");
const current = ref(null);
const title = ref("");
const content = ref("");
// 便签内容类型：1 纯文本 / 2 HTML / 3 Markdown，决定编辑器形态
const types = ref(NOTE_TYPE.TEXT);
const folder = ref("");
const priority = ref(0);
const pinned = ref(false);
const archived = ref(false);
const showArchived = ref(false);
const saveState = ref("");
const pendingDelete = ref(null);

/** HTML 转纯文本，用于字数/行数统计，避免把标签算进去。 */
function htmlToPlainText(value) {
  const div = document.createElement("div");
  div.innerHTML = value ?? "";
  return (div.textContent || div.innerText || "").replace(/\u00a0/g, " ");
}

const plainContent = computed(() =>
  types.value === NOTE_TYPE.HTML ? htmlToPlainText(content.value) : content.value,
);

const syncing = ref(false);
const notice = ref("");
usePageToast({ error, notice });

let saveTimer = null;
let saving = false;

const visibleNotes = computed(() =>
  showArchived.value ? notes.value : notes.value.filter((note) => !note.archived),
);
const charCount = computed(() => plainContent.value.length);
const lineCount = computed(() => (plainContent.value ? plainContent.value.split("\n").length : 1));
const dirty = computed(
  () => saveState.value === SAVE_STATE.unsaved || saveState.value === SAVE_STATE.saving,
);

function formatTime(value) {
  if (!value) {
    return "";
  }

  const date = new Date(Number(value));
  const now = new Date();
  if (date.toDateString() === now.toDateString()) {
    return date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  }

  return date.toLocaleDateString([], { month: "2-digit", day: "2-digit" });
}

function displayTitle(note) {
  return note.title || t("app.notes.untitled");
}

/** 归一化便签类型，非法值按纯文本处理。 */
function normalizeNoteType(value) {
  const type = Number(value);
  return type === NOTE_TYPE.HTML || type === NOTE_TYPE.MARKDOWN ? type : NOTE_TYPE.TEXT;
}

/** 便签类型变更：仅标记脏，保存时落库；编辑器按类型自动切换。 */
function onTypeChange() {
  markDirty();
}

/** HTML 编辑器内容回写。 */
function onContentUpdate(value) {
  content.value = value;
  markDirty();
}

/** 把详情同步到编辑器字段。 */
function applyDetail(detail) {
  current.value = detail;
  title.value = detail.title;
  content.value = detail.content;
  types.value = normalizeNoteType(detail.types);
  folder.value = detail.folder || "";
  priority.value = detail.priority ?? 0;
  pinned.value = Boolean(detail.pinned);
  archived.value = Boolean(detail.archived);
  saveState.value = "";
}

async function load(keepId = "") {
  loading.value = true;
  error.value = "";

  try {
    notes.value = await noteList(keyword.value.trim());
  } catch (e) {
    error.value = errorText(e);
    notes.value = [];
  } finally {
    loading.value = false;
  }

  if (keepId) {
    const matched = notes.value.find((item) => item.id === keepId);
    if (matched) {
      current.value = matched;
    }
  }
}

async function selectNote(note) {
  if (current.value?.id === note.id) {
    return;
  }

  await flushSave();

  try {
    const detail = await noteGet(note.id);
    if (!detail) {
      error.value = t("app.notes.notFound");
      await load();
      return;
    }

    applyDetail(detail);
    error.value = "";
  } catch (e) {
    error.value = errorText(e);
  }
}

async function createNote() {
  await flushSave();

  try {
    const saved = await noteSave({
      title: t("app.notes.untitled"),
      content: "",
      types: NOTE_TYPE.TEXT,
    });
    await load(saved.id);
    applyDetail(saved);
    saveState.value = SAVE_STATE.saved;
  } catch (e) {
    error.value = errorText(e);
  }
}

function markDirty() {
  if (!current.value) {
    return;
  }

  saveState.value = SAVE_STATE.unsaved;
  if (saveTimer) {
    clearTimeout(saveTimer);
  }
  saveTimer = setTimeout(saveNow, 800);
}

async function saveNow() {
  if (saveTimer) {
    clearTimeout(saveTimer);
    saveTimer = null;
  }
  if (!current.value || saving) {
    return;
  }

  saving = true;
  saveState.value = SAVE_STATE.saving;

  try {
    const saved = await noteSave({
      id: current.value.id,
      types: types.value,
      title: title.value,
      content: content.value,
      folder: folder.value,
      source: current.value.source,
      color: current.value.color,
      reminderTime: current.value.reminderTime,
      resId: current.value.resId,
      priority: priority.value,
      pinned: pinned.value,
      archived: archived.value,
    });

    current.value = { ...current.value, ...saved, title: title.value, content: content.value };
    saveState.value = SAVE_STATE.saved;
    error.value = "";
    await load(saved.id);
  } catch (e) {
    saveState.value = SAVE_STATE.unsaved;
    error.value = errorText(e);
  } finally {
    saving = false;
  }
}

async function flushSave() {
  if (dirty.value) {
    await saveNow();
  }
}

function requestDelete(note) {
  pendingDelete.value = note;
}

async function confirmDelete() {
  const note = pendingDelete.value;
  if (!note) {
    return;
  }

  try {
    await noteDelete([note.id]);
    pendingDelete.value = null;
    if (current.value?.id === note.id) {
      current.value = null;
      title.value = "";
      content.value = "";
      saveState.value = "";
    }
    await load();
  } catch (e) {
    error.value = errorText(e);
  }
}

function search() {
  load(current.value?.id ?? "");
}

const moreItems = computed(() => [
  { key: "create", labelKey: "app.notes.create" },
  { key: "divider", divider: true },
  { key: "sync", labelKey: "common.action.sync", disabled: syncing.value || loading.value },
  { key: "showArchived", labelKey: "app.notes.showArchived" },
]);
function onMore(key) {
  if (key === "create") createNote();
  else if (key === "sync") syncRemote();
  else if (key === "showArchived") showArchived.value = !showArchived.value;
}

/** 手动与远端同步：先上传本地较新便签，再拉取远端较新便签。 */
async function syncRemote() {
  if (syncing.value) {
    return;
  }

  await flushSave();

  syncing.value = true;
  error.value = "";
  notice.value = "";

  try {
    const result = await noteSync();
    notice.value = t("common.message.syncResult", {
      upload: result.uploaded,
      download: result.downloaded,
      failed: result.failed,
    });

    const keepId = current.value?.id ?? "";
    await load(keepId);
    if (keepId) {
      const detail = await noteGet(keepId);
      if (detail) {
        applyDetail(detail);
      }
    }
  } catch (e) {
    error.value = errorText(e);
  } finally {
    syncing.value = false;
  }
}

onMounted(async () => {
  await load();
  if (visibleNotes.value.length > 0) {
    await selectNote(visibleNotes.value[0]);
  }
});

onBeforeUnmount(() => {
  if (saveTimer) {
    clearTimeout(saveTimer);
    saveTimer = null;
  }
  if (dirty.value) {
    saveNow();
  }
});
</script>

<template>
  <ScPage layout="fill" :title="$t('menu.app.notes')" :description="$t('app.notes.description')">
    <template #actions>
      <ScInputGroup>
        <input
          v-model="keyword"
          class="input"
          type="search"
          :placeholder="$t('app.notes.searchPlaceholder')"
          @keyup.enter="search"
        />
        <ScButton :disabled="loading" @click="search">{{ $t("common.action.search") }}</ScButton>
      </ScInputGroup>
      <ScButton icon :title="$t('common.action.refresh')" :aria-label="$t('common.action.refresh')" :disabled="loading" @click="search">
        <ScIcon name="refresh" />
      </ScButton>
      <ScPopupMenu :items="moreItems" align="end" @select="onMore" />
    </template>

    <div class="note-layout" tabindex="-1" @keydown.ctrl.s.prevent="saveNow" @keydown.ctrl.n.prevent="createNote">
      <aside class="note-list">

        <div class="note-items">
          <p v-if="loading" class="note-empty">{{ $t("common.state.loading") }}</p>
          <p v-else-if="visibleNotes.length === 0" class="note-empty">{{ $t("app.notes.empty") }}</p>
          <template v-else>
            <button
              v-for="note in visibleNotes"
              :key="note.id"
              type="button"
              class="note-item"
              :class="{ active: current?.id === note.id }"
              @click="selectNote(note)"
            >
              <span class="note-item-head">
                <span class="note-item-title">{{ displayTitle(note) }}</span>
                <span class="note-item-time">{{ formatTime(note.updateTime) }}</span>
              </span>
              <span class="note-item-summary">
                <span v-if="note.pinned" class="note-tag">{{ $t("app.notes.pinned") }}</span>
                <span v-if="note.archived" class="note-tag">{{ $t("app.notes.archivedTag") }}</span>
                <span v-if="note.syncHandle === 1" class="note-tag unsynced">{{ $t("app.notes.unsynced") }}</span>
                <span class="note-item-preview">{{ note.preview || $t("app.notes.emptySummary") }}</span>
              </span>
              <span class="note-item-delete" :title="$t('common.action.delete')" @click.stop="requestDelete(note)">×</span>
            </button>
          </template>
        </div>
        <p class="note-count">{{ $t("app.notes.count", { count: visibleNotes.length }) }}</p>
      </aside>

      <section v-if="current" class="note-editor">
        <input v-model="title" class="note-title" :placeholder="$t('app.notes.titlePlaceholder')" @input="markDirty" />
        <div class="note-meta">
          <ScSelect v-model.number="types" class="input note-type" @change="onTypeChange">
            <option :value="NOTE_TYPE.TEXT">{{ $t("app.notes.typeText") }}</option>
            <option :value="NOTE_TYPE.HTML">{{ $t("app.notes.typeHtml") }}</option>
            <option :value="NOTE_TYPE.MARKDOWN">{{ $t("app.notes.typeMarkdown") }}</option>
          </ScSelect>
          <input
            v-model="folder"
            class="input note-folder"
            :placeholder="$t('common.resource.folder')"
            @input="markDirty"
          />
          <ScSelect v-model.number="priority" class="input note-priority" @change="markDirty">
            <option :value="0">{{ $t("app.notes.priorityNormal") }}</option>
            <option :value="1">{{ $t("app.notes.priorityImportant") }}</option>
            <option :value="2">{{ $t("app.notes.priorityUrgent") }}</option>
          </ScSelect>
          <label class="note-check">
            <input v-model="pinned" type="checkbox" @change="markDirty" />
            {{ $t("app.notes.pinned") }}
          </label>
          <label class="note-check">
            <input v-model="archived" type="checkbox" @change="markDirty" />
            {{ $t("app.notes.archived") }}
          </label>
        </div>
        <!-- 纯文本：无格式工具栏 -->
        <PlainTextEditor
          v-if="types === NOTE_TYPE.TEXT"
          :model-value="content"
          :placeholder="$t('app.notes.contentPlaceholder')"
          @update:model-value="onContentUpdate"
        />
        <!-- Markdown：源码编辑 + 工具栏 + 预览切换 -->
        <MarkdownEditor
          v-else-if="types === NOTE_TYPE.MARKDOWN"
          :model-value="content"
          :placeholder="$t('app.notes.contentPlaceholder')"
          @update:model-value="onContentUpdate"
        />
        <!-- HTML：富文本编辑器（所见即所得） -->
        <RichTextEditor
          v-else
          :model-value="content"
          :placeholder="$t('app.notes.contentPlaceholder')"
          @update:model-value="onContentUpdate"
        />
        <div class="note-status">
          <span>{{ $t("app.notes.stats", { chars: charCount, lines: lineCount }) }}</span>
          <span class="note-status-right">
            <span v-if="saveState" :class="{ dirty }">{{ $t(saveState) }}</span>
            <span class="note-hint">{{ $t("app.notes.shortcuts") }}</span>
          </span>
        </div>
      </section>

      <section v-else class="note-placeholder">
        <p>{{ $t("app.notes.placeholder") }}</p>
      </section>
    </div>

    <ScDialog :open="!!pendingDelete" :title="$t('app.notes.deleteTitle')" @close="pendingDelete = null">
      <p class="dialog-text">{{ $t("common.message.deleteConfirmIrreversible", { name: displayTitle(pendingDelete) }) }}</p>
      <template #actions>
        <ScButton @click="pendingDelete = null">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="danger" @click="confirmDelete">{{ $t("common.action.delete") }}</ScButton>
      </template>
    </ScDialog>
  </ScPage>
</template>

<style scoped>

.note-layout {
  display: flex;
  flex: 1;
  gap: 16px;
  min-height: 0;
  outline: none;
}

.note-list {
  display: flex;
  flex-direction: column;
  width: 280px;
  flex: none;
  border: 1px solid var(--sc-outline);
  border-radius: 8px;
  background: var(--sc-surface);
  overflow: hidden;
}

.note-items {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  scrollbar-width: none;
}

.note-items::-webkit-scrollbar {
  display: none;
}

.note-empty {
  padding: 24px 12px;
  text-align: center;
  font-size: 13px;
  color: var(--sc-on-surface-hint);
}

.note-item {
  position: relative;
  display: flex;
  flex-direction: column;
  gap: 4px;
  width: 100%;
  padding: 10px 30px 10px 12px;
  border: none;
  border-bottom: 1px solid var(--sc-outline);
  background: transparent;
  text-align: left;
  cursor: pointer;
}

.note-item:hover {
  background: var(--hover);
}

.note-item.active {
  background: var(--sc-primary-soft);
}

.note-item-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.note-item-title {
  overflow: hidden;
  font-size: 13px;
  font-weight: 600;
  color: var(--sc-on-surface);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.note-item-time {
  flex: none;
  font-size: 11px;
  color: var(--sc-on-surface-hint);
}

.note-item-summary {
  display: flex;
  align-items: center;
  gap: 4px;
  overflow: hidden;
  font-size: 12px;
  color: var(--sc-on-surface-hint);
}

.note-item-preview {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.note-tag {
  flex: none;
  padding: 0 4px;
  border-radius: 3px;
  background: var(--sc-primary-soft);
  color: var(--sc-primary);
  font-size: 10px;
  line-height: 16px;
}

.note-tag.unsynced {
  background: var(--notice-bg);
  color: var(--notice-text);
}

.note-toggle,
.note-check {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-size: 12px;
  color: var(--sc-on-surface-hint);
  cursor: pointer;
}

.note-item-delete {
  position: absolute;
  top: 8px;
  right: 8px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 18px;
  height: 18px;
  border-radius: 4px;
  color: var(--sc-on-surface-hint);
  font-size: 14px;
  line-height: 1;
  opacity: 0;
}

.note-item:hover .note-item-delete {
  opacity: 1;
}

.note-item-delete:hover {
  background: var(--sc-error-soft);
  color: var(--sc-error);
}

.note-count {
  padding: 8px 12px;
  border-top: 1px solid var(--sc-outline);
  font-size: 12px;
  color: var(--sc-on-surface-hint);
}

.note-editor {
  display: flex;
  flex: 1;
  min-width: 0;
  flex-direction: column;
  border: 1px solid var(--sc-outline);
  border-radius: 8px;
  background: var(--sc-surface);
  overflow: hidden;
}

.note-title {
  height: 48px;
  padding: 0 16px;
  border: none;
  border-bottom: 1px solid var(--sc-outline);
  background: transparent;
  color: var(--sc-on-surface);
  font-size: 16px;
  font-weight: 600;
  outline: none;
}

.note-meta {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px 16px;
  border-bottom: 1px solid var(--sc-outline);
}

.note-folder {
  width: 140px;
}

.note-priority {
  width: 96px;
}

.note-type {
  width: 112px;
}

.note-status {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 8px 16px;
  border-top: 1px solid var(--sc-outline);
  font-size: 12px;
  color: var(--sc-on-surface-hint);
}

.note-status-right {
  display: flex;
  align-items: center;
  gap: 12px;
}

.note-status .dirty {
  color: var(--notice-text);
}

.note-hint {
  color: var(--sc-on-surface-hint);
}

.note-placeholder {
  display: flex;
  flex: 1;
  align-items: center;
  justify-content: center;
  border: 1px dashed var(--sc-outline);
  border-radius: 8px;
  color: var(--sc-on-surface-hint);
  font-size: 13px;
}

.dialog-text {
  margin: 0 0 16px;
  font-size: 13px;
  color: var(--sc-on-surface-hint);
  word-break: break-all;
}
</style>
