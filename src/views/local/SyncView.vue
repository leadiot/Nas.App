/**
 * 同步视图
 */
<script setup>
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import ColumnSettings from "@/components/ColumnSettings.vue";
import DataTable from "@/components/DataTable.vue";
import PageShell from "@/components/PageShell.vue";
import { syncScan, syncStart, syncStatus, syncStop } from "@/api";
import { useColumnSettings } from "@/composables/useColumnSettings";
import { useTable } from "@/composables/useTable";
import { useTableExport } from "@/composables/useTableExport";
import { t } from "@/i18n";
import { PAGE, SYNC_MODE, WATCH } from "@/enums";

const POLL_INTERVAL = PAGE.TASK_POLL_MS;

const SYNC_TEXT = {
  [SYNC_MODE.UPLOAD]: "sync.direction.uploadOnly",
  [SYNC_MODE.DOWNLOAD]: "sync.direction.downloadOnly",
  [SYNC_MODE.BOTH]: "sync.direction.bidirectional",
};

const WATCH_TEXT = {
  [WATCH.PAUSED]: "sync.tasks.state.paused",
  [WATCH.STOPPED]: "sync.tasks.state.stopped",
};

const ACTIONS = {
  start: { run: syncStart, messageKey: "sync.tasks.notice.started" },
  stop: { run: syncStop, messageKey: "sync.tasks.notice.stopped" },
  scan: { run: syncScan, messageKey: "sync.tasks.notice.scan" },
};

const {
  items,
  total,
  totalPages,
  page,
  canPrev,
  canNext,
  loading,
  error,
  load,
  changePage,
} = useTable({
  fetcher: ({ page: current, limit }) => syncStatus(current, limit),
  pageSize: PAGE.SIZE,
  rowKey: "folderId",
});

const busyIds = ref(new Set());
const notice = ref("");
const columnPanelOpen = ref(false);
const exportMenuOpen = ref(false);

let timer = null;

function errorText(e) {
  return e instanceof Error ? e.message : String(e);
}

function syncLabel(value) {
  const key = SYNC_TEXT[value];
  return key ? t(key) : "-";
}

function statusText(item) {
  if (item.running) {
    return t("sync.tasks.state.running");
  }
  const key = WATCH_TEXT[item.watch];
  return key ? t(key) : t("sync.tasks.state.pending");
}

function formatTime(value) {
  const seconds = Number(value ?? 0);
  if (!seconds) {
    return "-";
  }
  return new Date(seconds * 1000).toLocaleString();
}

function isBusy(item) {
  return busyIds.value.has(item.folderId);
}

const TASK_COLUMNS = [
  { key: "name", label: "common.name", width: 0, value: (row) => row.name || "-" },
  {
    key: "localPath",
    label: "sync.folders.localDir",
    width: 220,
    class: "cell-path",
    value: (row) => row.localPath || "-",
  },
  {
    key: "sync",
    label: "sync.col.direction",
    width: 100,
    class: "col-type",
    value: (row) => syncLabel(row.sync),
  },
  {
    key: "status",
    label: "common.status",
    width: 90,
    class: "col-type",
    value: (row) => statusText(row),
  },
  {
    key: "pendingUpload",
    label: "sync.tasks.pendingUpload",
    width: 100,
    class: "col-count",
    value: (row) => String(row.pendingUpload ?? 0),
  },
  {
    key: "pendingDownload",
    label: "sync.tasks.pendingDownload",
    width: 110,
    class: "col-count",
    value: (row) => String(row.pendingDownload ?? 0),
  },
  {
    key: "lastTime",
    label: "sync.tasks.lastSync",
    width: 160,
    class: "col-time",
    value: (row) => formatTime(row.lastTime),
  },
  {
    key: "error",
    label: "sync.tasks.error",
    width: 220,
    class: "cell-error",
    value: (row) => row.error || "-",
  },
  { key: "actions", label: "common.actions", width: 236, class: "col-actions" },
];

const {
  columns,
  visibleColumns,
  load: loadColumns,
  toggle: toggleColumn,
  move: moveColumn,
  setWidth: setColumnWidth,
  reset: resetColumns,
} = useColumnSettings("tasks.columns", TASK_COLUMNS);

function toggleExportMenu() {
  exportMenuOpen.value = !exportMenuOpen.value;
  columnPanelOpen.value = false;
}

function pickExport(format) {
  exportMenuOpen.value = false;
  exportList(format);
}

function closeMenusOnOutsideClick(event) {
  if (!event.target.closest(".footer-tools")) {
    exportMenuOpen.value = false;
    columnPanelOpen.value = false;
  }
}

// 操作列只用于页面交互，不参与导出
const exportColumns = computed(() =>
  visibleColumns.value.filter((column) => column.key !== "actions"),
);

const { exporting, exportList: runExport } = useTableExport({
  rows: items,
  columns: exportColumns,
  prefix: "tasks",
});

async function exportList(format) {
  if (exporting.value || items.value.length === 0) {
    return;
  }

  error.value = "";
  notice.value = "";

  try {
    const path = await runExport(format);
    if (path) {
      notice.value = t("files.table.exported", { path });
    }
  } catch (e) {
    error.value = errorText(e);
  }
}

function refresh() {
  notice.value = "";
  load();
}

