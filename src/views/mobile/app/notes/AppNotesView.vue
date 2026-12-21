<!-- 便签：对应 Nas.Android AppNotesActivity / AppNotesEditActivity。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import { computed, nextTick, onActivated, onDeactivated, onMounted, ref } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import ScFab from "@/components/ScFab.vue";
import ScPage from "@/components/ScPage.vue";
import ScFullscreenDialog from "@/components/ScFullscreenDialog.vue";
import ScPanel from "@/components/ScPanel.vue";
import ScCard from "@/components/ScCard.vue";
import ScList from "@/components/ScList.vue";
import ScLoadMore from "@/components/ScLoadMore.vue";
import ScPopupMenu from "@/components/ScPopupMenu.vue";
import { noteDelete, noteList, noteSave, noteSync } from "@/api";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { NOTE_TYPE } from "@/enums";
import { errorText, formatShortTime } from "@/utils/format";
import { markdownToPlainText, prefixLines, renderMarkdown, wrapSelection } from "@/utils/markdown";
import { downloadText, readJsonFile } from "../shared";
import "../app.css";
import { useBackHandler } from "@/composables/useBackHandler";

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
const syncing = ref(false);
const fileInput = ref(null);
const form = ref({ id: "", types: NOTE_TYPE.MARKDOWN, title: "", content: "", folder: "", source: "", color: 0, resId: "", reminderTime: 0, priority: 0, pinned: false, archived: false });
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
usePageToast({ error, notice });

// 系统返回键：确认框 / 编辑器的关闭由 ScDialog、ScFullscreenDialog 的 :back 内聚接管
// （编辑器复用 requestCloseEditor 保留未保存确认）；这里处理编辑器内的预览切换与多选模式。
useBackHandler(previewMode, () => { previewMode.value = false; });
useBackHandler(selectMode, exitSelect);

/** 关键字过滤后的完整列表：数据一次性由 noteList 返回，limit 只作用于展示切片。 */
const filtered = computed(() => {
  const key = keyword.value.trim().toLowerCase();
  return key
    ? rows.value.filter((row) => `${row.title ?? ""} ${row.content ?? ""}`.toLowerCase().includes(key))
    : rows.value;
});

const visible = computed(() => filtered.value.slice(0, limit.value));

/** 是否还有下一页：基于过滤后列表，避免搜索时出现「可加载」却点不出新数据。 */
const hasMore = computed(() => filtered.value.length > limit.value);

function previewText(content) {
  const firstLine = markdownToPlainText(content).replace(/\r/g, "").split("\n")[0];
  const chars = Array.from(firstLine);
  return chars.length > 35 ? `${chars.slice(0, 35).join("")}…` : firstLine;
}

/** 列表摘要：HTML 便签用后端已去标签的 preview，其余按 Markdown 去标记取首行。 */
function summaryText(row) {
  if (Number(row.types) === NOTE_TYPE.HTML && row.preview) {
    return row.preview;
  }
  return previewText(row.content);
}

