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
  syncFolderDelete,
  syncFolderList,
  syncFolderSave,
  syncFolderSetEnabled,
  syncFolderRestore,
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
import { PAGE, REMOTE_NODE, SYNC_MODE } from "@/enums";
import { errorText } from "@/utils/format";
import { syncModeText } from "@/utils/sync";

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
const deleting = ref(null);
const terminalCodes = ref("");

const editorStatus = computed(() => {
  const id = editorItem.value?.id;
  return id == null ? null : (folderStatus.value[String(id)] ?? null);
});

const FOLDER_COLUMNS = [
  { key: "name", label: "common.name", width: 0, value: (row) => row.name },
  { key: "localPath", label: "sync.folders.localDir", width: 220, class: "cell-path",
    value: (row) => localPathText(row.localPath) },
  { key: "remotePath", label: "sync.folders.remoteDir", width: 260, class: "cell-path",
    value: (row) => `${nodeLabel(row.remoteNode)} ${row.remotePath}` },
  { key: "sync", label: "sync.col.direction", width: 110, class: "col-type", value: (row) => syncModeText(row.sync) },
  { key: "enabled", label: "common.status", width: 90, class: "col-type",
    value: (row) => (row.enabled ? t("common.enabled") : t("common.disabled")) },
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

async function onEditorDeleted() {
  editorOpen.value = false; error.value = "";
  notice.value = t("sync.folders.deleted");
  await refresh();
}

async function toggle(item) {
  busy.value = true; error.value = "";
  try {
    await syncFolderSetEnabled(item.id, !item.enabled);
    await refresh();
  } catch (e) { error.value = errorText(e); } finally { busy.value = false; }
}

async function remove() {
  if (!deleting.value || busy.value) return;
  busy.value = true; error.value = "";
  try {
    await syncFolderDelete(deleting.value.id);
    deleting.value = null;
    notice.value = t("sync.folders.deleted");
    await refresh();
  } catch (e) { error.value = errorText(e); } finally { busy.value = false; }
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
        <button type="button" class="btn primary" :disabled="busy" @click="openCreate">
          {{ $t("sync.folders.create") }}
        </button>
      </div>
    </div>

    <div v-if="error" class="notice">{{ error }}</div>
    <div v-else-if="notice" class="notice success">{{ notice }}</div>

    <DataTable class="table-body" :columns="visibleColumns" :rows="items"
      :selectable="false" :loading="loading" :empty-text="$t('sync.folders.empty')">
      <template #cell-localPath="{ row }">
        <span :title="row.localPath">{{ localPathText(row.localPath) }}</span>
      </template>
      <template #cell-remotePath="{ row }">
        <span class="tag">{{ nodeLabel(row.remoteNode) }}</span>
        <span :title="row.remotePath">{{ row.remotePath }}</span>
      </template>
      <template #cell-sync="{ row }">{{ syncModeText(row.sync) }}</template>
      <template #cell-enabled="{ row }">
        <span class="state" :class="row.enabled ? 'on' : 'off'">
          {{ row.enabled ? $t("common.enabled") : $t("common.disabled") }}
        </span>
      </template>
      <template #cell-actions="{ row }">
        <div class="row-actions">
          <button type="button" class="btn" :disabled="busy" @click="openEdit(row)">{{ $t("common.edit") }}</button>
          <button type="button" class="btn" :disabled="busy" @click="toggle(row)">
            {{ row.enabled ? $t("sync.folders.disable") : $t("sync.folders.enable") }}
          </button>
          <button type="button" class="btn" :disabled="busy" @click="deleting = row">{{ $t("common.delete") }}</button>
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
    @deleted="onEditorDeleted"
  />

  <div v-if="deleting" class="dialog-mask" @click.self="deleting = null">
    <div class="dialog">
      <h3 class="dialog-title">{{ $t("sync.folders.deleteTitle") }}</h3>
      <p class="dialog-text">{{ $t("sync.folders.deleteConfirm", { name: deleting.name }) }}</p>
      <div class="dialog-actions">
        <button type="button" class="btn" :disabled="busy" @click="deleting = null">{{ $t("common.cancel") }}</button>
        <button type="button" class="btn btn-danger" :disabled="busy" @click="remove">{{ $t("common.delete") }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.table-body :deep(.cell-path) { max-width: 320px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.tag { display: inline-block; margin-right: 6px; padding: 1px 6px; border-radius: 4px; background: var(--hover); color: var(--muted); font-size: 12px; }
.state { font-size: 12px; }
.state.on { color: var(--success); }
.state.off { color: var(--muted); }
</style>
