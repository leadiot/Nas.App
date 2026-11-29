﻿/**
 * 文件夹视图：桌面端为表格，移动端渲染原生列表（FoldersMobileList），
 * 编辑页统一复用 SyncFolderEditor。
 */
<script setup>
import { computed, onActivated, onBeforeUnmount, onDeactivated, onMounted, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import ColumnSettings from "@/components/ColumnSettings.vue";
import DataTable from "@/components/DataTable.vue";
import PageShell from "@/components/PageShell.vue";
import FoldersMobileList from "@/views/mobile/local/FoldersMobileList.vue";
import SyncFolderEditor from "@/views/common/SyncFolderEditor.vue";
import {
  syncFolderDelete,
  syncFolderList,
  syncFolderRestore,
  syncFolderSave,
  syncFolderSetEnabled,
  syncStart,
  syncStatus,
  syncStop,
  terminalStatus,
} from "@/api";
import { t } from "@/i18n";
import { goTo } from "@/navigate";
import { isMobile } from "@/platform";
import { useColumnSettings } from "@/composables/useColumnSettings";
import { useTable } from "@/composables/useTable";
import { useTableExport } from "@/composables/useTableExport";
import { usePageToast, showToast } from "@/composables/useToast";
import {
  BOOLEAN,
  CONFLICT,
  DELETE_STRATEGY,
  FREQUENCY,
  PAGE,
  REMOTE_NODE,
  SYNC_MODE,
  WATCH,
} from "@/enums";
import { errorText } from "@/utils/format";
import { syncModeText } from "@/utils/sync";
import { openFolderFiles } from "@/views/common/folderFiles";
import { filterLogsByFolder } from "@/views/common/logFilter";

const NODES = [
  { value: REMOTE_NODE.DEVICE, label: "sync.node.devices" },
  { value: REMOTE_NODE.PUBLIC, label: "sync.node.public" },
  { value: REMOTE_NODE.SECRET, label: "sync.node.secret" },
];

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
  fetcher: ({ page: current, limit }) => syncFolderList(current, limit),
  pageSize: PAGE.SIZE,
});

const mobile = isMobile();
const mobileFolders = ref([]);
const mobileLoading = ref(false);
const folderStatus = ref({});
const mobileActive = ref(false);

const mobileRows = computed(() =>
  mobileFolders.value.map((row) => ({
    ...row,
    status: folderStatus.value[String(row.id)] ?? null,
  })),
);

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
  {
    key: "localPath",
    label: "sync.folders.localDir",
    width: 220,
    class: "cell-path",
    value: (row) => localPathText(row.localPath),
  },
  {
    key: "remotePath",
    label: "sync.folders.remoteDir",
    width: 260,
    class: "cell-path",
    value: (row) => `${nodeLabel(row.remoteNode)} ${row.remotePath}`,
  },
  {
    key: "sync",
    label: "sync.col.direction",
    width: 110,
    class: "col-type",
    value: (row) => syncModeText(row.sync),
  },
  {
    key: "enabled",
    label: "common.status",
    width: 90,
    class: "col-type",
    value: (row) => (row.enabled ? t("common.enabled") : t("common.disabled")),
  },
  { key: "actions", label: "common.actions", width: 220, class: "col-actions" },
];

const {
  columns,
  visibleColumns,
  load: loadColumns,
  toggle: toggleColumn,
  move: moveColumn,
  setWidth: setColumnWidth,
  reset: resetColumns,
} = useColumnSettings("folders.columns", FOLDER_COLUMNS);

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

// 操作列只用于页面交互，不参与导出
const exportColumns = computed(() =>
  visibleColumns.value.filter((column) => column.key !== "actions"),
);