const menuItems = computed(() => {
  // 与原生端一致：同步在正常模式和选择模式下都可用。
  if (selectMode.value) {
    return [
      { key: "sync", labelKey: "common.action.sync" },
      { key: "selectAll", labelKey: "common.action.selectAll" },
      { key: "invert", labelKey: "common.action.invertSelection" },
      { key: "exit", labelKey: "common.action.exitSelect" },
      { key: "exportFile", labelKey: "common.action.exportFile" },
    ];
  }
  return [
    { key: "sync", labelKey: "common.action.sync" },
    { key: "importFile", labelKey: "common.action.importFile" },
    { key: "select", labelKey: "common.action.select" },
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

/** ScLoadMore 的 @load：本地切片分页，无网络请求；limit 不超过过滤后总数。 */
function loadMore() {
  limit.value = Math.min(limit.value + PAGE_SIZE, filtered.value.length);
}

/** 归一化便签类型，非法值按纯文本处理。 */
function normalizeNoteType(value) {
  const type = Number(value);
  return type === NOTE_TYPE.HTML || type === NOTE_TYPE.MARKDOWN ? type : NOTE_TYPE.TEXT;
}

function blankForm() {
  // 移动端编辑器只有 Markdown 形态，新建便签默认按 Markdown 存储
  form.value = { id: "", types: NOTE_TYPE.MARKDOWN, title: "", content: "", folder: "", source: "", color: 0, resId: "", reminderTime: 0, priority: 0, pinned: false, archived: false };
  original.value = "";
}

function openCreate() {
  blankForm();
  previewMode.value = false;
  editor.value = true;
}

function openEdit(row) {
  form.value = {
    id: row.id,
    types: normalizeNoteType(row.types),
    title: row.title || "",
    content: row.content || "",
    folder: row.folder || "",
    source: row.source || "",
    color: Number(row.color ?? 0),
    resId: row.resId || "",
    reminderTime: Number(row.reminderTime ?? 0),
    priority: Number(row.priority ?? 0),
    pinned: Boolean(row.pinned),
    archived: Boolean(row.archived),
  };
  original.value = JSON.stringify(form.value);
  previewMode.value = false;
  editor.value = true;
}

async function save() {
  const title = form.value.title.trim();
  const content = form.value.content.trim();
  if (!title && !content) {
    error.value = t("app.notes.emptyContent");
    return;
  }
  try {
    const saved = await noteSave({ ...form.value, title, content });
    form.value = {
      ...form.value,
      id: saved?.id || form.value.id,
      types: saved?.types ?? form.value.types,
      title: saved?.title ?? title,
      content: saved?.content ?? content,
    };
    // 原生编辑页保存后停留在当前页，更新基线后再返回就不再提示未保存。
    original.value = JSON.stringify(form.value);
    notice.value = t("common.state.saved");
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
  if (syncing.value) {
    return;
  }
  syncing.value = true;
  try {
    await noteSync();
    notice.value = t("common.state.syncDone");
    await load();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    syncing.value = false;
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

function twoDigits(value) {
  return String(value).padStart(2, "0");
}

function exportDate(value) {
  const time = Number(value);
  if (!time) {
    return "";
  }
  const date = new Date(time);
  return `${date.getFullYear()}-${twoDigits(date.getMonth() + 1)}-${twoDigits(date.getDate())} ${twoDigits(date.getHours())}:${twoDigits(date.getMinutes())}:${twoDigits(date.getSeconds())}`;
}

function exportStamp() {
  const date = new Date();
  return `${date.getFullYear()}${twoDigits(date.getMonth() + 1)}${twoDigits(date.getDate())}_${twoDigits(date.getHours())}${twoDigits(date.getMinutes())}${twoDigits(date.getSeconds())}`;
}

/** 与 Nas.Android NasAppNotesDvo.toJsonLine 对应的导出结构。 */
function exportJsonNote(row) {
  const result = {
    id: row.resId || String(row.id),
    title: row.title || "",
    content: row.content || "",
    folder: row.folder || "",
    priority: Number(row.priority ?? 0),
    pinned: Boolean(row.pinned),
    archived: Boolean(row.archived),
    hasAttachment: false,
    tags: [],
    createdDate: exportDate(row.dateCreated),
    modifiedDate: exportDate(row.dateModified),
  };
  if (Number(row.reminderTime) > 0) {
    result.reminderDate = exportDate(row.reminderTime);
  }
  if (row.source) {
    result.sourceApp = row.source;
  }
  return result;
}

function exportMarkdown(row) {
  let body = row.title ? `# ${row.title}\n\n` : "";
  body += "---\n";
  body += `**${t("common.field.created")}:** ${exportDate(row.dateCreated)}\n\n`;
  body += `**${t("common.field.modified")}:** ${exportDate(row.dateModified)}\n\n`;
  if (row.folder) {
    body += `**${t("common.resource.folder")}:** ${row.folder}\n\n`;
  }
  if (Number(row.priority) > 0) {
    const label = t(Number(row.priority) === 1 ? "app.notes.priorityImportant" : "app.notes.priorityUrgent");
    body += `**${t("common.field.priority")}:** ${label}\n\n`;
  }
  if (row.pinned) {
    body += `**${t("app.notes.pinned")}:** ${t("app.notes.yes")}\n\n`;
  }
  if (row.source) {
    body += `**${t("common.field.source")}:** ${row.source}\n\n`;
  }
  return `${body}---\n\n${row.content || ""}`;
}

function exportPlainText(row) {
  let body = row.title ? `${row.title}\n\n` : "";
  body += "================\n";
  body += `${t("common.field.created")}: ${exportDate(row.dateCreated)}\n`;
  body += `${t("common.field.modified")}: ${exportDate(row.dateModified)}\n`;
  if (row.folder) {
    body += `${t("common.resource.folder")}: ${row.folder}\n`;
  }
  return `${body}================\n\n${row.content || ""}`;
}

function importResId(item) {
  const explicit = String(item.resId ?? item.id ?? "").trim();
  if (explicit) {
    return explicit;
  }
  // 与原生 String.hashCode 相同的稳定 ID，用于无原始 ID 的导入去重。
  const text = `${item.title ?? ""}\n${item.content ?? ""}`;
  let hash = 0;
  for (let index = 0; index < text.length; index += 1) {
    hash = (Math.imul(hash, 31) + text.charCodeAt(index)) | 0;
  }
  return `local_${hash}`;
}

async function importFile(event) {
  try {
    const list = await readJsonFile(event.target.files?.[0]);
    let count = 0;
    for (const item of list) {
      const source = String(item.sourceApp ?? item.source ?? "");
      const resId = importResId(item);
      const duplicated = rows.value.some(
        (row) => row.resId === resId && (row.source || "nas") === (source || "nas"),
      );
      if (duplicated) {
        continue;
      }
      const saved = await noteSave({
        types: normalizeNoteType(item.types ?? NOTE_TYPE.MARKDOWN),
        title: String(item.title ?? ""),
        content: String(item.content ?? ""),
        folder: item.folder || "",
        source,
        resId,
        priority: Number(item.priority ?? 0),
        pinned: Boolean(item.pinned),
        archived: Boolean(item.archived),
      });
      if (saved) {
        count += 1;
      }
    }
    notice.value = t("app.notes.importResult", { count });
    await load();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    event.target.value = "";
  }
}

function exportRows(format) {
  const selectedRows = rows.value.filter((row) => selected.value.includes(row.id));
  // 原生行为：选择模式下没有勾选项时导出全部。
  const chosen = selectMode.value && selectedRows.length ? selectedRows : rows.value;
  if (!chosen.length) {
    dialog.value = null;
    error.value = t("app.notes.exportEmpty");
    return;
  }
  const name = `notes_${exportStamp()}.${format}`;
  if (format === "json") {
    downloadText(name, JSON.stringify(chosen.map(exportJsonNote), null, 2), "application/json");
  } else if (format === "md") {
    const body = chosen.map(exportMarkdown).join("\n\n---\n\n") + "\n\n---\n\n";
    downloadText(name, body, "text/markdown");
  } else {
    const body = chosen.map(exportPlainText).join("\n\n==========\n\n") + "\n\n==========\n\n";
    downloadText(name, body, "text/plain");
  }
  dialog.value = null;
  if (selectMode.value) {
    exitSelect();
  }
  notice.value = t("app.notes.exportResult", { count: chosen.length });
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
onActivated(() => {
  if (active.value) {
    return;
  }
  active.value = true;
  load();
});
onDeactivated(() => {
  active.value = false;
});
</script>

<template>
  <ScPage :title="$t('menu.app.notes')" :back="true" layout="fill">
    <template #actions>
      <template v-if="active && !editor">
      <ScPopupMenu :items="menuItems" align="end" @select="onMenu" />
      </template>
    </template>

    <template v-if="!editor">
      <ScPanel surface>
        <ScList variant="cards">
          <ScCard v-for="row in visible" :key="row.id" flush>
            <span
              class="cell-rail"
              :class="row.pinned ? 'accent' : Number(row.priority) >= 2 ? 'danger' : Number(row.priority) === 1 ? 'brand' : ''"
            ></span>
            <div class="ap-card-btn" @click="selectMode ? toggleSelect(row) : openEdit(row)">
              <input
                v-if="selectMode"
                type="checkbox"
                class="ap-check"
                :checked="selected.includes(row.id)"
                @click.stop="toggleSelect(row)"
              />
              <div class="cell-body">
                <div class="notes-title">
                  <span class="cell-title">{{ row.title || $t("app.notes.untitled") }}</span>
                  <span v-if="row.pinned" class="ap-star">★</span>
                </div>
                <span class="cell-sub">{{ summaryText(row) || "—" }}</span>
                <span class="cell-meta">
                  <span>{{ formatShortTime(row.modifyTime || row.createTime) }}</span>
                  <span v-if="row.source" class="cell-tag">{{ row.source }}</span>
                </span>
              </div>
            </div>
          </ScCard>
        </ScList>
        <!-- 标准 ScLoadMore：上滑加载 + 加载中 / 没有更多数据了三态；本地切片无请求中态，loading 恒 false -->
        <ScLoadMore :has-more="hasMore" :count="visible.length" @load="loadMore" />
        <p v-if="!visible.length" class="ap-empty notes-empty" @click="fileInput?.click()">{{ $t("app.notes.empty") }}</p>
      </ScPanel>

      <ScFab v-if="!selectMode" :aria-label="$t('app.notes.new')" @click="openCreate">
        <ScIcon name="plus" />
      </ScFab>
      <input ref="fileInput" type="file" accept="application/json,.json" hidden @change="importFile" />
    </template>

    <ScFullscreenDialog v-else :open="true" :title='form.id ? $t("app.notes.edit") : $t("app.notes.new")' :back="requestCloseEditor" body-class="notes-editor-body">
      <template #actions>
        <button type="button" style="width: auto; padding: 0 12px" @click="save">{{ $t("common.action.save") }}</button>
      </template>
        <ScCard bare style="padding: 4px 16px">
          <input v-model="form.title" class="ap-input" style="border: 0; background: transparent; min-height: 48px" :placeholder="$t('app.notes.titleLabel')" />
        </ScCard>
        <ScCard bare class="notes-content" style="display: flex; flex-direction: column; gap: 8px; margin-top: 12px; padding: 16px; ">
          <div class="ap-md-toolbar">
            <button type="button" :title="$t('app.notes.mdBold')" @click="wrapInline('**', '**')"><strong>B</strong></button>
            <button type="button" :title="$t('common.format.italic')" @click="wrapInline('*', '*')"><em>I</em></button>
            <button type="button" :title="$t('common.format.strikethrough')" @click="wrapInline('~~', '~~')"><del>S</del></button>
            <button type="button" :title="$t('app.notes.mdHeading')" @click="prefixLine('# ')">H</button>
            <button type="button" :title="$t('app.notes.mdList')" @click="prefixLine('- ')">•</button>
            <button type="button" :title="$t('app.notes.mdOrdered')" @click="prefixLine('1. ')">1.</button>
            <button type="button" :title="$t('app.notes.mdQuote')" @click="prefixLine('> ')">❝</button>
            <button type="button" :title="$t('app.notes.mdCode')" @click="wrapInline('`', '`')">&lt;/&gt;</button>
            <button type="button" :title="$t('app.notes.mdLink')" @click="wrapInline('[', '](https://)')">🔗</button>
            <span class="ap-md-spacer"></span>
            <button type="button" class="ap-md-toggle" @click="previewMode = !previewMode">
              {{ previewMode ? $t("common.action.edit") : $t("app.notes.mdPreview") }}
            </button>
          </div>
          <textarea
            v-if="!previewMode"
            ref="contentEl"
            v-model="form.content"
            style="flex: 1; min-height: 0; width: 100%; border: 0; outline: none; resize: none; background: transparent; color: var(--sc-on-surface); font-size: 15px; line-height: 1.6"
            :placeholder="$t('app.notes.content')"
          ></textarea>
          <div v-else class="md-body ap-md-preview" v-html="renderedContent"></div>
          <span class="ap-count">{{ $t("app.notes.charCount", { count: form.content.length }) }}</span>
        </ScCard>
    </ScFullscreenDialog>

    <ScDialog :open="!!dialog"
      :title="dialog === 'delete' ? $t('common.action.delete') : dialog === 'export' ? $t('app.base.exportFormat') : ''"
      @close="dialog = null">
      <p v-if="dialog === 'delete'" class="ap-hint">
        {{ $t("common.message.deleteConfirmIrreversible", { name: form.title || $t("app.notes.untitled") }) }}
      </p>
      <p v-else-if="dialog === 'discard'" class="ap-hint">{{ $t("app.base.unsavedConfirm") }}</p>
      <template #actions>
        <template v-if="dialog === 'delete'">
          <ScButton @click="dialog = null">{{ $t("common.action.cancel") }}</ScButton>
          <ScButton type="danger" @click="confirmDelete">{{ $t("common.action.delete") }}</ScButton>
        </template>
        <template v-else-if="dialog === 'discard'">
          <ScButton @click="dialog = null">{{ $t("common.action.cancel") }}</ScButton>
          <ScButton type="danger" @click="dialog = null; editor = false">{{ $t("app.base.discard") }}</ScButton>
          <ScButton @click="dialog = null; save()">{{ $t("common.action.save") }}</ScButton>
        </template>
        <template v-else>
          <ScButton @click="exportRows('json')">JSON</ScButton>
          <ScButton @click="exportRows('md')">Markdown</ScButton>
          <ScButton @click="exportRows('txt')">TXT</ScButton>
        </template>
      </template>
    </ScDialog>
  </ScPage>
</template>

<style scoped>
/* 沿用旧居中确认框的等宽操作按钮，其余外观交给 ScDialog。 */
:deep(.sc-dialog__actions .sc-button) {
  flex: 1;
  justify-content: center;
}

/* ScPanel 的默认槽是唯一滚动承载层：卡片型列表需要四周留白，且 .notes-empty
   是 absolute inset:0，故在滚动层上补内边距并作为定位容器。layout="fill" 时
   ScPage 的 body 无内边距，间距由这里单一提供，不再叠加。 */
:deep(.sc-panel__body) {
  position: relative;
  padding: 12px 16px;
}

.notes-title {
  display: flex;
  align-items: center;
  gap: 6px;
}

.notes-title .cell-title {
  flex: 1;
  min-width: 0;
}

.notes-title .ap-star {
  width: 16px;
  height: 16px;
  font-size: 16px;
  line-height: 16px;
  text-align: center;
}

.notes-empty {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 16px;
  color: var(--sc-secondary);
  font-size: 16px;
}

:deep(.sc-fullscreen-dialog__body.notes-editor-body) {
  display: flex;
  flex-direction: column;
  min-height: 0;
}

.notes-content {
  flex: 1;
  min-height: 0;
}

.ap-md-toolbar {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 2px;
  padding-bottom: 6px;
  border-bottom: 1px solid var(--sc-outline);
}

.ap-md-toolbar button {
  min-width: 30px;
  height: 28px;
  padding: 0 6px;
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: var(--sc-on-surface-variant);
  font-size: 13px;
}

.ap-md-toolbar button:active {
  background: var(--hover);
}

.ap-md-spacer {
  flex: 1;
}

.ap-md-toggle {
  color: var(--sc-primary);
}

.ap-md-preview {
  flex: 1;
  overflow-y: auto;
}
</style>
