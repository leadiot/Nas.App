/**
 * 桌面版日志视图：移动版见 views/mobile/local/LogsView.vue，
 * 两端各自独立，便于分别扩展；目录筛选状态共用 views/common/logFilter。
 */
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScSelect from "@/components/ScSelect.vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
import { computed, onActivated, onBeforeUnmount, onMounted, reactive, ref } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import ColumnSettings from "@/components/ColumnSettings.vue";
import ScTable from "@/components/ScTable.vue";
import ScToolbarActions from "@/components/ScToolbarActions.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScDrawer from "@/components/ScDrawer.vue";
import ScPage from "@/components/ScPage.vue";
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
import { DIRECTION, FILE_TYPE, PAGE, RESULT, TOOLBAR_ACTION } from "@/enums";
import { errorText, formatSize, formatTime } from "@/utils/format";
import { fileIconName } from "@/utils/fileIcon";
import { logFilter } from "@/views/common/logFilter";
import { usePageToast } from "@/composables/useToast";
import {
  DIR_TEXT,
  HANDLE_TEXT,
  OPT_TEXT,
  RESULT_TEXT,
  dirOptions,
  handleOptions,
  optOptions,
  resultOptions,
} from "@/views/common/logOptions";

const folders = ref([]);
const busy = ref(false);
const notice = ref("");
const detail = ref(null);
const dialog = ref(null);
const clearDays = ref("30");
// 清理范围（天）：只保留这么多天以后的日志；0 表示清空全部。
const CLEAR_DAY_OPTIONS = [1, 2, 3, 7, 10, 20, 30, 90];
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

