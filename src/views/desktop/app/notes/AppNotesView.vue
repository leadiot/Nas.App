/**
 * 便签工作台：随手速记，打开即写。
 * 默认纯文本，按需切换富文本（HTML）或 Markdown；仅置顶与目录可见，其余兼容字段原样透传。
 */
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
import ScPage from "@/components/ScPage.vue";
import ScPopupMenu from "@/components/ScPopupMenu.vue";
import ScSelect from "@/components/ScSelect.vue";
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import {
  noteCatDelete,
  noteCatList,
  noteCatSave,
  noteDelete,
  noteGet,
  noteList,
  noteSave,
  noteSync,
  getSetting,
  setSetting,
} from "@/api";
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

const PALETTE = ["#6BA8A0", "#D4A574", "#94B98A", "#7D9BB8", "#A79BC4", "#C99996"];
const VIEW_MODE_KEY = "notes.onlyPinned";

const notes = ref([]);
const cats = ref([]);
const keyword = ref("");
const loading = ref(false);
const error = ref("");
const current = ref(null);
const title = ref("");
const content = ref("");
const types = ref(NOTE_TYPE.TEXT);
const catId = ref("0");
const pinned = ref(false);
const onlyPinned = ref(false);
const saveState = ref("");
const pendingDelete = ref(null);
const pendingCatDelete = ref(null);
const folderDialog = ref("");
const folderName = ref("");
const folderColor = ref("");
const folderTarget = ref(null);
const folderAssign = ref(false);
const syncing = ref(false);
const notice = ref("");
usePageToast({ error, notice });

let saveTimer = null;
let saving = false;

const visibleNotes = computed(() =>
  notes.value.filter((note) => !note.archived && (!onlyPinned.value || note.pinned)),
);

function catColor(id) {
  return cats.value.find((cat) => String(cat.nasId) === String(id ?? "0"))?.color || "";
}

function catName(id) {
  return cats.value.find((cat) => String(cat.nasId) === String(id ?? "0"))?.name || "";
}

/** HTML 转纯文本，用于标题、字数统计与格式切换。 */
function htmlToPlainText(value) {
  const div = document.createElement("div");
  div.innerHTML = value ?? "";
  return (div.textContent || div.innerText || "").replace(/\u00a0/g, " ");
}

