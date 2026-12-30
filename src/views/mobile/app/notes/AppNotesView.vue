<!-- 便签：对应 Nas.Android AppNotesActivity / AppNotesEditActivity。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import { computed, nextTick, onActivated, onDeactivated, onMounted, ref, watch } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
import ScFab from "@/components/ScFab.vue";
import ScPage from "@/components/ScPage.vue";
import ScFullscreenDialog from "@/components/ScFullscreenDialog.vue";
import ScPanel from "@/components/ScPanel.vue";
import ScCard from "@/components/ScCard.vue";
import ScList from "@/components/ScList.vue";
import ScLoadMore from "@/components/ScLoadMore.vue";
import ScPopupMenu from "@/components/ScPopupMenu.vue";
import ScSwipeRow from "@/components/ScSwipeRow.vue";
import {
  noteCatDelete,
  noteCatList,
  noteCatSave,
  noteDelete,
  noteList,
  noteSave,
  noteSync,
  getSetting,
  setSetting,
} from "@/api";
import { usePageToast } from "@/composables/useToast";
// @compat[android-ime] 键盘态光标跟随（B 类）
import { ensureCaretVisible, keyboardOpen } from "@/compat/useKeyboardInset";
import { t } from "@/i18n";
import { NOTE_TYPE } from "@/enums";
import { errorText, formatShortTime } from "@/utils/format";
import { markdownToPlainText, prefixLines, renderMarkdown, wrapSelection } from "@/utils/markdown";

function htmlToText(value) {
  const div = document.createElement("div");
  div.innerHTML = value ?? "";
  return (div.textContent || div.innerText || "").replace(/\u00a0/g, " ");
}
import { downloadText, readJsonFile } from "../shared";
import "../app.css";
import { useBackHandler } from "@/composables/useBackHandler";

const PAGE_SIZE = 20;
const VIEW_MODE_KEY = "notes.onlyPinned";
const ADD_MENU_ITEMS = [
  { key: NOTE_TYPE.TEXT, labelKey: "app.notes.typeText" },
  { key: NOTE_TYPE.HTML, labelKey: "app.notes.typeHtml" },
  { key: NOTE_TYPE.MARKDOWN, labelKey: "app.notes.typeMarkdown" },
];

/** 左滑操作：置顶 / 取消置顶 + 删除；选择模式下禁用左滑，改用勾选。 */
function swipeActions(row) {
  return [
    { key: "pinned", label: t(row.pinned ? "app.notes.unpinned" : "app.notes.pinned"), icon: "push_pin" },
    { key: "delete", label: t("common.action.delete"), variant: "danger" },
  ];
}

async function onSwipeAction(row, key) {
  if (key === "pinned") {
    try {
      await noteSave({ ...row, pinned: !row.pinned });
      await load();
    } catch (e) {
      error.value = errorText(e);
    }
  } else if (key === "delete") {
    requestDelete(row);
  }
}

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
const fab = ref(null);
const PALETTE = ["#6BA8A0", "#D4A574", "#94B98A", "#7D9BB8", "#A79BC4", "#C99996"];
const cats = ref([]);
const onlyPinned = ref(false);
const folderDialog = ref("");
const folderName = ref("");
const folderColor = ref("");
const folderTarget = ref(null);
const pendingCatDelete = ref(null);
const pendingImportFile = ref(null);
const form = ref({ id: "", types: NOTE_TYPE.TEXT, catId: "0", title: "", content: "", folder: "", source: "", color: 0, sourceId: "", reminderTime: 0, priority: 0, pinned: false, archived: false });
const original = ref("");
// 正文按 Markdown 源码保存，预览只读渲染，不改变存储格式
const previewMode = ref(false);
const contentEl = ref(null);
const htmlEl = ref(null);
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
    ensureCaretVisible(el);
  });
}

function onCaretMove(event) {
  ensureCaretVisible(event?.target);
}