usePageToast({ error, notice });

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
    label: "common.field.type",
    width: 60,
    class: "col-mark",
    value: (row) => (row.type === FILE_TYPE.DIR ? t("common.resource.folder") : t("common.resource.file")),
  },
  {
    key: "dir",
    label: "sync.folders.syncDirection",
    width: 60,
    class: "col-mark",
    value: (row) => dirText(row.dir),
  },
  {
    key: "opt",
    label: "common.field.actions",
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
    key: "source",
    label: "sync.logs.source",
    width: 100,
    class: "cell-source",
    value: (row) => sourceText(row.source),
  },
  {
    key: "remark",
    label: "sync.logs.remark",
    width: 220,
    class: "cell-remark",
    value: (row) => row.remark ?? "",
  },
  {
    key: "message",
    label: "sync.logs.syncMessage",
    width: 0,
    class: "cell-message",
    value: (row) => row.message ?? "",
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
    label: "common.field.created",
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

function dirIconName(item) {
  if (item.dir === DIRECTION.UPLOAD) {
    return "cloud_upload";
  }
  if (item.dir === DIRECTION.DOWNLOAD) {
    return "cloud_download";
  }
  return "folder_off";
}

function dirClass(item) {
  if (item.dir === DIRECTION.UPLOAD) {
    return "up";
  }
  if (item.dir === DIRECTION.DOWNLOAD) {
    return "down";
  }
  return "none";
}

function dirText(value) {
  const key = DIR_TEXT[value];
  return key ? t(key) : "—";
}

function optText(value) {
  const key = OPT_TEXT[value];
  return key ? t(key) : "—";
}

const SOURCE_TEXT = { 1: "sync.logs.sourceSystem", 2: "sync.logs.sourceUser" };
function sourceText(value) {
  const key = SOURCE_TEXT[value];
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
    confirmKey: "common.action.delete",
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

const toolbarActions = computed(() => [
  {
    key: TOOLBAR_ACTION.RETRY,
    labelKey: "sync.logs.retry",
    disabled: busy.value || selectedIds.value.length === 0,
  },
  {
    key: TOOLBAR_ACTION.DELETE,
    labelKey: "common.action.delete",
    type: "danger",
    disabled: busy.value || selectedIds.value.length === 0,
  },
  {
    key: TOOLBAR_ACTION.CLEAR,
    labelKey: "sync.logs.clear",
    type: "danger",
    disabled: busy.value,
  },
]);
const toolbarPrimaryKeys = [TOOLBAR_ACTION.RETRY, TOOLBAR_ACTION.DELETE];

function onToolbarAction(key) {
  if (key === TOOLBAR_ACTION.RETRY) return retrySelected();
  if (key === TOOLBAR_ACTION.DELETE) return openDelete();
  if (key === TOOLBAR_ACTION.CLEAR) return openClear();
  return undefined;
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
  <ScPage
    fill
    :title="$t('menu.system.logs')"
    :description="$t('sync.logs.description')"
  >
    <template #actions>
      <ScInputGroup>
        <input
          v-model="filters.keyword"
          class="input"
          type="search"
          :placeholder="$t('sync.logs.keywordPlaceholder')"
          @keyup.enter="search"
        />
        <ScButton :disabled="loading" @click="search">
          {{ $t("common.action.search") }}
        </ScButton>
      </ScInputGroup>
      <ScButton icon :title="$t('common.action.refresh')" :aria-label="$t('common.action.refresh')" :disabled="loading" @click="load">
        <ScIcon name="refresh" />
      </ScButton>
    </template>
    <div class="toolbar">
      <div class="toolbar-group">
        <ScToolbarActions :actions="toolbarActions" :primary-keys="toolbarPrimaryKeys" @select="onToolbarAction" />
      </div>
      <div class="toolbar-group">
        <ScButton @click="advancedOpen = true">
          {{ $t("sync.logs.advanced") }}
        </ScButton>
      </div>
    </div>

    <div v-if="filters.folderId" class="folder-filter">
      <span>{{ $t("sync.logs.folderFilter", { name: folderName(filters.folderId) }) }}</span>
      <ScButton variant="link" @click="clearFolderFilter">
        {{ $t("common.option.all") }}
      </ScButton>
    </div>

    <ScTable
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
        <span class="file-mark" :class="row.type === FILE_TYPE.DIR ? 'dir' : 'doc'">
          <ScIcon :name="fileIconName(row)" />
        </span>
      </template>
      <template #cell-dir="{ row }">
        <span class="file-mark" :class="dirClass(row)">
          <ScIcon :name="dirIconName(row)" />
        </span>
      </template>
      <template #cell-opt="{ row }">{{ optText(row.opt) }}</template>
      <template #cell-name="{ row }">
        <span class="file-name">{{ row.name }}</span>
      </template>
      <template #cell-message="{ row }">{{ row.message || "—" }}</template>
      <template #cell-source="{ row }">{{ sourceText(row.source) }}</template>
      <template #cell-remark="{ row }">{{ row.remark || "—" }}</template>
      <template #cell-handle="{ row }">{{ handleText(row.handle) }}</template>
      <template #cell-result="{ row }">{{ resultText(row.result) }}</template>
      <template #cell-updateTime="{ row }">
        {{ formatTime(row.updateTime) }}
      </template>
      <template #cell-createTime="{ row }">
        {{ formatTime(row.createTime) }}
      </template>
    </ScTable>

    <div class="toolbar table-footer">
      <div class="toolbar-group">
        <span class="toolbar-text">
          {{ $t("files.table.summary", { total, selected: selectedIds.length }) }}
        </span>
        <div class="pager">
          <ScButton :disabled="!canPrev || loading" @click="changePage(-1)">
            {{ $t("files.list.prevPage") }}
          </ScButton>
          <span class="pager-text">
            {{ $t("files.table.pageInfo", { page, pages: totalPages }) }}
          </span>
          <ScButton :disabled="!canNext || loading" @click="changePage(1)">
            {{ $t("files.list.nextPage") }}
          </ScButton>
        </div>
      </div>
      <div class="footer-tools">
        <div class="tool-menu">
          <ScButton icon :title="$t('common.action.export')"
            :aria-label="$t('common.action.export')" :disabled="items.length === 0 || exporting" @click="toggleExportMenu">
            <ScIcon name="download" />
          </ScButton>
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

    <ScDialog :open="!!dialog" :title="dialog ? $t(dialog.titleKey) : ''" @close="closeDialog">
      <p v-if="dialog.mode === 'delete'" class="dialog-text">
        {{ $t("sync.logs.deleteConfirm", { count: selectedIds.length }) }}
      </p>
      <label v-else class="dialog-field">
        <span>{{ $t("sync.logs.clearScope") }}</span>
        <ScSelect v-model="clearDays">
          <option v-for="day in CLEAR_DAY_OPTIONS" :key="day" :value="String(day)">
            {{ $t("sync.logs.clearDays", { days: day }) }}
          </option>
          <option value="0">{{ $t("sync.logs.clearAll") }}</option>
        </ScSelect>
      </label>
      <template #actions>
        <ScButton :disabled="busy" @click="closeDialog">
          {{ $t("common.action.cancel") }}
        </ScButton>
        <ScButton type="danger" :disabled="busy" @click="confirmDialog">
          {{ $t(dialog.confirmKey) }}
        </ScButton>
      </template>
    </ScDialog>

    <ScDialog :open="!!detail" :title="detail?.name ?? ''" @close="detail = null">
      <dl class="detail-list">
        <dt>{{ $t("sync.logs.detailFolder") }}</dt>
        <dd>{{ detail.folderName || detail.folderId || "—" }}</dd>
        <dt>{{ $t("common.field.path") }}</dt>
        <dd>{{ detail.path || "—" }}</dd>
        <dt>{{ $t("common.field.source") }}</dt>
        <dd>{{ detail.src || "—" }}</dd>
        <dt>{{ $t("common.field.size") }}</dt>
        <dd>{{ formatSize(detail.size) }}</dd>
        <dt>{{ $t("sync.logs.detailDigest") }}</dt>
        <dd>{{ detail.hash || "—" }}</dd>
        <dt>{{ $t("sync.logs.detailOperationDirection") }}</dt>
        <dd>{{ dirText(detail.dir) }} · {{ optText(detail.opt) }}</dd>
        <dt>{{ $t("sync.logs.detailStatusResult") }}</dt>
        <dd>{{ handleText(detail.handle) }} · {{ resultText(detail.result) }}</dd>
        <dt>{{ $t("sync.logs.detailRetryCount") }}</dt>
        <dd>{{ detail.retryQty }}</dd>
        <dt>{{ $t("sync.logs.source") }}</dt>
        <dd>{{ sourceText(detail.source) }}</dd>
        <dt>{{ $t("sync.logs.remark") }}</dt>
        <dd>{{ detail.remark || "—" }}</dd>
        <dt>{{ $t("sync.logs.detailMessage") }}</dt>
        <dd>{{ detail.message || "—" }}</dd>
        <dt>{{ $t("common.field.modified") }}</dt>
        <dd>{{ formatTime(detail.modifyTime) }}</dd>
        <dt>{{ $t("sync.logs.updatedAt") }}</dt>
        <dd>{{ formatTime(detail.updateTime) }}</dd>
        <dt>{{ $t("common.field.created") }}</dt>
        <dd>{{ formatTime(detail.createTime) }}</dd>
      </dl>
      <template #actions>
        <ScButton @click="detail = null">
          {{ $t("common.action.close") }}
        </ScButton>
      </template>
    </ScDialog>
    <ScDrawer v-model:open="advancedOpen" :title="$t('sync.logs.advancedTitle')">
      <label class="field">
        <span>{{ $t("sync.logs.folder") }}</span>
        <ScSelect v-model="filters.folderId" @change="search">
          <option value="">{{ $t("common.option.all") }}</option>
          <option v-for="folder in folders" :key="folder.id" :value="folder.id">
            {{ folder.name }}
          </option>
        </ScSelect>
      </label>
      <label class="field">
        <span>{{ $t("sync.folders.syncDirection") }}</span>
        <ScSelect v-model="filters.dir" @change="search">
          <option value="">{{ $t("common.option.all") }}</option>
          <option v-for="item in dirOptions" :key="item.value" :value="item.value">
            {{ $t(item.label) }}
          </option>
        </ScSelect>
      </label>
      <label class="field">
        <span>{{ $t("sync.logs.syncOperation") }}</span>
        <ScSelect v-model="filters.opt" @change="search">
          <option value="">{{ $t("common.option.all") }}</option>
          <option v-for="item in optOptions" :key="item.value" :value="item.value">
            {{ $t(item.label) }}
          </option>
        </ScSelect>
      </label>
      <label class="field">
        <span>{{ $t("sync.logs.syncStatus") }}</span>
        <ScSelect v-model="filters.handle" @change="search">
          <option value="">{{ $t("common.option.all") }}</option>
          <option v-for="item in handleOptions" :key="item.value" :value="item.value">
            {{ $t(item.label) }}
          </option>
        </ScSelect>
      </label>
      <label class="field">
        <span>{{ $t("sync.logs.syncResult") }}</span>
        <ScSelect v-model="filters.result" @change="search">
          <option value="">{{ $t("common.option.all") }}</option>
          <option v-for="item in resultOptions" :key="item.value" :value="item.value">
            {{ $t(item.label) }}
          </option>
        </ScSelect>
      </label>

      <template #actions>
        <ScButton :disabled="loading" @click="resetFilters">
          {{ $t("sync.logs.reset") }}
        </ScButton>
        <ScButton @click="advancedOpen = false">
          {{ $t("common.action.close") }}
        </ScButton>
      </template>
    </ScDrawer>
  </ScPage>
</template>

<style scoped>
.folder-filter {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
  color: var(--text-soft);
}

.field {
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 12px;
  color: var(--muted);
}

.table-body :deep(.sc-table__check) {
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

.table-body :deep(.cell-name) {
  /* @compat[webview83] flex gap polyfill 需跨规则识别 flex 容器 */
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.table-body :deep(.cell-message) {
  max-width: 260px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.table-body :deep(.failed) {
  color: var(--sc-error);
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
  min-height: 0;
  margin: 0;
  overflow-y: auto;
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
