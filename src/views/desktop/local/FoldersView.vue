/**
 * 同步目录视图（桌面端）：表格 + 分页 + 列设置 + 导出。
 * 移动端入口已抽至 src/views/mobile/local/FoldersView.vue，经 mobileNav.js 独立注册。
 */
<script setup>
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import ColumnSettings from "@/components/ColumnSettings.vue";
import DataTable from "@/components/DataTable.vue";
import PageShell from "@/components/PageShell.vue";
import SyncFolderEditor from "@/views/common/SyncFolderEditor.vue";
import {
  syncFolderList,
  syncScan,
  syncStart,
  syncStatus,
  syncStop,
  terminalStatus,
} from "@/api";
import { t } from "@/i18n";
import { useColumnSettings } from "@/composables/useColumnSettings";
import { useTable } from "@/composables/useTable";
import { useTableExport } from "@/composables/useTableExport";
import { usePageToast } from "@/composables/useToast";
import { PAGE, REMOTE_NODE, WATCH } from "@/enums";
import { errorText, formatTime } from "@/utils/format";
import { syncModeText } from "@/utils/sync";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { openFolderFiles } from "@/views/common/folderFiles";
import { filterLogsByFolder } from "@/views/common/logFilter";

const { items, total, totalPages, page, canPrev, canNext, loading, error, load, changePage } = useTable({
  fetcher: ({ page: current, limit }) => syncFolderList(current, limit),
  pageSize: PAGE.SIZE,
});

const folderStatus = ref({});
const busy = ref(false);
const notice = ref("");
usePageToast({ error, notice });

const editorOpen = ref(false);
const editorItem = ref(null);
const terminalCodes = ref("");

const WATCH_TEXT = {
  [WATCH.IDLE]: "sync.tasks.state.pending",
  [WATCH.RUNNING]: "sync.tasks.state.running",
  [WATCH.PAUSED]: "sync.tasks.state.paused",
  [WATCH.STOPPED]: "sync.tasks.state.stopped",
};

const ACTIONS = {
  start: { run: syncStart, messageKey: "sync.tasks.notice.started" },
  stop: { run: syncStop, messageKey: "sync.tasks.notice.stopped" },
  scan: { run: syncScan, messageKey: "sync.tasks.notice.scan" },
};

const editorStatus = computed(() => {
  const id = editorItem.value?.id;
  return id == null ? null : (folderStatus.value[String(id)] ?? null);
});

const FOLDER_COLUMNS = [
  { key: "name", label: "common.name", width: 180, value: (row) => row.name },
  { key: "localPath", label: "sync.folders.localDir", width: 200, class: "cell-path",
    value: (row) => localPathText(row.localPath) },
  { key: "remotePath", label: "sync.folders.remoteDir", width: 220, class: "cell-path",
    value: (row) => `${nodeLabel(row.remoteNode)} ${row.remotePath}` },
  { key: "sync", label: "sync.col.direction", width: 100, class: "col-type", value: (row) => syncModeText(row.sync) },
  { key: "status", label: "sync.col.status", width: 190, class: "col-status", value: (row) => statusText(row) },
  { key: "pending", label: "sync.col.pending", width: 110, class: "col-count",
    value: (row) => pendingText(row) },
  { key: "lastTime", label: "sync.tasks.lastSync", width: 150, class: "col-time",
    value: (row) => formatTime(task(row).lastTime) },
  { key: "error", label: "sync.tasks.error", width: 0, minWidth: 120, class: "cell-error",
    value: (row) => task(row).error || "—" },
  { key: "actions", label: "common.actions", width: 220, class: "col-actions" },
];

const { columns, visibleColumns, load: loadColumns, toggle: toggleColumn, move: moveColumn,
  setWidth: setColumnWidth, reset: resetColumns } = useColumnSettings("folders.columns", FOLDER_COLUMNS);

const columnPanelOpen = ref(false);
const exportMenuOpen = ref(false);

function toggleExportMenu() { exportMenuOpen.value = !exportMenuOpen.value; columnPanelOpen.value = false; }
function pickExport(format) { exportMenuOpen.value = false; exportList(format); }
function closeMenusOnOutsideClick(event) {
  if (!event.target.closest(".footer-tools")) { exportMenuOpen.value = false; columnPanelOpen.value = false; }
}

const exportColumns = computed(() => visibleColumns.value.filter((c) => c.key !== "actions"));
const { exporting, exportList: runExport } = useTableExport({ rows: items, columns: exportColumns, prefix: "folders" });

