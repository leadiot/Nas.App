/**
 * 笔记视图
 */
<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import DialogShell from "@/components/DialogShell.vue";
import PageShell from "@/components/PageShell.vue";
import { noteDelete, noteGet, noteList, noteSave, noteSync } from "@/api";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { NOTE_TYPE } from "@/enums";
import { errorText } from "@/utils/format";
import { prefixLines, renderMarkdown, wrapSelection } from "@/utils/markdown";
import RichTextEditor from "./RichTextEditor.vue";

const SAVE_STATE = {
  saved: "app.notes.saved",
  unsaved: "app.notes.unsaved",
  saving: "app.notes.saving",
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
// 正文以 Markdown 源码保存，预览只读渲染，不改变存储格式
const previewMode = ref(false);
const contentEl = ref(null);
const renderedContent = computed(() => renderMarkdown(content.value));

/** HTML 转纯文本，用于字数/行数统计，避免把标签算进去。 */
function htmlToPlainText(value) {
  const div = document.createElement("div");
  div.innerHTML = value ?? "";
  return (div.textContent || div.innerText || "").replace(/\u00a0/g, " ");
}

const plainContent = computed(() =>
  types.value === NOTE_TYPE.HTML ? htmlToPlainText(content.value) : content.value,
);

function applyEdit(result) {
  content.value = result.value;
  markDirty();
  nextTick(() => {
    const el = contentEl.value;
    if (!el) {
      return;
    }
    el.focus();
    el.setSelectionRange(result.start, result.end);
  });
}

function wrapInline(before, after) {
  const el = contentEl.value;
  if (!el) {
    return;
  }
  applyEdit(wrapSelection(content.value, el.selectionStart, el.selectionEnd, before, after));
}

function prefixLine(prefix) {
  const el = contentEl.value;
  if (!el) {
    return;
  }
  applyEdit(prefixLines(content.value, el.selectionStart, el.selectionEnd, prefix));
}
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
    notice.value = t("app.notes.syncDone", {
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
  <PageShell :title="$t('app.notes.title')" :description="$t('app.notes.description')">
    <template #actions>
      <button type="button" class="btn btn-primary" @click="createNote">{{ $t("app.notes.create") }}</button>
      <button type="button" class="btn" :disabled="syncing || loading" @click="syncRemote">
        {{ syncing ? $t("app.notes.syncing") : $t("app.notes.sync") }}
      </button>
      <button type="button" class="btn" :disabled="loading" @click="search">{{ $t("common.refresh") }}</button>
      <label class="note-toggle">
        <input v-model="showArchived" type="checkbox" />
        {{ $t("app.notes.showArchived") }}
      </label>
    </template>

    <div class="note-layout" tabindex="-1" @keydown.ctrl.s.prevent="saveNow" @keydown.ctrl.n.prevent="createNote">
      <aside class="note-list">
        <div class="note-search">
          <input
            v-model="keyword"
            class="input"
            :placeholder="$t('app.notes.searchPlaceholder')"
            @keyup.enter="search"
          />
          <button type="button" class="btn" :disabled="loading" @click="search">{{ $t("app.notes.query") }}</button>
        </div>

        <div class="note-items">
          <p v-if="loading" class="note-empty">{{ $t("common.loading") }}</p>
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
              <span class="note-item-delete" :title="$t('common.delete')" @click.stop="requestDelete(note)">×</span>
            </button>
          </template>
        </div>
        <p class="note-count">{{ $t("app.notes.count", { count: visibleNotes.length }) }}</p>
      </aside>

      <section v-if="current" class="note-editor">
        <input v-model="title" class="note-title" :placeholder="$t('app.notes.titlePlaceholder')" @input="markDirty" />
        <div class="note-meta">
          <select v-model.number="types" class="input note-type" @change="onTypeChange">
            <option :value="NOTE_TYPE.TEXT">{{ $t("app.notes.typeText") }}</option>
            <option :value="NOTE_TYPE.HTML">{{ $t("app.notes.typeHtml") }}</option>
            <option :value="NOTE_TYPE.MARKDOWN">{{ $t("app.notes.typeMarkdown") }}</option>
          </select>
          <input
            v-model="folder"
            class="input note-folder"
            :placeholder="$t('app.notes.folderPlaceholder')"
            @input="markDirty"
          />
          <select v-model.number="priority" class="input note-priority" @change="markDirty">
            <option :value="0">{{ $t("app.notes.priorityNormal") }}</option>
            <option :value="1">{{ $t("app.notes.priorityImportant") }}</option>
            <option :value="2">{{ $t("app.notes.priorityUrgent") }}</option>
          </select>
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
        <textarea
          v-if="types === NOTE_TYPE.TEXT"
          v-model="content"
          class="note-content"
          :placeholder="$t('app.notes.contentPlaceholder')"
          spellcheck="false"
          @input="markDirty"
        />
        <!-- Markdown：源码编辑 + 工具栏 + 预览切换 -->
        <template v-else-if="types === NOTE_TYPE.MARKDOWN">
          <div class="note-toolbar">
            <button type="button" class="md-btn" :title="$t('app.notes.mdBold')" @click="wrapInline('**', '**')"><strong>B</strong></button>
            <button type="button" class="md-btn" :title="$t('app.notes.mdItalic')" @click="wrapInline('*', '*')"><em>I</em></button>
            <button type="button" class="md-btn" :title="$t('app.notes.mdStrike')" @click="wrapInline('~~', '~~')"><del>S</del></button>
            <button type="button" class="md-btn" :title="$t('app.notes.mdHeading')" @click="prefixLine('# ')">H</button>
            <button type="button" class="md-btn" :title="$t('app.notes.mdList')" @click="prefixLine('- ')">•</button>
            <button type="button" class="md-btn" :title="$t('app.notes.mdOrdered')" @click="prefixLine('1. ')">1.</button>
            <button type="button" class="md-btn" :title="$t('app.notes.mdQuote')" @click="prefixLine('> ')">❝</button>
            <button type="button" class="md-btn" :title="$t('app.notes.mdCode')" @click="wrapInline('`', '`')">&lt;/&gt;</button>
            <button type="button" class="md-btn" :title="$t('app.notes.mdLink')" @click="wrapInline('[', '](https://)')">🔗</button>
            <span class="md-spacer"></span>
            <button type="button" class="md-btn" @click="previewMode = !previewMode">
              {{ previewMode ? $t("app.notes.mdEdit") : $t("app.notes.mdPreview") }}
            </button>
          </div>
          <textarea
            v-if="!previewMode"
            ref="contentEl"
            v-model="content"
            class="note-content"
            :placeholder="$t('app.notes.contentPlaceholder')"
            spellcheck="false"
            @input="markDirty"
          />
          <div v-else class="md-body note-preview" v-html="renderedContent"></div>
        </template>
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

    <DialogShell :open="!!pendingDelete" :title="$t('app.notes.deleteTitle')" @close="pendingDelete = null">
      <p class="dialog-text">{{ $t("app.notes.deleteConfirm", { name: displayTitle(pendingDelete) }) }}</p>
      <template #actions>
        <button type="button" class="btn" @click="pendingDelete = null">{{ $t("common.cancel") }}</button>
        <button type="button" class="btn btn-danger" @click="confirmDelete">{{ $t("common.delete") }}</button>
      </template>
    </DialogShell>
  </PageShell>
</template>

<style scoped>

.note-layout {
  display: flex;
  gap: 16px;
  height: calc(100vh - 230px);
  min-height: 420px;
  outline: none;
}

.note-list {
  display: flex;
  flex-direction: column;
  width: 280px;
  flex: none;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--panel);
  overflow: hidden;
}

.note-search {
  display: flex;
  gap: 8px;
  padding: 12px;
  border-bottom: 1px solid var(--border);
}

.note-search .input {
  flex: 1;
  min-width: 0;
}

.note-items {
  flex: 1;
  overflow-y: auto;
}

.note-empty {
  padding: 24px 12px;
  text-align: center;
  font-size: 13px;
  color: var(--muted);
}

.note-item {
  position: relative;
  display: flex;
  flex-direction: column;
  gap: 4px;
  width: 100%;
  padding: 10px 30px 10px 12px;
  border: none;
  border-bottom: 1px solid var(--border);
  background: transparent;
  text-align: left;
  cursor: pointer;
}

.note-item:hover {
  background: var(--hover);
}

.note-item.active {
  background: var(--accent-soft);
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
  color: var(--text);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.note-item-time {
  flex: none;
  font-size: 11px;
  color: var(--muted);
}

.note-item-summary {
  display: flex;
  align-items: center;
  gap: 4px;
  overflow: hidden;
  font-size: 12px;
  color: var(--muted);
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
  background: var(--accent-soft);
  color: var(--accent);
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
  color: var(--muted);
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
  color: var(--muted);
  font-size: 14px;
  line-height: 1;
  opacity: 0;
}

.note-item:hover .note-item-delete {
  opacity: 1;
}

.note-item-delete:hover {
  background: var(--danger-soft);
  color: var(--danger);
}

.note-count {
  padding: 8px 12px;
  border-top: 1px solid var(--border);
  font-size: 12px;
  color: var(--muted);
}

.note-editor {
  display: flex;
  flex: 1;
  min-width: 0;
  flex-direction: column;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--panel);
  overflow: hidden;
}

.note-title {
  height: 48px;
  padding: 0 16px;
  border: none;
  border-bottom: 1px solid var(--border);
  background: transparent;
  color: var(--text);
  font-size: 16px;
  font-weight: 600;
  outline: none;
}

.note-meta {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px 16px;
  border-bottom: 1px solid var(--border);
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

.note-content {
  flex: 1;
  min-height: 0;
  padding: 14px 16px;
  border: none;
  background: transparent;
  color: var(--text);
  font-family: inherit;
  font-size: 14px;
  line-height: 1.7;
  outline: none;
  resize: none;
}

.note-status {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 8px 16px;
  border-top: 1px solid var(--border);
  font-size: 12px;
  color: var(--muted);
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
  color: var(--muted);
}

.note-placeholder {
  display: flex;
  flex: 1;
  align-items: center;
  justify-content: center;
  border: 1px dashed var(--border);
  border-radius: 8px;
  color: var(--muted);
  font-size: 13px;
}

.dialog-text {
  margin: 0 0 16px;
  font-size: 13px;
  color: var(--muted);
  word-break: break-all;
}

.note-toolbar {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 2px;
  padding: 4px 10px;
  border-bottom: 1px solid var(--border);
  background: var(--panel-alt);
}

.md-btn {
  min-width: 28px;
  height: 26px;
  padding: 0 6px;
  border: 1px solid transparent;
  border-radius: 5px;
  background: transparent;
  color: var(--text-soft);
  font-size: 12px;
  cursor: pointer;
}

.md-btn:hover {
  background: var(--hover);
  color: var(--text);
}

.md-spacer {
  flex: 1;
}

.note-preview {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 14px 16px;
}
</style>
