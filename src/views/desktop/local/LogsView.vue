/**
 * 桌面版日志视图：移动版见 views/mobile/local/LogsView.vue，
 * 两端各自独立，便于分别扩展；目录筛选状态共用 views/common/logFilter。
 */
<script setup>
import { onActivated, onBeforeUnmount, onMounted, reactive, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import ColumnSettings from "@/components/ColumnSettings.vue";
import DataTable from "@/components/DataTable.vue";
import PageShell from "@/components/PageShell.vue";
import {
  syncFolderList,
  syncLogClear,
  syncLogDelete,
  syncLogList,
  syncLogRetry,
} from "@/api";
import { useColumnSettings } from "@/composables/useColumnSettings";
import { useTable } from "@/composables/useTable";
import { useTableExport } from "@/composables/useTableExport";
import { t } from "@/i18n";
import { DIRECTION, FILE_TYPE, HANDLE, OPT, PAGE, RESULT } from "@/enums";
import { errorText, formatSize, formatTime } from "@/utils/format";
import { fileIconName } from "@/utils/fileIcon";
import { logFilter } from "@/views/common/logFilter";

const folders = ref([]);
const busy = ref(false);
const notice = ref("");
const detail = ref(null);
const dialog = ref(null);
const clearDays = ref("30");
const advancedOpen = ref(false);

const filters = reactive({
  folderId: "",
  dir: "",
  opt: "",
  handle: "",
  result: "",
  keyword: "",
});

const {
  items,
  total,
  totalPages,
  page,
  canPrev,
  canNext,
  loading,
  error,
  selectedIds,
  load,
  changePage,
  toggle,
  search: reloadFirstPage,
} = useTable({
  fetcher: (params) => syncLogList(params),
  params: buildParams,
  pageSize: PAGE.SIZE,
});

const dirOptions = [
  { value: DIRECTION.UPLOAD, label: "common.upload" },
  { value: DIRECTION.DOWNLOAD, label: "common.download" },
];

const optOptions = [
  { value: OPT.DELETE, label: "common.delete" },
  { value: OPT.RESTORE, label: "sync.logs.opt.restore" },
  { value: OPT.CREATE, label: "sync.logs.opt.create" },
  { value: OPT.CHANGE, label: "sync.logs.opt.modify" },
  { value: OPT.RENAME, label: "sync.logs.opt.rename" },
  { value: OPT.MOVE, label: "sync.logs.opt.move" },
  { value: OPT.COPY, label: "sync.logs.opt.copy" },
  { value: OPT.COMPRESS, label: "sync.logs.opt.compress" },
  { value: OPT.EXTRACT, label: "sync.logs.opt.extract" },
  { value: OPT.SHARE, label: "sync.logs.opt.share" },
  { value: OPT.UNSHARE, label: "sync.logs.opt.unshare" },
  { value: OPT.PRIVATE, label: "sync.logs.opt.private" },
  { value: OPT.UNPRIVATE, label: "sync.logs.opt.unprivate" },
];

const handleOptions = [
  { value: HANDLE.PENDING, label: "sync.logs.handle.pending" },
  { value: HANDLE.PAUSED, label: "sync.logs.handle.paused" },
  { value: HANDLE.RUNNING, label: "sync.logs.handle.running" },
  { value: HANDLE.DONE, label: "sync.logs.handle.done" },
];

const resultOptions = [
  { value: RESULT.FAILURE, label: "sync.logs.result.failed" },
  { value: RESULT.SUCCESS, label: "sync.logs.result.success" },
];

const DIR_TEXT = {
  [DIRECTION.UPLOAD]: "common.upload",
  [DIRECTION.DOWNLOAD]: "common.download",
};
const OPT_TEXT = Object.fromEntries(optOptions.map((item) => [item.value, item.label]));
const HANDLE_TEXT = Object.fromEntries(handleOptions.map((item) => [item.value, item.label]));
const RESULT_TEXT = {
  [RESULT.NONE]: "sync.logs.result.default",
  [RESULT.FAILURE]: "sync.logs.result.failed",
  [RESULT.SUCCESS]: "sync.logs.result.success",
};

function filterValue(value) {
  const number = Number(value || 0);
  return number > 0 ? number : undefined;
}

function buildParams() {
  return {
    folderId: filters.folderId || undefined,
    dir: filterValue(filters.dir),
    opt: filterValue(filters.opt),
    handle: filterValue(filters.handle),
    result: filterValue(filters.result),
    keyword: filters.keyword.trim() || undefined,
  };
}

async function loadFolders() {
  try {
    const page = await syncFolderList();
    folders.value = page.items ?? [];
  } catch {
    folders.value = [];
  }
}

function search() {
  notice.value = "";
  reloadFirstPage();
}

function resetFilters() {
  filters.folderId = "";
  filters.dir = "";
  filters.opt = "";
  filters.handle = "";
  filters.result = "";
  filters.keyword = "";
  search();
}

function folderName(id) {
  return folders.value.find((item) => String(item.id) === String(id))?.name ?? "";
}

function clearFolderFilter() {
  filters.folderId = "";
  search();
}

// 从同步目录页跳转过来时，只看该目录的日志
let appliedLogToken = 0;

function applyLogFilter() {
  if (!logFilter.token || logFilter.token === appliedLogToken) {
    return;
  }

  appliedLogToken = logFilter.token;
  filters.folderId = logFilter.folderId;
  filters.dir = "";
  filters.opt = "";
  filters.handle = "";
  filters.result = "";
  filters.keyword = "";
  search();
}

const LOG_COLUMNS = [
  {
    key: "type",
    label: "common.type",
    width: 60,
    class: "col-mark",
    value: (row) => (row.type === FILE_TYPE.DIR ? t("files.folder") : t("files.file")),
  },
  {
    key: "dir",
    label: "sync.col.direction",
    width: 60,
    class: "col-mark",
    value: (row) => dirText(row.dir),
  },
  {
    key: "opt",
    label: "common.actions",
    width: 80,
    class: "col-opt",
    value: (row) => optText(row.opt),
  },
  {
    key: "name",
    label: "sync.logs.fileName",
    width: 0,
    class: "cell-name",
    value: (row) => row.name,
  },
  {
    key: "message",
    label: "sync.logs.syncMessage",
    width: 0,
    class: "cell-message",
    value: (row) => row.message ?? "",
  },
  {
    key: "handle",
    label: "sync.logs.syncStatus",
    width: 90,
    class: "col-state",
    value: (row) => handleText(row.handle),
  },
  {
    key: "result",
    label: "sync.logs.syncResult",
    width: 90,
    class: "col-state",
    cellClass: (row) => (row.result === RESULT.FAILURE ? "failed" : ""),
    value: (row) => resultText(row.result),
  },
  {
    key: "updateTime",
    label: "sync.logs.updatedAt",
    width: 160,
    class: "col-time",
    value: (row) => formatTime(row.updateTime),
  },
  {
    key: "createTime",
    label: "sync.logs.createdAt",
    width: 160,
    class: "col-time",
    value: (row) => formatTime(row.createTime),
  },
];

const {
  columns,
  visibleColumns,
  load: loadColumns,
  toggle: toggleColumn,
  move: moveColumn,
  setWidth: setColumnWidth,
  reset: resetColumns,
} = useColumnSettings("logs.columns", LOG_COLUMNS);

const columnPanelOpen = ref(false);
const exportMenuOpen = ref(false);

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

const { exporting, exportList: runExport } = useTableExport({
  rows: items,
  columns: visibleColumns,
  prefix: "logs",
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

function openDetail(row) {
  detail.value = row;
}

function typeColor(item) {
  if (item.type === FILE_TYPE.DIR) {
    return "#ffb300";
  }
  if (item.type === FILE_TYPE.DOC) {
    return "#66bb6a";
  }
  // 未知类型的兜底色不能写死浅灰，浅色主题下会与白底几乎重合。
  return "var(--muted)";
}

function dirMark(item) {
  if (item.dir === DIRECTION.UPLOAD) {
    return "↑";
  }
  if (item.dir === DIRECTION.DOWNLOAD) {
    return "↓";
  }
  return "↕";
}

function dirColor(item) {
  if (item.dir === DIRECTION.UPLOAD) {
    return "#f4511e";
  }
  if (item.dir === DIRECTION.DOWNLOAD) {
    return "#1e88e5";
  }
  // 与 typeColor 一致：兜底色跟随主题，避免浅色下不可见。
  return "var(--muted)";
}

function dirText(value) {
  const key = DIR_TEXT[value];
  return key ? t(key) : "—";
}

function optText(value) {
  const key = OPT_TEXT[value];
  return key ? t(key) : "—";
}

function handleText(value) {
  const key = HANDLE_TEXT[value];
  return key ? t(key) : "—";
}

function resultText(value) {
  const key = RESULT_TEXT[value];
  return key ? t(key) : "—";
}

async function retrySelected() {
  if (selectedIds.value.length === 0) {
    return;
  }

  busy.value = true;
  error.value = "";
  notice.value = "";

  try {
    const count = await syncLogRetry([...selectedIds.value]);
    notice.value = t("sync.logs.retryNotice", { count });
    selectedIds.value = [];
    await load();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

function openDelete() {
  if (selectedIds.value.length === 0) {
    return;
  }

  dialog.value = {
    mode: "delete",
    titleKey: "sync.logs.deleteTitle",
    confirmKey: "common.delete",
  };
}

function openClear() {
  clearDays.value = "30";
  dialog.value = {
    mode: "clear",
    titleKey: "sync.logs.clearTitle",
    confirmKey: "sync.logs.clear",
  };
}

function closeDialog() {
  if (!busy.value) {
    dialog.value = null;
  }
}

async function confirmDialog() {
  const mode = dialog.value?.mode;
  if (!mode) {
    return;
  }

  busy.value = true;
  error.value = "";
  notice.value = "";

  try {
    if (mode === "delete") {
      const count = await syncLogDelete([...selectedIds.value]);
      notice.value = t("sync.logs.deleteNotice", { count });
      selectedIds.value = [];
    } else {
      const days = Number(clearDays.value);
      const count = await syncLogClear(days > 0 ? days : null);
      notice.value =
        days > 0
          ? t("sync.logs.clearNotice", { count, days })
          : t("sync.logs.clearAllNotice", { count });
      selectedIds.value = [];
      page.value = 1;
    }

    dialog.value = null;
    await load();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

let activatedOnce = false;

onMounted(async () => {
  document.addEventListener("click", closeMenusOnOutsideClick);
  await loadColumns();
  await loadFolders();
  await load();
  applyLogFilter();
  activatedOnce = true;
});

onActivated(() => {
  // 首次挂载由 onMounted 处理，避免与初始化加载并发覆盖
  if (activatedOnce) {
    applyLogFilter();
  }
});

onBeforeUnmount(() => {
  document.removeEventListener("click", closeMenusOnOutsideClick);
});
</script>

<template>
  <PageShell
    fill
    :title="$t('menu.logs')"
    :description="$t('sync.logs.description')"
  >
    <div class="toolbar">
      <div class="toolbar-group">
        <button type="button" class="btn" :disabled="loading" @click="load">
          {{ $t("common.refresh") }}
        </button>
        <button
          type="button"
          class="btn"
          :disabled="busy || selectedIds.length === 0"
          @click="retrySelected"
        >
          {{ $t("sync.logs.retry") }}
        </button>
        <button
          type="button"
          class="btn btn-danger"
          :disabled="busy || selectedIds.length === 0"
          @click="openDelete"
        >
          {{ $t("common.delete") }}
        </button>
        <button type="button" class="btn" :disabled="busy" @click="openClear">
          {{ $t("sync.logs.clear") }}
        </button>
      </div>
      <div class="toolbar-group">
        <div class="search-group">
          <input
            v-model="filters.keyword"
            class="input search-input"
            type="search"
            :placeholder="$t('sync.logs.keywordPlaceholder')"
            @keyup.enter="search"
          />
          <button type="button" class="btn search-btn" :disabled="loading" @click="search">
            {{ $t("common.search") }}
          </button>
        </div>
        <button type="button" class="btn" @click="advancedOpen = true">
          {{ $t("sync.logs.advanced") }}
        </button>
      </div>
    </div>

    <div v-if="error" class="notice">{{ error }}</div>
    <div v-else-if="notice" class="notice success">{{ notice }}</div>

    <div v-if="filters.folderId" class="folder-filter">
      <span>{{ $t("sync.logs.folderFilter", { name: folderName(filters.folderId) }) }}</span>
      <button type="button" class="link-btn" @click="clearFolderFilter">
        {{ $t("common.all") }}
      </button>
    </div>

    <DataTable
      v-model="selectedIds"
      class="table-body"
      clickable
      :columns="visibleColumns"
      :rows="items"
      :loading="loading"
      :empty-text="$t('sync.logs.empty')"
      @row-click="toggle"
      @row-dblclick="openDetail"
    >
      <template #cell-type="{ row }">
        <AppIcon class="type-icon" :name="fileIconName(row)" :style="{ color: typeColor(row) }" />
      </template>
      <template #cell-dir="{ row }">
        <span class="mark" :style="{ color: dirColor(row) }">
          {{ dirMark(row) }}
        </span>
      </template>
      <template #cell-opt="{ row }">{{ optText(row.opt) }}</template>
      <template #cell-name="{ row }">
        <span class="file-name">{{ row.name }}</span>
      </template>
      <template #cell-message="{ row }">{{ row.message || "—" }}</template>
      <template #cell-handle="{ row }">{{ handleText(row.handle) }}</template>
      <template #cell-result="{ row }">{{ resultText(row.result) }}</template>
      <template #cell-updateTime="{ row }">
        {{ formatTime(row.updateTime) }}
      </template>
      <template #cell-createTime="{ row }">
        {{ formatTime(row.createTime) }}
      </template>
    </DataTable>

    <div class="toolbar table-footer">
      <div class="toolbar-group">
        <span class="toolbar-text">
          {{ $t("files.table.summary", { total, selected: selectedIds.length }) }}
        </span>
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
        <span class="footer-hint">{{ $t("sync.logs.tableHint") }}</span>
        <div class="tool-menu">
          <button type="button" class="icon-btn" :title="$t('files.table.export')"
            :aria-label="$t('files.table.export')" :disabled="items.length === 0 || exporting" @click="toggleExportMenu">
            <AppIcon name="download" />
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

    <div v-if="dialog" class="dialog-mask" @click.self="closeDialog">
      <div class="dialog">
        <h3 class="dialog-title">{{ $t(dialog.titleKey) }}</h3>
        <p v-if="dialog.mode === 'delete'" class="dialog-text">
          {{ $t("sync.logs.deleteConfirm", { count: selectedIds.length }) }}
        </p>
        <label v-else class="dialog-field">
          <span>{{ $t("sync.logs.clearScope") }}</span>
          <select v-model="clearDays" class="select">
            <option value="30">{{ $t("sync.logs.clear30") }}</option>
            <option value="90">{{ $t("sync.logs.clear90") }}</option>
            <option value="0">{{ $t("sync.logs.clearAll") }}</option>
          </select>
        </label>
        <div class="dialog-actions">
          <button type="button" class="btn" :disabled="busy" @click="closeDialog">
            {{ $t("common.cancel") }}
          </button>
          <button type="button" class="btn btn-danger" :disabled="busy" @click="confirmDialog">
            {{ $t(dialog.confirmKey) }}
          </button>
        </div>
      </div>
    </div>

    <div v-if="detail" class="dialog-mask" @click.self="detail = null">
      <div class="dialog dialog-wide">
        <h3 class="dialog-title">{{ detail.name }}</h3>
        <dl class="detail-list">
          <dt>{{ $t("sync.logs.detail.folder") }}</dt>
          <dd>{{ detail.folderName || detail.folderId || "—" }}</dd>
          <dt>{{ $t("common.path") }}</dt>
          <dd>{{ detail.path || "—" }}</dd>
          <dt>{{ $t("sync.logs.detail.source") }}</dt>
          <dd>{{ detail.src || "—" }}</dd>
          <dt>{{ $t("common.size") }}</dt>
          <dd>{{ formatSize(detail.size) }}</dd>
          <dt>{{ $t("sync.logs.detail.digest") }}</dt>
          <dd>{{ detail.hash || "—" }}</dd>
          <dt>{{ $t("sync.logs.detail.operationDirection") }}</dt>
          <dd>{{ dirText(detail.dir) }} · {{ optText(detail.opt) }}</dd>
          <dt>{{ $t("sync.logs.detail.statusResult") }}</dt>
          <dd>{{ handleText(detail.handle) }} · {{ resultText(detail.result) }}</dd>
          <dt>{{ $t("sync.logs.detail.retryCount") }}</dt>
          <dd>{{ detail.retryQty }}</dd>
          <dt>{{ $t("sync.logs.detail.message") }}</dt>
          <dd>{{ detail.message || "—" }}</dd>
          <dt>{{ $t("sync.logs.detail.modifyTime") }}</dt>
          <dd>{{ formatTime(detail.modifyTime) }}</dd>
          <dt>{{ $t("sync.logs.updatedAt") }}</dt>
          <dd>{{ formatTime(detail.updateTime) }}</dd>
          <dt>{{ $t("sync.logs.createdAt") }}</dt>
          <dd>{{ formatTime(detail.createTime) }}</dd>
        </dl>
        <div class="dialog-actions">
          <button type="button" class="btn" @click="detail = null">
            {{ $t("common.close") }}
          </button>
        </div>
      </div>
    </div>
    <div v-if="advancedOpen" class="drawer-mask" @click.self="advancedOpen = false">
      <aside class="drawer">
        <header class="drawer-head">
          <h3 class="drawer-title">{{ $t("sync.logs.advancedTitle") }}</h3>
          <button type="button" class="icon-btn" :aria-label="$t('common.close')" @click="advancedOpen = false">
            <AppIcon name="close" />
          </button>
        </header>

        <div class="drawer-body">
          <label class="field">
            <span>{{ $t("sync.logs.folder") }}</span>
            <select v-model="filters.folderId" class="select" @change="search">
              <option value="">{{ $t("common.all") }}</option>
              <option v-for="folder in folders" :key="folder.id" :value="folder.id">
                {{ folder.name }}
              </option>
            </select>
          </label>
          <label class="field">
            <span>{{ $t("sync.folders.syncDirection") }}</span>
            <select v-model="filters.dir" class="select" @change="search">
              <option value="">{{ $t("common.all") }}</option>
              <option v-for="item in dirOptions" :key="item.value" :value="item.value">
                {{ $t(item.label) }}
              </option>
            </select>
          </label>
          <label class="field">
            <span>{{ $t("sync.logs.syncOperation") }}</span>
            <select v-model="filters.opt" class="select" @change="search">
              <option value="">{{ $t("common.all") }}</option>
              <option v-for="item in optOptions" :key="item.value" :value="item.value">
                {{ $t(item.label) }}
              </option>
            </select>
          </label>
          <label class="field">
            <span>{{ $t("sync.logs.syncStatus") }}</span>
            <select v-model="filters.handle" class="select" @change="search">
              <option value="">{{ $t("common.all") }}</option>
              <option v-for="item in handleOptions" :key="item.value" :value="item.value">
                {{ $t(item.label) }}
              </option>
            </select>
          </label>
          <label class="field">
            <span>{{ $t("sync.logs.syncResult") }}</span>
            <select v-model="filters.result" class="select" @change="search">
              <option value="">{{ $t("common.all") }}</option>
              <option v-for="item in resultOptions" :key="item.value" :value="item.value">
                {{ $t(item.label) }}
              </option>
            </select>
          </label>
        </div>

        <footer class="drawer-foot">
          <button type="button" class="btn" :disabled="loading" @click="resetFilters">
            {{ $t("sync.logs.reset") }}
          </button>
          <button type="button" class="btn" @click="advancedOpen = false">
            {{ $t("common.close") }}
          </button>
        </footer>
      </aside>
    </div>
  </PageShell>
</template>

<style scoped>

.folder-filter {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
  color: var(--text-soft);
}

.search-input {
  width: 160px;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 12px;
  color: var(--muted);
}

.drawer-mask {
  position: fixed;
  inset: 0;
  z-index: 40;
  display: flex;
  justify-content: flex-end;
  background: rgba(0, 0, 0, 0.32);
}

.drawer {
  display: flex;
  flex-direction: column;
  width: 340px;
  max-width: 100vw;
  height: 100%;
  background: var(--panel, #fff);
  box-shadow: -8px 0 24px rgba(0, 0, 0, 0.16);
}

.drawer-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 14px 16px;
  border-bottom: 1px solid var(--border);
}

.drawer-title {
  margin: 0;
  font-size: 15px;
}

.drawer-body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 14px;
  padding: 16px;
}

.drawer-foot {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  padding: 12px 16px;
  border-top: 1px solid var(--border);
}

.table-body :deep(.col-check) {
  width: 36px;
  text-align: center;
}

.table-body :deep(.col-mark) {
  width: 52px;
  text-align: center;
}

.table-body :deep(.col-opt) {
  width: 76px;
}

.table-body :deep(.col-state) {
  width: 84px;
}

.table-body :deep(.col-time) {
  width: 160px;
  white-space: nowrap;
}

.mark {
  font-weight: 700;
}

.type-icon {
  display: inline-flex;
}

.type-icon svg {
  width: 18px;
  height: 18px;
  display: block;
}

.table-body :deep(.cell-name) {
  flex-direction: column;
  gap: 2px;
}

.file-sub {
  font-size: 12px;
  color: var(--muted);
}

.table-body :deep(.cell-message) {
  max-width: 260px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.table-body :deep(.failed) {
  color: var(--danger, #d92d20);
}

.footer-hint {
  font-size: 12px;
  color: var(--muted);
}

.dialog-wide {
  width: 520px;
}

.dialog-field {
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 12px;
  color: var(--muted);
}

.detail-list {
  display: grid;
  grid-template-columns: 88px 1fr;
  gap: 8px 12px;
  margin: 0;
  font-size: 13px;
}

.detail-list dt {
  color: var(--muted);
}

.detail-list dd {
  margin: 0;
  color: var(--text-soft);
  word-break: break-all;
}
</style>