async function exportList(format) {
  if (exporting.value || items.value.length === 0) return;
  error.value = ""; notice.value = "";
  try {
    const path = await runExport(format);
    if (path) notice.value = t("files.table.exported", { path });
  } catch (e) { error.value = errorText(e); }
}

async function refresh() {
  await refreshStatus();
  await load();
}

async function refreshStatus() {
  const status = await syncStatus(1, 0);
  const map = {};
  for (const item of status?.items ?? []) map[String(item.folderId)] = item;
  folderStatus.value = map;
}

let statusTimer = null;
function startStatusTimer() {
  if (statusTimer) return;
  statusTimer = setInterval(() => { refreshStatus().catch(() => {}); }, 5000);
}
function stopStatusTimer() {
  if (statusTimer) { clearInterval(statusTimer); statusTimer = null; }
}

function openCreate() {
  notice.value = "";
  editorItem.value = null;
  editorOpen.value = true;
}

function openEdit(row) {
  notice.value = "";
  editorItem.value = row;
  editorOpen.value = true;
}

async function onEditorSaved() {
  editorOpen.value = false; error.value = "";
  notice.value = t("sync.folders.saved");
  await refresh();
}

function task(row) {
  return folderStatus.value[String(row.id)] ?? {};
}

function pendingText(row) {
  const info = task(row);
  return `${info.pendingUpload ?? 0}/${info.pendingDownload ?? 0}`;
}

function statusText(row) {
  const key = WATCH_TEXT[task(row).watch];
  return key ? t(key) : t("sync.tasks.state.pending");
}

function isRunning(row) {
  return task(row).watch === WATCH.RUNNING;
}