// 键盘态会隐藏排版工具栏，待布局稳定后再校准一次光标位置
watch(keyboardOpen, (open) => {
  if (!open) return;
  nextTick(() => {
    requestAnimationFrame(() => ensureCaretVisible(contentEl.value || htmlEl.value));
  });
});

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

function catColor(id) {
  return cats.value.find((cat) => String(cat.nasId) === String(id ?? "0"))?.color || "";
}

function catName(id) {
  return cats.value.find((cat) => String(cat.nasId) === String(id ?? "0"))?.name || "";
}

/** 关键字与置顶过滤后的完整列表：数据一次性由 noteList 返回，limit 只作用于展示切片。 */
const filtered = computed(() => {
  const key = keyword.value.trim().toLowerCase();
  return rows.value.filter((row) => {
    if (row.archived) return false;
    if (onlyPinned.value && !row.pinned) return false;
    return !key || `${row.title ?? ""} ${row.content ?? ""}`.toLowerCase().includes(key);
  });
});

const visible = computed(() => filtered.value.slice(0, limit.value));

/** 是否还有下一页：基于过滤后列表，避免搜索时出现「可加载」却点不出新数据。 */
const hasMore = computed(() => filtered.value.length > limit.value);

function previewText(content) {
  const firstLine = markdownToPlainText(content).replace(/\r/g, "").split("\n")[0];
  const chars = Array.from(firstLine);
  return chars.length > 35 ? `${chars.slice(0, 35).join("")}…` : firstLine;
}

/** 列表摘要：HTML 便签用后端已去标签的 preview，纯文本取首行，Markdown 去标记取首行。 */
function summaryText(row) {
  if (Number(row.types) === NOTE_TYPE.HTML && row.preview) {
    return row.preview;
  }
  if (Number(row.types) === NOTE_TYPE.TEXT) {
    const firstLine = String(row.content || "").replace(/\r/g, "").split("\n")[0];
    const chars = Array.from(firstLine);
    return chars.length > 35 ? `${chars.slice(0, 35).join("")}…` : firstLine;
  }
  return previewText(row.content);
}

const menuItems = computed(() => {
  // 选择模式下不提供同步，仅保留选择/导出相关操作。
  if (selectMode.value) {
    return [
      { key: "selectAll", labelKey: "common.action.selectAll" },
      { key: "invert", labelKey: "common.action.invertSelection" },
      { key: "exitSelect", labelKey: "common.action.exitSelect" },
      { key: "divider3", divider: true },
      { key: "exportFile", labelKey: "common.action.exportFile" },
    ];
  }
  return [
    { key: "viewAll", labelKey: "app.notes.viewAll", selected: !onlyPinned.value },
    { key: "viewPinned", labelKey: "app.notes.viewPinned", selected: onlyPinned.value },
    { key: "manageFolders", labelKey: "app.notes.manageFolders" },
    { key: "divider1", divider: true },
    { key: "sync", labelKey: "common.action.sync" },
    { key: "select", labelKey: "common.action.select" },
    { key: "divider2", divider: true },
    { key: "importFile", labelKey: "common.action.importFile" },
  ];
});