function escapeHtml(value) {
  return String(value ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

const plainContent = computed(() =>
  types.value === NOTE_TYPE.HTML ? htmlToPlainText(content.value) : content.value,
);

const charCount = computed(() => plainContent.value.length);
const lineCount = computed(() => (plainContent.value ? plainContent.value.split("\n").length : 1));
const dirty = computed(
  () => saveState.value === SAVE_STATE.unsaved || saveState.value === SAVE_STATE.saving,
);

function formatTime(value) {
  if (!value) return "";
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

function normalizeNoteType(value) {
  const type = Number(value);
  return type === NOTE_TYPE.HTML || type === NOTE_TYPE.MARKDOWN ? type : NOTE_TYPE.TEXT;
}

/** 由正文首行自动回填标题，满足服务端必填约束，不额外占用界面。 */
function deriveTitle() {
  const first = plainContent.value
    .replace(/\r/g, "")
    .split("\n")
    .map((line) => line.trim())
    .find(Boolean);
  title.value = Array.from(first || "").slice(0, 256).join("");
}

/** 切换格式时做内容兼容转换，避免标签源码或标记泄漏到另一种形态。 */
function onTypeChange() {
  const next = normalizeNoteType(types.value);
  const prev = normalizeNoteType(current.value?.types ?? NOTE_TYPE.TEXT);
  if (next === prev || !current.value) {
    markDirty();
    return;
  }
  let value = content.value || "";
  if (prev === NOTE_TYPE.HTML && next !== NOTE_TYPE.HTML) {
    value = htmlToPlainText(value);
  } else if (prev !== NOTE_TYPE.HTML && next === NOTE_TYPE.HTML) {
    value = value
      .split(/\r?\n/)
      .map((line) => `<div>${escapeHtml(line) || "<br>"}</div>`)
      .join("");
  }
  content.value = value;
  markDirty();
}

function onContentUpdate(value) {
  content.value = value;
  markDirty();
}

function applyDetail(detail) {
  current.value = detail;
  title.value = detail.title;
  content.value = detail.content;
  types.value = normalizeNoteType(detail.types);
  catId.value = String(detail.catId ?? "0");
  pinned.value = Boolean(detail.pinned);
  saveState.value = "";
}

async function loadCats() {
  try {
    cats.value = await noteCatList();
  } catch (e) {
    error.value = errorText(e);
    cats.value = [];
  }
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
  if (current.value?.id === note.id) return;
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
  if (!current.value) return;
  deriveTitle();
  saveState.value = SAVE_STATE.unsaved;
  if (saveTimer) clearTimeout(saveTimer);
  saveTimer = setTimeout(saveNow, 800);
}

async function saveNow() {
  if (saveTimer) {
    clearTimeout(saveTimer);
    saveTimer = null;
  }
  if (!current.value || saving) return;

  saving = true;
  saveState.value = SAVE_STATE.saving;
  deriveTitle();

  try {
    const saved = await noteSave({
      id: current.value.id,
      types: normalizeNoteType(types.value),
      title: title.value,
      content: content.value,
      catId: catId.value,
      pinned: pinned.value,
      // 以下兼容字段只从原记录透传，界面不暴露编辑入口
      folder: current.value.folder,
      source: current.value.source,
      color: current.value.color,
      reminderTime: current.value.reminderTime,
      sourceId: current.value.sourceId,
      priority: current.value.priority,
      archived: current.value.archived,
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
  if (dirty.value) await saveNow();
}

function requestDelete(note) {
  pendingDelete.value = note;
}

async function confirmDelete() {
  const note = pendingDelete.value;
  if (!note) return;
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

const headerMenu = computed(() => [
  {
    key: "viewAll",
    labelKey: "app.notes.viewAll",
    selected: !onlyPinned.value,
  },
  {
    key: "viewPinned",
    labelKey: "app.notes.viewPinned",
    selected: onlyPinned.value,
  },
  { key: "divider", divider: true },
  { key: "sync", labelKey: "common.action.sync", disabled: syncing.value || loading.value },
  { key: "exportJson", labelKey: "app.notes.exportJson" },
  { key: "exportMd", labelKey: "app.notes.exportMd" },
  { key: "exportTxt", labelKey: "app.notes.exportTxt" },
  { key: "importJson", labelKey: "app.notes.importFile" },
]);

const editorMenu = computed(() => [
  { key: "pinned", labelKey: pinned.value ? "app.notes.unpinned" : "app.notes.pinned" },
  { key: "setFolder", labelKey: "app.notes.setFolder" },
  { key: "manageFolders", labelKey: "app.notes.manageFolders" },
  { key: "divider", divider: true },
  { key: "delete", labelKey: "common.action.delete", danger: true, disabled: !current.value },
]);

async function setViewMode(pinnedOnly) {
  onlyPinned.value = pinnedOnly;
  try {
    await setSetting(VIEW_MODE_KEY, pinnedOnly ? "1" : "0");
  } catch (e) {
    error.value = errorText(e);
  }
}

function onHeaderMenu(key) {
  if (key === "viewAll") setViewMode(false);
  else if (key === "viewPinned") setViewMode(true);
  else if (key === "sync") syncRemote();
  else if (key === "importJson") fileInput.value?.click();
  else if (key.startsWith("export")) exportNotes(key.slice(6).toLowerCase());
}

function onEditorMenu(key) {
  if (key === "pinned" && current.value) {
    pinned.value = !pinned.value;
    markDirty();
  } else if (key === "setFolder") {
    openFolderDialog(false);
  } else if (key === "manageFolders") {
    openFolderDialog(true);
  } else if (key === "delete" && current.value) {
    requestDelete(current.value);
  }
}

function openFolderDialog(manage) {
  folderName.value = catName(catId.value) || "";
  folderColor.value = catColor(catId.value);
  folderTarget.value = cats.value.find((cat) => String(cat.nasId) === String(catId.value)) || null;
  folderAssign.value = !manage;
  folderDialog.value = manage ? "manage" : "set";
}

function selectFolderCat(cat) {
  folderName.value = cat.name;
  folderColor.value = cat.color || "";
  folderTarget.value = cat;
}

async function saveFolder() {
  const name = folderName.value.trim();
  if (!name) {
    error.value = t("app.notes.folderName");
    return;
  }
  try {
    const saved = await noteCatSave({
      id: folderTarget.value?.id,
      name,
      color: folderColor.value,
      od: folderTarget.value?.od ?? cats.value.length,
    });
    if (folderAssign.value && current.value) {
      catId.value = String(saved.nasId);
      await saveNow();
    }
    await loadCats();
    await load(current.value?.id ?? "");
    if (folderAssign.value) folderDialog.value = "";
    else {
      folderTarget.value = saved;
      folderName.value = saved.name;
      folderColor.value = saved.color;
    }
  } catch (e) {
    error.value = errorText(e);
  }
}

async function updateCat(cat) {
  try {
    const saved = await noteCatSave({
      id: cat.id,
      name: cat.name,
      color: cat.color,
      od: cat.od,
    });
    cat.name = saved.name;
    cat.color = saved.color;
  } catch (e) {
    error.value = errorText(e);
    await loadCats();
  }
}

function requestCatDelete(cat) {
  pendingCatDelete.value = cat;
}

async function confirmCatDelete() {
  const cat = pendingCatDelete.value;
  if (!cat) return;
  try {
    await noteCatDelete(cat.id);
    pendingCatDelete.value = null;
    if (String(catId.value) === String(cat.nasId)) {
      catId.value = "0";
      if (current.value) await saveNow();
    }
    await loadCats();
    await load(current.value?.id ?? "");
  } catch (e) {
    error.value = errorText(e);
  }
}

function downloadFile(name, body, type) {
  const blob = new Blob([body], { type });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  a.click();
  URL.revokeObjectURL(url);
}

function exportNotes(format) {
  const chosen = visibleNotes.value;
  if (!chosen.length) {
    error.value = t("app.notes.exportEmpty");
    return;
  }
  const stamp = new Date().toISOString().slice(0, 10);
  const name = `notes_${stamp}.${format}`;
  if (format === "json") {
    downloadFile(name, JSON.stringify(chosen, null, 2), "application/json");
  } else if (format === "md") {
    const body = chosen
      .map((row) => (row.title ? `# ${row.title}\n\n` : "") + (row.content || ""))
      .join("\n\n---\n\n");
    downloadFile(name, body, "text/markdown");
  } else {
    const body = chosen
      .map((row) => (row.title ? `${row.title}\n\n` : "") + plainFromRow(row))
      .join("\n\n==========\n\n");
    downloadFile(name, body, "text/plain");
  }
  notice.value = t("app.notes.exportResult", { count: chosen.length });
}

function plainFromRow(row) {
  return row.types === NOTE_TYPE.HTML ? htmlToPlainText(row.content) : row.content || "";
}

async function importJson(event) {
  try {
    const text = await event.target.files?.[0]?.text();
    const list = JSON.parse(text || "[]");
    let count = 0;
    for (const item of Array.isArray(list) ? list : []) {
      const category = cats.value.find((cat) => cat.name === item.folder);
      await noteSave({
        types: normalizeNoteType(item.types ?? NOTE_TYPE.TEXT),
        title: String(item.title ?? ""),
        content: String(item.content ?? ""),
        catId: category ? String(category.nasId) : "0",
        source: String(item.source ?? item.sourceApp ?? ""),
        sourceId: item.sourceId ?? item.resId ?? "",
        pinned: Boolean(item.pinned),
      });
      count += 1;
    }
    notice.value = t("app.notes.importResult", { count });
    await load();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    event.target.value = "";
  }
}

/** 手动与远端同步：先上传本地较新目录与便签，再拉取远端较新数据。 */
async function syncRemote() {
  if (syncing.value) return;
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
    await loadCats();
    const keepId = current.value?.id ?? "";
    await load(keepId);
    if (keepId) {
      const detail = await noteGet(keepId);
      if (detail) applyDetail(detail);
    }
  } catch (e) {
    error.value = errorText(e);
  } finally {
    syncing.value = false;
  }
}

onMounted(async () => {
  await Promise.all([
    load(),
    loadCats(),
    getSetting(VIEW_MODE_KEY)
      .then((value) => { onlyPinned.value = value === "1"; })
      .catch(() => {}),
  ]);
  if (visibleNotes.value.length > 0) {
    await selectNote(visibleNotes.value[0]);
  }
});

onBeforeUnmount(() => {
  if (saveTimer) {
    clearTimeout(saveTimer);
    saveTimer = null;
  }
  if (dirty.value) saveNow();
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
      <ScButton icon :title="$t('app.notes.create')" :aria-label="$t('app.notes.create')" @click="createNote">
        <ScIcon name="add" />
      </ScButton>
      <ScPopupMenu :items="headerMenu" align="end" @select="onHeaderMenu" />
    </template>

    <div class="note-layout" tabindex="-1" @keydown.ctrl.s.prevent="saveNow" @keydown.ctrl.n.prevent="createNote">
      <aside class="note-list">
        <div class="note-items">
          <p v-if="loading" class="note-empty">{{ $t("common.state.loading") }}</p>
          <p v-else-if="visibleNotes.length === 0" class="note-empty">{{ $t("app.notes.empty") }}</p>
          <button
            v-for="note in visibleNotes"
            v-else
            :key="note.id"
            type="button"
            class="note-item"
            :class="{ active: current?.id === note.id }"
            @click="selectNote(note)"
          >
            <span class="note-rail" :style="{ background: catColor(note.catId) || 'transparent' }"></span>
            <span class="note-item-head">
              <span class="note-item-title">
                <span v-if="note.pinned" class="note-star">★</span>
                {{ displayTitle(note) }}
              </span>
              <span class="note-item-time">{{ formatTime(note.updateTime) }}</span>
            </span>
            <span class="note-item-preview">{{ note.preview || $t("app.notes.emptySummary") }}</span>
            <span class="note-item-delete" :title="$t('common.action.delete')" @click.stop="requestDelete(note)">×</span>
          </button>
        </div>
        <p class="note-count">{{ $t("app.notes.count", { count: visibleNotes.length }) }}</p>
      </aside>

      <section v-if="current" class="note-editor">
        <div class="note-bar">
          <ScSelect v-model.number="types" class="input note-type" @change="onTypeChange">
            <option :value="NOTE_TYPE.TEXT">{{ $t("app.notes.typeText") }}</option>
            <option :value="NOTE_TYPE.HTML">{{ $t("app.notes.typeHtml") }}</option>
            <option :value="NOTE_TYPE.MARKDOWN">{{ $t("app.notes.typeMarkdown") }}</option>
          </ScSelect>
          <span v-if="catName(catId)" class="note-cat-label" :style="{ borderColor: catColor(catId) }">
            {{ catName(catId) }}
          </span>
          <span class="note-bar-spacer"></span>
          <ScButton icon :title="$t('app.notes.pinned')" :aria-label="$t('app.notes.pinned')" @click="onEditorMenu('pinned')">
            <span class="note-star" :class="{ active: pinned }">★</span>
          </ScButton>
          <ScPopupMenu :items="editorMenu" align="end" @select="onEditorMenu" />
        </div>
        <PlainTextEditor
          v-if="types === NOTE_TYPE.TEXT"
          :model-value="content"
          :placeholder="$t('app.notes.quickCapture')"
          @update:model-value="onContentUpdate"
        />
        <MarkdownEditor
          v-else-if="types === NOTE_TYPE.MARKDOWN"
          :model-value="content"
          :placeholder="$t('app.notes.quickCapture')"
          @update:model-value="onContentUpdate"
        />
        <RichTextEditor
          v-else
          :model-value="content"
          :placeholder="$t('app.notes.quickCapture')"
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

    <input ref="fileInput" type="file" accept="application/json,.json" hidden @change="importJson" />

    <ScDialog :open="!!pendingDelete" :title="$t('app.notes.deleteTitle')" @close="pendingDelete = null">
      <p class="dialog-text">{{ $t("common.message.deleteConfirmIrreversible", { name: displayTitle(pendingDelete) }) }}</p>
      <template #actions>
        <ScButton @click="pendingDelete = null">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="danger" @click="confirmDelete">{{ $t("common.action.delete") }}</ScButton>
      </template>
    </ScDialog>

    <ScDialog :open="folderDialog === 'set'" :title="$t('app.notes.setFolder')" @close="folderDialog = ''">
      <div class="folder-form">
        <label class="folder-label">{{ $t("app.notes.folderName") }}</label>
        <input v-model="folderName" class="input" :placeholder="$t('app.notes.folderDefault')" />
        <div class="folder-pills">
          <button
            v-for="cat in cats"
            :key="cat.id"
            type="button"
            class="folder-pill"
            :class="{ active: String(folderTarget?.id) === String(cat.id) }"
            @click="selectFolderCat(cat)"
          >
            <span v-if="cat.color" class="folder-dot" :style="{ background: cat.color }"></span>
            {{ cat.name }}
          </button>
          <button type="button" class="folder-pill" @click="folderTarget = null; folderName = ''; folderColor = ''">
            {{ $t("app.notes.folderDefault") }}
          </button>
        </div>
        <label class="folder-label">{{ $t("app.notes.folderColor") }}</label>
        <div class="folder-palette">
          <button
            v-for="color in PALETTE"
            :key="color"
            type="button"
            class="folder-swatch"
            :class="{ active: folderColor === color }"
            :style="{ background: color }"
            @click="folderColor = folderColor === color ? '' : color"
          ></button>
          <button type="button" class="folder-swatch clear" @click="folderColor = ''">—</button>
        </div>
        <p class="folder-hint">{{ $t("app.notes.folderColorHint") }}</p>
      </div>
      <template #actions>
        <ScButton @click="folderDialog = ''">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="primary" @click="saveFolder">{{ $t("common.action.save") }}</ScButton>
      </template>
    </ScDialog>

    <ScDialog :open="folderDialog === 'manage'" :title="$t('app.notes.manageFolders')" @close="folderDialog = ''">
      <div class="folder-form">
        <div v-for="cat in cats" :key="cat.id" class="folder-row">
          <span class="folder-dot" :style="{ background: cat.color || 'var(--sc-outline)' }"></span>
          <input v-model="cat.name" class="input" @change="updateCat(cat)" />
          <select v-model="cat.color" class="input folder-color-select" @change="updateCat(cat)">
            <option value="">{{ $t("app.notes.folderColor") }}</option>
            <option v-for="color in PALETTE" :key="color" :value="color">{{ color }}</option>
          </select>
          <ScButton type="danger" icon @click="requestCatDelete(cat)">×</ScButton>
        </div>
        <p v-if="!cats.length" class="folder-hint">{{ $t("app.notes.folderDefault") }}</p>
        <p class="folder-hint">{{ $t("app.notes.folderOnlineOnly") }}</p>
      </div>
      <template #actions>
        <ScButton @click="folderDialog = ''">{{ $t("common.action.done") }}</ScButton>
      </template>
    </ScDialog>

    <ScDialog :open="!!pendingCatDelete" :title="$t('app.notes.folderDelete')" @close="pendingCatDelete = null">
      <p class="dialog-text">{{ $t("app.notes.folderDeleteConfirm", { name: pendingCatDelete?.name }) }}</p>
      <template #actions>
        <ScButton @click="pendingCatDelete = null">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="danger" @click="confirmCatDelete">{{ $t("common.action.delete") }}</ScButton>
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
  width: 340px;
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
  gap: 5px;
  width: 100%;
  padding: 12px 30px 12px 14px;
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

.note-rail {
  position: absolute;
  top: 0;
  left: 0;
  width: 3px;
  height: 100%;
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

.note-star {
  color: #d4a574;
  font-size: 12px;
}

.note-star.active {
  color: #d4a574;
}

.note-item-time {
  flex: none;
  font-size: 11px;
  color: var(--sc-on-surface-hint);
}

.note-item-preview {
  overflow: hidden;
  font-size: 12px;
  color: var(--sc-on-surface-hint);
  text-overflow: ellipsis;
  white-space: nowrap;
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

.note-bar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 16px;
  border-bottom: 1px solid var(--sc-outline);
}

.note-type {
  width: 112px;
}

.note-cat-label {
  padding: 2px 8px;
  border-left: 3px solid var(--sc-outline);
  border-radius: 4px;
  background: var(--sc-primary-soft);
  font-size: 12px;
  color: var(--sc-on-surface-hint);
}

.note-bar-spacer {
  flex: 1;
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

.folder-form {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.folder-label {
  font-size: 12px;
  color: var(--sc-on-surface-hint);
}

.folder-pills {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.folder-pill {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 4px 10px;
  border: 1px solid var(--sc-outline);
  border-radius: 6px;
  background: transparent;
  color: var(--sc-on-surface);
  font-size: 12px;
  cursor: pointer;
}

.folder-pill.active {
  border-color: var(--sc-primary);
  background: var(--sc-primary-soft);
}

.folder-dot {
  width: 10px;
  height: 10px;
  border-radius: 50%;
  flex: none;
}

.folder-palette {
  display: flex;
  gap: 8px;
}

.folder-swatch {
  width: 24px;
  height: 24px;
  border: 2px solid transparent;
  border-radius: 50%;
  cursor: pointer;
}

.folder-swatch.active {
  border-color: var(--sc-on-surface);
}

.folder-swatch.clear {
  border: 1px solid var(--sc-outline);
  background: transparent;
  color: var(--sc-on-surface-hint);
}

.folder-hint {
  margin: 0;
  font-size: 11px;
  color: var(--sc-on-surface-hint);
}

.folder-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.folder-color-select {
  width: 116px;
}
</style>
