<!-- 便签：对应 Nas.Android AppNotesActivity / AppNotesEditActivity。 -->
<script setup>
import { computed, nextTick, onActivated, onDeactivated, onMounted, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import AppBarMenu from "../AppBarMenu.vue";
import { noteDelete, noteList, noteSave, noteSync } from "@/api";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { errorText, formatShortTime } from "@/utils/format";
import { markdownToPlainText, prefixLines, renderMarkdown, wrapSelection } from "@/utils/markdown";
import { downloadText, readJsonFile } from "../shared";
import "../app.css";

const PAGE_SIZE = 20;

const rows = ref([]);
const keyword = ref("");
const limit = ref(PAGE_SIZE);
const selected = ref([]);
const selectMode = ref(false);
const error = ref("");
const notice = ref("");
const dialog = ref(null);
const editor = ref(false);
const active = ref(false);
const fileInput = ref(null);
const form = ref({ id: "", title: "", content: "", folder: "", source: "", priority: 0, pinned: false });
const original = ref("");
// 正文按 Markdown 源码保存，预览只读渲染，不改变存储格式
const previewMode = ref(false);
const contentEl = ref(null);
const renderedContent = computed(() => renderMarkdown(form.value.content));

function applyEdit(result) {
  form.value.content = result.value;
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
  applyEdit(wrapSelection(form.value.content, el.selectionStart, el.selectionEnd, before, after));
}

function prefixLine(prefix) {
  const el = contentEl.value;
  if (!el) {
    return;
  }
  applyEdit(prefixLines(form.value.content, el.selectionStart, el.selectionEnd, prefix));
}
const toastMode = usePageToast({ error, notice });

const visible = computed(() => {
  const key = keyword.value.trim().toLowerCase();
  const list = key
    ? rows.value.filter((row) => `${row.title ?? ""} ${row.content ?? ""}`.toLowerCase().includes(key))
    : rows.value;
  return list.slice(0, limit.value);
});

const menuItems = computed(() => {
  if (selectMode.value) {
    return [
      { key: "selectAll", label: t("app.selectAll") },
      { key: "invert", label: t("app.invertSelection") },
      { key: "exit", label: t("app.exitSelect") },
      { key: "exportFile", label: t("app.exportFile") },
    ];
  }
  return [
    { key: "sync", label: t("app.sync") },
    { key: "importFile", label: t("app.importFile") },
    { key: "select", label: t("app.select") },
  ];
});

async function load() {
  limit.value = PAGE_SIZE;
  try {
    rows.value = (await noteList(keyword.value.trim())) ?? [];
  } catch (e) {
    error.value = errorText(e);
    rows.value = [];
  }
}

function loadMore() {
  limit.value += PAGE_SIZE;
}

function blankForm() {
  form.value = { id: "", title: "", content: "", folder: "", source: "", priority: 0, pinned: false };
  original.value = "";
}

function openCreate() {
  blankForm();
  editor.value = true;
}

function openEdit(row) {
  form.value = {
    id: row.id,
    title: row.title || "",
    content: row.content || "",
    folder: row.folder || "",
    source: row.source || "",
    priority: Number(row.priority ?? 0),
    pinned: Boolean(row.pinned),
  };
  original.value = JSON.stringify(form.value);
  editor.value = true;
}

async function save() {
  if (!form.value.title.trim() && !form.value.content.trim()) {
    error.value = t("app.notes.untitled");
    return;
  }
  try {
    const saved = await noteSave({
      ...form.value,
      title: form.value.title.trim() || t("app.notes.untitled"),
    });
    if (saved?.id) {
      form.value.id = saved.id;
    }
    editor.value = false;
    notice.value = t("app.saved");
    await load();
  } catch (e) {
    error.value = errorText(e);
  }
}

function requestCloseEditor() {
  if (JSON.stringify(form.value) !== original.value) {
    dialog.value = "discard";
    return;
  }
  editor.value = false;
}

function requestDelete(row) {
  form.value = { ...row };
  dialog.value = "delete";
}

async function confirmDelete() {
  try {
    await noteDelete([form.value.id]);
    dialog.value = null;
    selected.value = selected.value.filter((id) => id !== form.value.id);
    await load();
  } catch (e) {
    error.value = errorText(e);
  }
}

async function sync() {
  try {
    await noteSync();
    notice.value = t("app.syncDone");
    await load();
  } catch (e) {
    error.value = errorText(e);
  }
}

function toggleSelect(row) {
  const index = selected.value.indexOf(row.id);
  if (index >= 0) {
    selected.value.splice(index, 1);
  } else {
    selected.value.push(row.id);
  }
}

function selectAll() {
  selected.value = visible.value.map((row) => row.id);
}

function invertSelection() {
  const keys = visible.value.map((row) => row.id);
  selected.value = keys.filter((key) => !selected.value.includes(key));
}

function exitSelect() {
  selectMode.value = false;
  selected.value = [];
}

async function importFile(event) {
  try {
    const list = await readJsonFile(event.target.files?.[0]);
    let count = 0;
    for (const item of list) {
      const saved = await noteSave({
        title: item.title || t("app.notes.untitled"),
        content: item.content || "",
        folder: item.folder || "",
        source: item.source || "导入",
        priority: Number(item.priority ?? 0),
        pinned: Boolean(item.pinned),
      });
      if (saved) {
        count += 1;
      }
    }
    notice.value = t("app.import") + ` ${count}`;
    await load();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    event.target.value = "";
  }
}

function exportRows(format) {
  const chosen = selectMode.value
    ? rows.value.filter((row) => selected.value.includes(row.id))
    : rows.value;
  if (!chosen.length) {
    return;
  }
  const stamp = new Date().toISOString().replace(/[:.]/g, "-");
  if (format === "json") {
    downloadText(`notes_${stamp}.json`, JSON.stringify(chosen, null, 2), "application/json");
  } else {
    const body = chosen
      .map((row) => `# ${row.title || t("app.notes.untitled")}\n\n${row.content || ""}`)
      .join("\n\n---\n\n");
    downloadText(`notes_${stamp}.${format}`, body, format === "md" ? "text/markdown" : "text/plain");
  }
  dialog.value = null;
  notice.value = t("app.export") + ` ${chosen.length}`;
}

function onMenu(key) {
  if (key === "sync") sync();
  else if (key === "importFile") fileInput.value?.click();
  else if (key === "select") selectMode.value = true;
  else if (key === "selectAll") selectAll();
  else if (key === "invert") invertSelection();
  else if (key === "exit") exitSelect();
  else if (key === "exportFile") dialog.value = "export";
}

onMounted(() => {
  active.value = true;
  load();
});
onActivated(load);
onDeactivated(() => {
  active.value = false;
});
</script>

<template>
  <div class="ap-page">
    <Teleport v-if="active && !editor" to="#mobile-appbar-actions">
      <AppBarMenu :items="menuItems" @action="onMenu" />
    </Teleport>

    <template v-if="!editor">
      <div class="ap-card-list" style="padding-top: 4px">
        <div v-for="row in visible" :key="row.id" class="ap-card">
          <span
            class="ap-priority"
            :class="row.pinned ? 'top' : Number(row.priority) >= 2 ? 'high' : Number(row.priority) === 1 ? 'normal' : ''"
          ></span>
          <div class="ap-card-btn" @click="selectMode ? toggleSelect(row) : openEdit(row)">
            <input
              v-if="selectMode"
              type="checkbox"
              class="ap-check"
              :checked="selected.includes(row.id)"
              @click.stop="toggleSelect(row)"
            />
            <div class="ap-body">
              <div style="display: flex; align-items: center; gap: 6px">
                <span class="ap-name" style="font-weight: 700">{{ row.title || $t("app.notes.untitled") }}</span>
                <span v-if="row.pinned" class="ap-star">★</span>
              </div>
              <span class="ap-desc">{{ markdownToPlainText(row.content) || "—" }}</span>
              <span style="display: flex; align-items: center; gap: 8px; margin-top: 6px">
                <span style="color: var(--muted); font-size: 11px">{{ formatShortTime(row.modifyTime || row.createTime) }}</span>
                <span v-if="row.source" class="ap-tag">{{ row.source }}</span>
              </span>
            </div>
          </div>
        </div>
        <p v-if="!visible.length" class="ap-empty">{{ $t("app.notes.empty") }}</p>
        <div v-if="rows.length > limit" class="ap-more">
          <button type="button" class="ap-btn" @click="loadMore">{{ $t("common.loading") }}</button>
        </div>
      </div>

      <button type="button" class="ap-fab" :aria-label="$t('app.notes.new')" @click="openCreate">
        <AppIcon name="plus" />
      </button>
      <input ref="fileInput" type="file" accept="application/json,.json" hidden @change="importFile" />
    </template>

    <div v-else class="ap-subview">
      <div class="ap-subbar">
        <button type="button" :aria-label="$t('common.close')" @click="requestCloseEditor">
          <AppIcon name="arrow-back" />
        </button>
        <span class="ap-subtitle">{{ form.id ? $t("common.edit") : $t("app.notes.new") }}</span>
        <button type="button" style="width: auto; padding: 0 12px" @click="save">{{ $t("common.save") }}</button>
      </div>
      <div class="ap-subbody">
        <div class="ap-card" style="padding: 4px 16px">
          <input v-model="form.title" class="ap-input" style="border: 0; background: transparent; min-height: 48px" :placeholder="$t('app.notes.titleLabel')" />
        </div>
        <div class="ap-card" style="display: flex; flex-direction: column; gap: 8px; margin-top: 12px; padding: 16px; min-height: calc(100vh - 220px)">
          <div class="ap-md-toolbar">
            <button type="button" :title="$t('tools.notes.mdBold')" @click="wrapInline('**', '**')"><strong>B</strong></button>
            <button type="button" :title="$t('tools.notes.mdItalic')" @click="wrapInline('*', '*')"><em>I</em></button>
            <button type="button" :title="$t('tools.notes.mdStrike')" @click="wrapInline('~~', '~~')"><del>S</del></button>
            <button type="button" :title="$t('tools.notes.mdHeading')" @click="prefixLine('# ')">H</button>
            <button type="button" :title="$t('tools.notes.mdList')" @click="prefixLine('- ')">•</button>
            <button type="button" :title="$t('tools.notes.mdOrdered')" @click="prefixLine('1. ')">1.</button>
            <button type="button" :title="$t('tools.notes.mdQuote')" @click="prefixLine('> ')">❝</button>
            <button type="button" :title="$t('tools.notes.mdCode')" @click="wrapInline('`', '`')">&lt;/&gt;</button>
            <button type="button" :title="$t('tools.notes.mdLink')" @click="wrapInline('[', '](https://)')">🔗</button>
            <span class="ap-md-spacer"></span>
            <button type="button" class="ap-md-toggle" @click="previewMode = !previewMode">
              {{ previewMode ? $t("tools.notes.mdEdit") : $t("tools.notes.mdPreview") }}
            </button>
          </div>
          <textarea
            v-if="!previewMode"
            ref="contentEl"
            v-model="form.content"
            style="flex: 1; width: 100%; border: 0; outline: none; resize: none; background: transparent; color: var(--text); font-size: 15px; line-height: 1.6"
            :placeholder="$t('app.notes.content')"
          ></textarea>
          <div v-else class="md-body ap-md-preview" v-html="renderedContent"></div>
          <span class="ap-count">{{ form.content.length }} {{ $t("app.notes.content") }}</span>
        </div>
      </div>
    </div>

    <div v-if="dialog === 'delete'" class="ap-dialog-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <h3>{{ $t("common.delete") }}</h3>
        <p class="ap-hint">{{ $t("app.notes.deleteConfirm") }}</p>
        <div class="ap-dialog-actions">
          <button type="button" class="ap-btn" @click="dialog = null">{{ $t("common.cancel") }}</button>
          <button type="button" class="ap-btn danger" @click="confirmDelete">{{ $t("common.delete") }}</button>
        </div>
      </div>
    </div>

    <div v-else-if="dialog === 'discard'" class="ap-dialog-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <p class="ap-hint">{{ $t("app.unsavedConfirm") }}</p>
        <div class="ap-dialog-actions">
          <button type="button" class="ap-btn" @click="dialog = null">{{ $t("common.cancel") }}</button>
          <button type="button" class="ap-btn danger" @click="dialog = null; editor = false">{{ $t("app.discard") }}</button>
        </div>
      </div>
    </div>

    <div v-else-if="dialog === 'export'" class="ap-dialog-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <h3>{{ $t("app.exportFormat") }}</h3>
        <div class="ap-dialog-actions">
          <button type="button" class="ap-btn" @click="exportRows('json')">JSON</button>
          <button type="button" class="ap-btn" @click="exportRows('md')">Markdown</button>
          <button type="button" class="ap-btn" @click="exportRows('txt')">TXT</button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.ap-md-toolbar {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 2px;
  padding-bottom: 6px;
  border-bottom: 1px solid var(--border);
}

.ap-md-toolbar button {
  min-width: 30px;
  height: 28px;
  padding: 0 6px;
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: var(--text-soft);
  font-size: 13px;
}

.ap-md-toolbar button:active {
  background: var(--hover);
}

.ap-md-spacer {
  flex: 1;
}

.ap-md-toggle {
  color: var(--accent);
}

.ap-md-preview {
  flex: 1;
  overflow-y: auto;
}
</style>