async function load() {
  limit.value = PAGE_SIZE;
  await loadCats();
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

function blankForm(type = NOTE_TYPE.TEXT) {
  // 随手速记默认纯文本，新建时可从 FAB 弹出菜单选择富文本或 Markdown
  form.value = { id: "", types: normalizeNoteType(type), catId: "0", title: "", content: "", folder: "", source: "", color: 0, sourceId: "", reminderTime: 0, priority: 0, pinned: false, archived: false };
  original.value = "";
}

async function loadCats() {
  try {
    cats.value = (await noteCatList()) ?? [];
  } catch (e) {
    error.value = errorText(e);
    cats.value = [];
  }
}

function openFolderDialog(manage) {
  folderName.value = catName(form.value.catId) || "";
  folderColor.value = catColor(form.value.catId);
  folderTarget.value = cats.value.find((cat) => String(cat.nasId) === String(form.value.catId)) || null;
  folderDialog.value = manage ? "manage" : "set";
}

async function saveFolder() {
  const name = folderName.value.trim();
  if (!name) {
    error.value = t("app.notes.folderName");
    return;
  }
  const matched = cats.value.find((cat) => cat.name === name);
  // 目录名唯一：设置目录时手输已有名称直接吸附到原目录并沿用其颜色，不新建同名不同色目录
  if (matched && String(matched.id) !== String(folderTarget.value?.id ?? "")) {
    if (folderDialog.value === "set") {
      form.value.catId = String(matched.nasId);
      folderDialog.value = "";
      return;
    }
    error.value = t("app.notes.folderNameDuplicate");
    return;
  }
  try {
    const saved = await noteCatSave({
      id: folderTarget.value?.id,
      name,
      color: folderColor.value,
      od: folderTarget.value?.od ?? cats.value.length,
    });
    form.value.catId = String(saved.nasId);
    await loadCats();
    if (folderDialog.value === "set") {
      folderDialog.value = "";
    } else {
      folderTarget.value = saved;
      folderName.value = saved.name;
      folderColor.value = saved.color;
    }
  } catch (e) {
    error.value = errorText(e);
  }
}

async function updateCat(cat) {
  const name = String(cat.name ?? "").trim();
  if (!name) {
    error.value = t("app.notes.folderName");
    await loadCats();
    return;
  }
  if (cats.value.some((item) => item.name === name && String(item.id) !== String(cat.id))) {
    error.value = t("app.notes.folderNameDuplicate");
    await loadCats();
    return;
  }
  try {
    const saved = await noteCatSave({
      id: cat.id,
      name,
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

async function confirmCatDelete() {
  const cat = pendingCatDelete.value;
  if (!cat) return;
  try {
    await noteCatDelete(cat.id);
    pendingCatDelete.value = null;
    if (String(form.value.catId) === String(cat.nasId)) form.value.catId = "0";
    await loadCats();
    await load();
  } catch (e) {
    error.value = errorText(e);
  }
}

function openCreate(type = NOTE_TYPE.TEXT) {
  blankForm(type);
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
    catId: String(row.catId ?? "0"),
    source: row.source || "",
    color: Number(row.color ?? 0),
    sourceId: row.sourceId || "",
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
  // 优先使用手动填写的标题；留空时由正文首行自动回填
  let plain = String(form.value.content || "").replace(/\r/g, "");
  if (form.value.types === NOTE_TYPE.HTML) {
    plain = htmlToText(plain);
  } else if (form.value.types === NOTE_TYPE.MARKDOWN) {
    plain = markdownToPlainText(plain);
  }
  const derived = Array.from(
    plain.split("\n").map((line) => line.trim()).find(Boolean) || "",
  ).slice(0, 256).join("");
  const content = form.value.content.trim();
  const rawTitle = form.value.title.trim();
  if (!rawTitle && !content) {
    error.value = t("app.notes.emptyContent");
    return;
  }
  const title = rawTitle || derived || t("app.notes.untitled");
  form.value.title = title;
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
    id: row.sourceId || String(row.id),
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
    result.source = row.source;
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

function importSourceId(item) {
  const explicit = String(item.sourceId ?? item.id ?? "").trim();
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

/** 系统文件选择器返回后先展示所选文件，由用户确认再导入；取消选择不报错。 */
function onImportPick(event) {
  const file = event.target.files?.[0];
  event.target.value = "";
  if (!file) {
    return;
  }
  pendingImportFile.value = file;
  dialog.value = "import";
}

async function confirmImportFile() {
  const file = pendingImportFile.value;
  if (!file) {
    return;
  }
  pendingImportFile.value = null;
  dialog.value = null;
  try {
    const list = await readJsonFile(file);
    let count = 0;
    for (const item of list) {
      const source = String(item.source ?? item.sourceApp ?? "");
      const sourceId = importSourceId(item);
      const duplicated = rows.value.some(
        (row) => row.sourceId === sourceId && (row.source || "nas") === (source || "nas"),
      );
      if (duplicated) {
        continue;
      }
      const saved = await noteSave({
        types: normalizeNoteType(item.types ?? NOTE_TYPE.TEXT),
        title: String(item.title ?? ""),
        content: String(item.content ?? ""),
        folder: item.folder || "",
        catId: (item.catId != null
          ? cats.value.find(
              (cat) =>
                String(cat.nasId) === String(item.catId) ||
                String(cat.id) === String(item.catId),
            )
          : null)?.nasId ?? cats.value.find((cat) => cat.name === item.folder)?.nasId ?? "0",
        source,
        sourceId,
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
  // 移动端经 WebView 下载到默认 Download 目录，无保存对话框，明确提示路径便于查找。
  notice.value = t("app.notes.exportPath", { count: chosen.length, path: `Download/${name}` });
}

const editorMenu = computed(() => [
  { key: "manageFolders", labelKey: "app.notes.manageFolders" },
  { key: "divider", divider: true },
  { key: "delete", labelKey: "common.action.delete", danger: true, disabled: !form.value.id },
]);

function onEditorMenu(key) {
  if (key === "pinned") form.value.pinned = !form.value.pinned;
  else if (key === "setFolder") openFolderDialog(false);
  else if (key === "manageFolders") openFolderDialog(true);
  else if (key === "delete") requestDelete(form.value);
}

function onHtmlInput(event) {
  form.value.content = event.target.innerHTML;
  ensureCaretVisible(event.target);
}

function execHtml(command, value = null) {
  htmlEl.value?.focus();
  document.execCommand(command, false, value);
  if (htmlEl.value) form.value.content = htmlEl.value.innerHTML;
}

async function setViewMode(pinnedOnly) {
  onlyPinned.value = pinnedOnly;
  try {
    await setSetting(VIEW_MODE_KEY, pinnedOnly ? "1" : "0");
  } catch (e) {
    error.value = errorText(e);
  }
}

function onMenu(key) {
  if (key === "viewAll") setViewMode(false);
  else if (key === "viewPinned") setViewMode(true);
  else if (key === "manageFolders") openFolderDialog(true);
  else if (key === "sync") sync();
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
  getSetting(VIEW_MODE_KEY)
    .then((value) => { onlyPinned.value = value === "1"; })
    .catch(() => {});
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
          <ScSwipeRow
            v-for="row in visible"
            :key="row.id"
            class="notes-swipe"
            :actions="selectMode ? [] : swipeActions(row)"
            @action="(key) => onSwipeAction(row, key)"
            @click="selectMode ? toggleSelect(row) : openEdit(row)"
          >
            <ScCard flush>
              <span
                class="cell-rail"
                :style="{ background: catColor(row.catId) || 'transparent' }"
              ></span>
              <div class="ap-card-btn">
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
                    <ScIcon v-if="row.pinned" class="ap-star" name="push_pin" :filled="true" size="14" />
                  </div>
                  <span class="cell-sub">{{ summaryText(row) || "—" }}</span>
                  <span class="cell-meta">
                    <span>{{ formatShortTime(row.modifyTime || row.createTime) }}</span>
                    <span class="cell-tag">{{ row.source || "nas" }}</span>
                  </span>
                </div>
              </div>
            </ScCard>
          </ScSwipeRow>
        </ScList>
        <!-- 标准 ScLoadMore：上滑加载 + 加载中 / 没有更多数据了三态；本地切片无请求中态，loading 恒 false -->
        <ScLoadMore :has-more="hasMore" :count="visible.length" @load="loadMore" />
        <p v-if="!visible.length" class="ap-empty notes-empty" @click="fab?.open()">{{ $t("app.notes.empty") }}</p>
      </ScPanel>

      <ScFab
        v-if="!selectMode"
        ref="fab"
        :items="ADD_MENU_ITEMS"
        :aria-label="$t('app.notes.new')"
        @select="openCreate"
      >
        <ScIcon name="add" />
      </ScFab>
      <input ref="fileInput" type="file" accept="application/json,.json" hidden @change="onImportPick" />
    </template>

    <ScFullscreenDialog v-else :open="true" :title='form.id ? $t("app.notes.edit") : $t("app.notes.new")' :back="requestCloseEditor"
      :body-class="['notes-editor-body']">
      <template #actions>
        <ScPopupMenu :items="editorMenu" align="end" :aria-label="$t('app.notes.more')" @select="onEditorMenu" />
      </template>
      <template #footer>
        <div class="notes-footer">
          <ScButton type="primary" block @click="save">{{ $t("common.action.save") }}</ScButton>
        </div>
      </template>
        <div class="notes-bar">
          <ScInputGroup class="notes-title-group">
              <ScButton
                icon
                :title="$t(form.pinned ? 'app.notes.unpinned' : 'app.notes.pinned')"
                :aria-label="$t(form.pinned ? 'app.notes.unpinned' : 'app.notes.pinned')"
                @click="onEditorMenu('pinned')"
              >
                <ScIcon
                  class="notes-star"
                  :class="{ active: form.pinned }"
                  name="push_pin"
                  :filled="form.pinned"
                  size="18"
                />
              </ScButton>
            <input
              v-model="form.title"
              class="input notes-title-input"
              type="text"
              :placeholder="$t('app.notes.titlePlaceholder')"
              maxlength="256"
            />
            <ScButton
              :title="$t('app.notes.setFolder')"
              :aria-label="$t('app.notes.setFolder')"
              @click="onEditorMenu('setFolder')"
            >
              <ScIcon name="folder" :color="catColor(form.catId)" />
              <span class="notes-cat-name">{{ catName(form.catId) || $t("app.notes.folderDefault") }}</span>
            </ScButton>
          </ScInputGroup>
        </div>
        <ScCard bare class="notes-content" :class="{ 'is-keyboard-open': keyboardOpen }">
          <template v-if="form.types === NOTE_TYPE.HTML">
            <div class="ap-md-toolbar">
              <button type="button" @click="execHtml('bold')"><strong>B</strong></button>
              <button type="button" @click="execHtml('italic')"><em>I</em></button>
              <button type="button" @click="execHtml('insertUnorderedList')">•</button>
              <button type="button" @click="execHtml('insertOrderedList')">1.</button>
              <button type="button" @click="execHtml('createLink', 'https://')">🔗</button>
            </div>
            <div
              ref="htmlEl"
              class="notes-html-body"
              contenteditable="true"
              @input="onHtmlInput"
              @focus="onCaretMove"
              @click="onCaretMove"
              @keyup="onCaretMove"
              @pointerup="onCaretMove"
              v-html="form.content"
            ></div>
          </template>
          <template v-else-if="form.types === NOTE_TYPE.MARKDOWN">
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
              class="notes-text-body"
              :placeholder="$t('app.notes.quickCapture')"
              @focus="onCaretMove"
              @click="onCaretMove"
              @keyup="onCaretMove"
              @pointerup="onCaretMove"
              @select="onCaretMove"
            ></textarea>
            <div v-else class="md-body ap-md-preview" v-html="renderedContent"></div>
          </template>
          <textarea
            v-else
            v-model="form.content"
            class="notes-text-body"
            :placeholder="$t('app.notes.quickCapture')"
            @focus="onCaretMove"
            @click="onCaretMove"
            @keyup="onCaretMove"
            @pointerup="onCaretMove"
            @select="onCaretMove"
          ></textarea>
          <span class="ap-count">{{ $t("app.notes.charCount", { count: form.content.length }) }}</span>
        </ScCard>
    </ScFullscreenDialog>

    <ScDialog :open="!!dialog"
      :title="dialog === 'delete' ? $t('common.action.delete') : dialog === 'export' ? $t('app.base.exportFormat') : dialog === 'import' ? $t('common.action.importFile') : dialog === 'discard' ? $t('app.base.unsavedTitle') : ''"
      @close="dialog = null; pendingImportFile = null">
      <p v-if="dialog === 'delete'" class="ap-hint">
        {{ $t("common.message.deleteConfirmIrreversible", { name: form.title || $t("app.notes.untitled") }) }}
      </p>
      <p v-else-if="dialog === 'discard'" class="ap-hint">{{ $t("app.base.unsavedConfirm") }}</p>
      <p v-else-if="dialog === 'import'" class="ap-hint">
        {{ $t("app.notes.importFileConfirm", { name: pendingImportFile?.name }) }}
      </p>
      <template #actions>
        <template v-if="dialog === 'delete'">
          <ScButton @click="dialog = null">{{ $t("common.action.cancel") }}</ScButton>
          <ScButton type="danger" @click="confirmDelete">{{ $t("common.action.delete") }}</ScButton>
        </template>
        <template v-else-if="dialog === 'import'">
          <ScButton @click="dialog = null; pendingImportFile = null">{{ $t("common.action.cancel") }}</ScButton>
          <ScButton type="primary" @click="confirmImportFile">{{ $t("common.action.confirm") }}</ScButton>
        </template>
        <template v-else-if="dialog === 'discard'">
          <ScButton @click="dialog = null">{{ $t("common.action.cancel") }}</ScButton>
          <ScButton type="danger" @click="dialog = null; editor = false">{{ $t("app.base.discard") }}</ScButton>
          <ScButton type="primary" @click="dialog = null; save()">{{ $t("common.action.save") }}</ScButton>
        </template>
        <template v-else>
          <ScButton @click="exportRows('json')">JSON</ScButton>
          <ScButton @click="exportRows('md')">Markdown</ScButton>
          <ScButton @click="exportRows('txt')">TXT</ScButton>
        </template>
      </template>
    </ScDialog>
    <ScDialog :open="folderDialog === 'set'" :title="$t('app.notes.setFolder')" @close="folderDialog = ''">
      <div class="notes-folder-form">
        <input v-model="folderName" class="ap-input" :placeholder="$t('app.notes.folderDefault')" />
        <div class="notes-folder-pills">
          <button v-for="cat in cats" :key="cat.id" type="button" class="notes-folder-pill" @click="folderTarget = cat; folderName = cat.name; folderColor = cat.color || ''">
            <span v-if="cat.color" class="notes-folder-dot" :style="{ background: cat.color }"></span>
            {{ cat.name }}
          </button>
          <button type="button" class="notes-folder-pill" @click="folderTarget = null; folderName = ''; folderColor = ''">{{ $t("app.notes.folderDefault") }}</button>
        </div>
        <div class="notes-folder-palette">
          <button v-for="color in PALETTE" :key="color" type="button" class="notes-folder-swatch" :class="{ active: folderColor === color }" :style="{ background: color }" @click="folderColor = folderColor === color ? '' : color"></button>
        </div>
        <p class="ap-hint">{{ $t("app.notes.folderColorHint") }}</p>
      </div>
      <template #actions>
        <ScButton @click="folderDialog = ''">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton @click="saveFolder">{{ $t("common.action.save") }}</ScButton>
      </template>
    </ScDialog>

    <ScDialog :open="folderDialog === 'manage'" :title="$t('app.notes.manageFolders')" @close="folderDialog = ''">
      <div class="notes-folder-form">
        <div v-for="cat in cats" :key="cat.id" class="notes-folder-row">
          <input v-model="cat.name" class="ap-input" @change="updateCat(cat)" />
          <select v-model="cat.color" class="ap-input notes-folder-select" @change="updateCat(cat)">
            <option value="">{{ $t("app.notes.folderColor") }}</option>
            <option v-for="color in PALETTE" :key="color" :value="color">{{ color }}</option>
          </select>
          <button type="button" class="notes-folder-del" @click="pendingCatDelete = cat">×</button>
        </div>
        <p v-if="!cats.length" class="ap-hint">{{ $t("app.notes.folderDefault") }}</p>
        <p class="ap-hint">{{ $t("app.notes.folderOnlineOnly") }}</p>
      </div>
      <template #actions>
        <ScButton @click="folderDialog = ''">{{ $t("common.action.done") }}</ScButton>
      </template>
    </ScDialog>

    <ScDialog :open="!!pendingCatDelete" :title="$t('app.notes.folderDelete')" @close="pendingCatDelete = null">
      <p class="ap-hint">{{ $t("app.notes.folderDeleteConfirm", { name: pendingCatDelete?.name }) }}</p>
      <template #actions>
        <ScButton @click="pendingCatDelete = null">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="danger" @click="confirmCatDelete">{{ $t("common.action.delete") }}</ScButton>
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

/* 卡片自带圆角与背景，滑动行容器透明以免圆角处露出底色 */
.notes-swipe,
.notes-swipe :deep(.sc-swipe__front) {
  background: transparent;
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
  flex: none;
  color: #d4a574;
}

.notes-empty {
  position: absolute;
  top: 0;
  right: 0;
  bottom: 0;
  left: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 16px;
  color: var(--sc-primary);
  font-size: 16px;
}

:deep(.sc-fullscreen-dialog__body.notes-editor-body) {
  display: flex;
  flex-direction: column;
  min-height: 0;
}

.notes-content {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 8px;
  min-height: 0;
  margin-top: 8px;
  padding: 16px;
  overflow-y: auto;
}

/* @compat[android-ime] 键盘态仅隐藏排版工具栏，把高度让给正文并避免误触收起键盘；
   B 类：宿主键盘收缩不可靠时触发，边距保持常态不收紧（WebView 升级后可随键盘适配一并移除） */
.notes-content.is-keyboard-open .ap-md-toolbar {
  display: none;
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

.notes-bar {
  display: flex;
  align-items: center;
}

.notes-title-group {
  flex: 1;
  width: 0;
}

.notes-title-group > .input {
  flex: 1;
  width: 0;
}

.notes-title-group > :deep(.sc-button--icon) {
  height: 32px;
  min-height: 32px;
}

.notes-cat-name {
  max-width: 76px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.notes-star {
  color: var(--sc-on-surface-hint);
}

.notes-star.active {
  color: #d4a574;
}

.notes-footer {
  padding: 12px 16px;
  border-top: 1px solid var(--sc-outline);
}

.notes-text-body,
.notes-html-body {
  flex: 1;
  min-height: 0;
  width: 100%;
  overflow-y: auto;
  border: 0;
  outline: none;
  resize: none;
  background: transparent;
  color: var(--sc-on-surface);
  font-size: 15px;
  line-height: 1.6;
}

.notes-folder-form {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.notes-folder-pills,
.notes-folder-palette {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.notes-folder-pill {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 4px 10px;
  border: 1px solid var(--sc-outline);
  border-radius: 6px;
  background: transparent;
  color: var(--sc-on-surface);
  font-size: 12px;
}

.notes-folder-dot {
  width: 10px;
  height: 10px;
  border-radius: 50%;
}

.notes-folder-swatch {
  width: 24px;
  height: 24px;
  border: 2px solid transparent;
  border-radius: 50%;
}

.notes-folder-swatch.active {
  border-color: var(--sc-on-surface);
}

.notes-folder-row {
  display: flex;
  align-items: center;
  gap: 6px;
}

.notes-folder-select {
  width: 110px;
}

.notes-folder-del {
  border: 0;
  background: transparent;
  color: var(--sc-error);
  font-size: 18px;
  cursor: pointer;
}
</style>