async function run(item, kind) {
  const action = ACTIONS[kind];
  if (!action || isBusy(item)) {
    return;
  }

  busyIds.value.add(item.folderId);
  error.value = "";
  notice.value = "";

  try {
    await action.run(item.folderId);
    notice.value = t("sync.taskNotice", {
      name: item.name || item.folderId,
      message: t(action.messageKey),
    });
    await load({ silent: true });
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busyIds.value.delete(item.folderId);
  }
}

onMounted(async () => {
  document.addEventListener("click", closeMenusOnOutsideClick);
  await loadColumns();
  await load();
  timer = setInterval(() => load({ silent: true }), POLL_INTERVAL);
});

onBeforeUnmount(() => {
  document.removeEventListener("click", closeMenusOnOutsideClick);
  if (timer) {
    clearInterval(timer);
    timer = null;
  }
});
</script>

<template>
  <PageShell fill :title="$t('menu.sync')" :description="$t('sync.tasks.description')">
    <div class="toolbar">
      <div class="toolbar-group">
        <button type="button" class="btn" :disabled="loading" @click="refresh">
          {{ $t("common.refresh") }}
        </button>
      </div>
    </div>

    <div v-if="error" class="notice">{{ error }}</div>
    <div v-else-if="notice" class="notice success">{{ notice }}</div>

    <DataTable class="table-body" :columns="visibleColumns" :rows="items" :selectable="false" :loading="loading"
      :empty-text="$t('sync.tasks.empty')">
      <template #cell-status="{ row }">
        <span class="state" :class="{ on: row.running }">{{ statusText(row) }}</span>
      </template>
      <template #cell-error="{ row }">
        <span :title="row.error">{{ row.error || "-" }}</span>
      </template>
      <template #cell-actions="{ row }">
        <div class="row-actions">
          <button type="button" class="btn" :disabled="row.running || isBusy(row)" @click="run(row, 'start')">
            {{ $t("sync.tasks.start") }}
          </button>
          <button type="button" class="btn" :disabled="!row.running || isBusy(row)" @click="run(row, 'stop')">
            {{ $t("sync.tasks.stop") }}
          </button>
          <button type="button" class="btn" :disabled="isBusy(row)" @click="run(row, 'scan')">
            {{ $t("sync.tasks.scan") }}
          </button>
        </div>
      </template>
    </DataTable>

    <div class="toolbar table-footer">
      <div class="toolbar-group">
        <span class="toolbar-text">{{ $t("sync.tasks.summary", { count: total }) }}</span>
        <div class="pager">
          <button type="button" class="btn" :disabled="!canPrev || loading" @click="changePage(-1)">
            {{ $t("files.prevPage") }}
          </button>
          <span class="pager-text">
            {{ $t("files.table.pageInfo", { page, pages: totalPages }) }}
          </span>
          <button type="button" class="btn" :disabled="!canNext || loading" @click="changePage(1)">
            {{ $t("files.nextPage") }}
          </button>
        </div>
      </div>
      <div class="footer-tools">
        <div class="tool-menu">
          <button type="button" class="icon-btn" :title="$t('files.table.export')"
            :aria-label="$t('files.table.export')" :disabled="items.length === 0 || exporting" @click="toggleExportMenu">
            <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"
              stroke-linejoin="round" aria-hidden="true">
              <path d="M8 2v8" />
              <path d="M4.5 6.5 8 10l3.5-3.5" />
              <path d="M3 13h10" />
            </svg>
          </button>
          <div v-if="exportMenuOpen" class="tool-popover export-menu">
            <button type="button" class="menu-item" @click="pickExport('csv')">
              {{ $t("files.table.exportCsv") }}
            </button>
            <button type="button" class="menu-item" @click="pickExport('json')">
              {{ $t("files.table.exportJson") }}
            </button>
          </div>
        </div>
        <ColumnSettings v-model:open="columnPanelOpen" :columns="columns" :visible-count="visibleColumns.length"
          :title="$t('files.table.columns')" :auto-label="$t('files.table.columnAuto')"
          :reset-label="$t('files.table.columnReset')" @toggle="toggleColumn" @move="moveColumn"
          @width="setColumnWidth" @reset="resetColumns" />
      </div>
    </div>
  </PageShell>
</template>

<style scoped>
.toolbar-group {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.table-body {
  flex: 1;
  min-height: 200px;
}

.table-footer {
  padding-top: 2px;
}

.footer-tools {
  display: flex;
  align-items: center;
  gap: 8px;
}

.export-menu {
  min-width: 150px;
  padding: 4px;
}

.menu-item {
  display: block;
  width: 100%;
  padding: 6px 10px;
  border: 0;
  border-radius: 4px;
  background: none;
  color: var(--text-soft);
  font-size: 13px;
  text-align: left;
  cursor: pointer;
}

.menu-item:hover {
  background: var(--border);
  color: var(--text);
}

.notice.success {
  color: var(--success, #2e7d32);
}

.table-body :deep(.cell-path) {
  max-width: 280px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.table-body :deep(.cell-error) {
  max-width: 240px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--danger, #d64545);
}

.state.on {
  color: var(--success, #2e7d32);
}

.row-actions {
  display: flex;
  gap: 6px;
  justify-content: flex-end;
}

.row-actions .btn {
  padding: 4px 8px;
  font-size: 12px;
}
</style>