const { exporting, exportList: runExport } = useTableExport({
  rows: items,
  columns: exportColumns,
  prefix: "folders",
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

async function refresh() {
  if (mobile) {
    await loadMobile();
  } else {
    await load();
  }
}

async function refreshStatus() {
  const status = await syncStatus(1, 0);
  const map = {};
  for (const item of status?.items ?? []) {
    map[String(item.folderId)] = item;
  }
  folderStatus.value = map;
}

async function loadMobile() {
  mobileLoading.value = true;
  error.value = "";

  try {
    const [folders] = await Promise.all([syncFolderList(1, 0), refreshStatus()]);
    mobileFolders.value = folders?.items ?? [];
  } catch (e) {
    error.value = errorText(e);
  } finally {
    mobileLoading.value = false;
  }
}

let statusTimer = null;

function startStatusTimer() {
  if (statusTimer) {
    return;
  }
  // 静默轮询，失败时保留上一次状态，不打断列表展示
  statusTimer = setInterval(() => {
    refreshStatus().catch(() => {});
  }, 5000);
}

function stopStatusTimer() {
  if (statusTimer) {
    clearInterval(statusTimer);
    statusTimer = null;
  }
}

async function toggleWatch(row) {
  if (busy.value) {
    return;
  }

  busy.value = true;
  error.value = "";
  notice.value = "";

  try {
    if (row.status?.watch === WATCH.RUNNING) {
      await syncStop(row.id);
    } else if (row.enabled) {
      await syncStart(row.id);
    } else {
      // 停用的映射不能直接启动，启用时会同时拉起同步引擎
      await syncFolderSetEnabled(row.id, true);
    }
    await refresh();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

/**
 * 批量添加常用目录：策略对齐原生客户端——仅上传、增量、包含全部文件、
 * 排除应用缓存目录，远端放在 Devices/<终端标识>/<目录名> 下。
 */
async function addCommonFolders(items) {
  if (busy.value || !items?.length) {
    return;
  }

  busy.value = true;
  error.value = "";
  notice.value = "";
  const created = [];

  try {
    for (const item of items) {
      const remotePath = terminalCodes.value
        ? `/Devices/${terminalCodes.value}/${item.name}`
        : `/Devices/${item.name}`;
      const id = await syncFolderSave({
        id: null,
        name: item.name,
        localPath: item.path,
        remoteNode: REMOTE_NODE.DEVICE,
        remotePath,
        sync: SYNC_MODE.UPLOAD,
        inc: BOOLEAN.YES,
        css: CONFLICT.SMART,
        dss: DELETE_STRATEGY.SKIP,
        feq: FREQUENCY.REALTIME,
        feqQty: 0,
        feqUom: 0,
        autoClean: BOOLEAN.NO,
        keepDays: 0,
        includeAll: BOOLEAN.YES,
        includeCats: [],
        includeExts: [],
        includeDocs: [],
        includeDirs: [],
        excludeCats: [],
        excludeExts: [],
        excludeDocs: [],
        excludeDirs: [".nas", "cache"],
        minSize: 0,
        maxSize: 0,
      });
      created.push(id);
    }

    // 与原生一致：添加后立即启动同步，启动失败的目录留在列表里手动处理。
    for (const id of created) {
      await syncStart(id).catch(() => {});
    }

    const text = t("sync.folders.commonAdded", { count: created.length });
    notice.value = text;
    if (mobile) {
      showToast(text);
    }
    await refresh();
  } catch (e) {
    error.value = errorText(e);
    await refresh();
  } finally {
    busy.value = false;
  }
}

/** 从服务端恢复目录配置：只恢复配置，不自动启动同步。 */
async function restoreFolders() {
  if (busy.value) {
    return;
  }

  busy.value = true;
  error.value = "";
  notice.value = "";

  try {
    const result = await syncFolderRestore();
    const text =
      result?.restored > 0
        ? t("sync.folders.restored", { count: result.restored })
        : t("sync.folders.restoreNone");
    notice.value = text;
    if (mobile) {
      showToast(text);
    }
    await refresh();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

function openFolderLogs(row) {
  filterLogsByFolder(row);
  goTo("logs");
}

// 整行点击默认打开该目录的同步文件（对齐原生列表项进入 ResLocalActivity）。
// goTo 不携带参数，先把目录信息写入跨端单例，移动端 sync 页激活时再读取。
function openFolderSync(row) {
  openFolderFiles(row);
  goTo("sync");
}

function openCreate() {
  notice.value = "";
  editorItem.value = null;
  editorOpen.value = true;
}

function openEdit(item) {
  notice.value = "";
  // 打开时补一次状态，确保运行中禁用的判断是最新的
  if (mobile) {
    refreshStatus().catch(() => {});
  }
  editorItem.value = item;
  editorOpen.value = true;
}

async function onEditorSaved() {
  editorOpen.value = false;
  error.value = "";
  notice.value = t("sync.folders.saved");
  await refresh();
}

async function onEditorDeleted() {
  editorOpen.value = false;
  error.value = "";
  notice.value = t("sync.folders.deleted");
  await refresh();
}

async function toggle(item) {
  busy.value = true;
  error.value = "";

  try {
    await syncFolderSetEnabled(item.id, !item.enabled);
    await refresh();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

async function remove() {
  if (!deleting.value || busy.value) {
    return;
  }

  busy.value = true;
  error.value = "";

  try {
    await syncFolderDelete(deleting.value.id);
    deleting.value = null;
    notice.value = t("sync.folders.deleted");
    await refresh();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

function nodeLabel(node) {
  const item = NODES.find((entry) => entry.value === node);
  return item ? t(item.label) : t("sync.node.unknown", { node });
}

/** 相册数据源没有真实路径，列表里显示为可读名称。 */
function localPathText(path) {
  return String(path ?? "").trim().startsWith("media://")
    ? t("sync.folders.albumName")
    : path;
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
  await refresh();
  loadTerminalCodes();
});

let activated = false;

onActivated(() => {
  if (mobile) {
    mobileActive.value = true;
    startStatusTimer();
    // 首次激活由 onMounted 加载，之后回到本页时刷新
    if (activated) {
      loadMobile();
    }
  }
  activated = true;
});

onDeactivated(() => {
  if (mobile) {
    mobileActive.value = false;
    stopStatusTimer();
  }
});

onBeforeUnmount(() => {
  stopStatusTimer();
  document.removeEventListener("click", closeMenusOnOutsideClick);
});
</script>

<template>
  <PageShell v-if="!mobile" fill :title="$t('menu.folders')" :description="$t('sync.folders.description')">
    <div class="toolbar">
      <div class="toolbar-group">
        <button type="button" class="btn primary" :disabled="busy" @click="openCreate">
          {{ $t("sync.folders.create") }}
        </button>
      </div>
    </div>

    <div v-if="error" class="notice">{{ error }}</div>
    <div v-else-if="notice" class="notice success">{{ notice }}</div>

    <DataTable
      class="table-body"
      :columns="visibleColumns"
      :rows="items"
      :selectable="false"
      :loading="loading"
      :empty-text="$t('sync.folders.empty')"
    >
      <template #cell-localPath="{ row }">
        <span :title="row.localPath">{{ localPathText(row.localPath) }}</span>
      </template>
      <template #cell-remotePath="{ row }">
        <span class="tag">{{ nodeLabel(row.remoteNode) }}</span>
        <span :title="row.remotePath">{{ row.remotePath }}</span>
      </template>
      <template #cell-sync="{ row }">
        {{ syncModeText(row.sync) }}
      </template>
      <template #cell-enabled="{ row }">
        <span class="state" :class="row.enabled ? 'on' : 'off'">
          {{ row.enabled ? $t("common.enabled") : $t("common.disabled") }}
        </span>
      </template>
      <template #cell-actions="{ row }">
        <div class="row-actions">
          <button type="button" class="btn" :disabled="busy" @click="openEdit(row)">
            {{ $t("common.edit") }}
          </button>
          <button type="button" class="btn" :disabled="busy" @click="toggle(row)">
            {{ row.enabled ? $t("sync.folders.disable") : $t("sync.folders.enable") }}
          </button>
          <button type="button" class="btn" :disabled="busy" @click="deleting = row">
            {{ $t("common.delete") }}
          </button>
        </div>
      </template>
    </DataTable>

    <div class="toolbar table-footer">
      <div class="toolbar-group">
        <span class="toolbar-text">{{ $t("sync.folders.total", { count: total }) }}</span>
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
  </PageShell>

  <FoldersMobileList
    v-else
    :rows="mobileRows"
    :loading="mobileLoading"
    :busy="busy"
    :active="mobileActive"
    @create="openCreate"
    @view="openFolderSync"
    @edit="openEdit"
    @logs="openFolderLogs"
    @toggle="toggleWatch"
    @add-common="addCommonFolders"
    @restore="restoreFolders"
  />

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
      <p class="dialog-text">
        {{ $t("sync.folders.deleteConfirm", { name: deleting.name }) }}
      </p>
      <div class="dialog-actions">
        <button type="button" class="btn" :disabled="busy" @click="deleting = null">
          {{ $t("common.cancel") }}
        </button>
        <button type="button" class="btn btn-danger" :disabled="busy" @click="remove">
          {{ $t("common.delete") }}
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.table-body :deep(.cell-path) {
  max-width: 320px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tag {
  display: inline-block;
  margin-right: 6px;
  padding: 1px 6px;
  border-radius: 4px;
  background: var(--hover);
  color: var(--muted);
  font-size: 12px;
}

.state {
  font-size: 12px;
}

.state.on {
  color: var(--success);
}

.state.off {
  color: var(--muted);
}
</style>