async function run(row, kind) {
  const action = ACTIONS[kind];
  if (!action || busy.value) return;
  busy.value = true;
  error.value = "";
  notice.value = "";
  try {
    await action.run(row.id);
    notice.value = t("sync.taskNotice", {
      name: row.name || row.id,
      message: t(action.messageKey),
    });
    await refresh();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

function openFolderSync(row) {
  openFolderFiles(row);
  goTo(PAGE_KEYS.sync);
}

function openFolderLogs(row) {
  filterLogsByFolder(row);
  goTo(PAGE_KEYS.logs);
}

function nodeLabel(node) {
  const nodes = [
    { value: REMOTE_NODE.DEVICE, label: "sync.node.devices" },
    { value: REMOTE_NODE.PUBLIC, label: "sync.node.public" },
    { value: REMOTE_NODE.SECRET, label: "sync.node.secret" },
  ];
  const item = nodes.find((e) => e.value === node);
  return item ? t(item.label) : t("sync.node.unknown", { node });
}

function localPathText(path) {
  return String(path ?? "").trim().startsWith("media://") ? t("sync.folders.albumName") : path;
}

async function loadTerminalCodes() {
  try {
    const info = await terminalStatus();
    terminalCodes.value = info?.terminal_codes ?? "";
  } catch {
    terminalCodes.value = "";
  }
}

onMounted(async () => {
  document.addEventListener("click", closeMenusOnOutsideClick);
  await loadColumns();
  startStatusTimer();
  await refresh();
  loadTerminalCodes();
});

onBeforeUnmount(() => {
  stopStatusTimer();
  document.removeEventListener("click", closeMenusOnOutsideClick);
});
</script>

<template>
  <PageShell fill :title="$t('menu.folders')" :description="$t('sync.folders.description')">
    <div class="toolbar">
      <div class="toolbar-group">
        <button type="button" class="btn btn-primary" :disabled="busy" @click="openCreate">
          {{ $t("sync.folders.create") }}
        </button>
      </div>
    </div>

    <div v-if="error" class="notice">{{ error }}</div>
    <div v-else-if="notice" class="notice success">{{ notice }}</div>

    <DataTable class="table-body" :columns="visibleColumns" :rows="items"
      :selectable="false" :loading="loading" :empty-text="$t('sync.folders.empty')">
      <template #cell-name="{ row }">
        <button type="button" class="folder-link" :title="$t('menu.syncFiles')" @click="openFolderSync(row)">{{ row.name }}</button>
      </template>
      <template #cell-localPath="{ row }">
        <span :title="row.localPath">{{ localPathText(row.localPath) }}</span>
      </template>
      <template #cell-remotePath="{ row }">
        <span class="tag">{{ nodeLabel(row.remoteNode) }}</span>
        <span :title="row.remotePath">{{ row.remotePath }}</span>
      </template>
      <template #cell-sync="{ row }">{{ syncModeText(row.sync) }}</template>
      <template #cell-pending="{ row }">
        <button type="button" class="pending-link" :title="$t('menu.logs')" @click="openFolderLogs(row)">{{ pendingText(row) }}</button>
      </template>
      <template #cell-lastTime="{ row }">{{ formatTime(task(row).lastTime) }}</template>
      <template #cell-error="{ row }"><span :title="task(row).error">{{ task(row).error || "—" }}</span></template>
      <template #cell-status="{ row }">
        <div class="task-status">
          <span class="state" :class="{ on: isRunning(row) }">{{ statusText(row) }}</span>
          <button
            v-if="isRunning(row)"
            type="button"
            class="icon-btn task-action stop"
            :title="$t('sync.tasks.stop')"
            :aria-label="$t('sync.tasks.stop')"
            :disabled="busy"
            @click="run(row, 'stop')"
          ><AppIcon name="stop" /></button>
          <button
            v-else
            type="button"
            class="icon-btn task-action start"
            :title="$t('sync.tasks.start')"
            :aria-label="$t('sync.tasks.start')"
            :disabled="busy"
            @click="run(row, 'start')"
          ><AppIcon name="play" /></button>
        </div>
      </template>
      <template #cell-actions="{ row }">
        <div class="row-actions">
          <button type="button" class="btn" :disabled="busy || isRunning(row)" @click="openEdit(row)">{{ $t("common.edit") }}</button>
          <button type="button" class="btn" :disabled="busy || task(row).watch === WATCH.STOPPED" @click="run(row, 'scan')">{{ $t("sync.tasks.scan") }}</button>
        </div>
      </template>
    </DataTable>

    <div class="toolbar table-footer">
      <div class="toolbar-group">
        <span class="toolbar-text">{{ $t("sync.folders.total", { count: total }) }}</span>
        <div class="pager">
          <button type="button" class="btn" :disabled="!canPrev || loading" @click="changePage(-1)">{{ $t("files.prevPage") }}</button>
          <span class="pager-text">{{ $t("files.table.pageInfo", { page, pages: totalPages }) }}</span>
          <button type="button" class="btn" :disabled="!canNext || loading" @click="changePage(1)">{{ $t("files.nextPage") }}</button>
        </div>
      </div>
      <div class="footer-tools">
        <div class="tool-menu">
          <button type="button" class="icon-btn" :title="$t('files.table.export')"
            :aria-label="$t('files.table.export')" :disabled="items.length === 0 || exporting" @click="toggleExportMenu">
            <AppIcon name="download" />
          </button>
          <div v-if="exportMenuOpen" class="tool-popover export-menu">
            <button type="button" class="menu-item" @click="pickExport('csv')">{{ $t("files.table.exportCsv") }}</button>
            <button type="button" class="menu-item" @click="pickExport('json')">{{ $t("files.table.exportJson") }}</button>
          </div>
        </div>
        <ColumnSettings v-model:open="columnPanelOpen" :columns="columns"
          :visible-count="visibleColumns.length" :title="$t('files.table.columns')"
          :auto-label="$t('files.table.columnAuto')" :reset-label="$t('files.table.columnReset')"
          @toggle="toggleColumn" @move="moveColumn" @width="setColumnWidth" @reset="resetColumns" />
      </div>
    </div>
  </PageShell>

  <SyncFolderEditor
    v-if="editorOpen"
    :folder="editorItem"
    :status="editorStatus"
    :terminal-codes="terminalCodes"
    @close="editorOpen = false"
    @saved="onEditorSaved"
  />
</template>

<style scoped>
.table-body :deep(.cell-path) { max-width: 280px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.table-body :deep(.cell-error) { max-width: 220px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--danger); }
.folder-link { padding: 0; border: 0; background: transparent; color: var(--brand); font-weight: 600; text-align: left; cursor: pointer; }
.folder-link:hover { text-decoration: underline; }
.pending-link { padding: 0; border: 0; background: transparent; color: var(--brand); cursor: pointer; font-variant-numeric: tabular-nums; }
.pending-link:hover { text-decoration: underline; }
.tag { display: inline-block; margin-right: 6px; padding: 1px 6px; border-radius: 4px; background: var(--hover); color: var(--muted); font-size: 12px; }
.task-status { display: flex; align-items: center; gap: 8px; white-space: nowrap; }
.task-status .state { min-width: 42px; }
.task-action { width: 26px; height: 26px; }
:deep(.task-action svg) { width: 14px; height: 14px; }
.task-action.start { color: var(--brand); }
.task-action.stop { color: var(--danger); }
.state { color: var(--muted); font-size: 12px; }
.state.on { color: var(--success); }
</style>
