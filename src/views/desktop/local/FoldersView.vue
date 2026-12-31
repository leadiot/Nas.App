/**
* 同步目录视图（桌面端）：表格 + 分页 + 列设置 + 导出。
* 移动端入口已抽至 src/views/mobile/local/FoldersView.vue，经 mobileNav.js 独立注册。
*/
<script setup>
import ScButton from "@/components/ScButton.vue";
import { computed, onActivated, onBeforeUnmount, onDeactivated, onMounted, ref, watch } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import ColumnSettings from "@/components/ColumnSettings.vue";
import ScTable from "@/components/ScTable.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScPage from "@/components/ScPage.vue";
import SyncFolderEditor from "@/views/common/SyncFolderEditor.vue";
import {
  syncFolderList,
  syncFolderRestore,
  syncRun,
  syncScan,
  syncStart,
  syncStop,
  terminalStatus,
} from "@/api";
import { t } from "@/i18n";
import { useColumnSettings } from "@/composables/useColumnSettings";
import { useSyncStatus } from "@/composables/useSyncStatus";
import { useTable } from "@/composables/useTable";
import { useTableExport } from "@/composables/useTableExport";
import { usePageToast } from "@/composables/useToast";
import { MANUAL, PAGE, REMOTE_NODE, WATCH } from "@/enums";
import { errorText, formatTime } from "@/utils/format";
import { syncFrequencyText, syncModeText, syncPolicyText } from "@/utils/sync";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { openFolderFiles } from "@/views/common/folderFiles";
import { filterLogsByFolder } from "@/views/common/logFilter";

const { items, total, totalPages, page, canPrev, canNext, loading, error, load, changePage } = useTable({
  fetcher: ({ page: current, limit }) => syncFolderList(current, limit),
  pageSize: PAGE.SIZE,
});

const { gateBanner, refreshStatus, startStatusTimer, stopStatusTimer, statusOf, isRunning, statusText } = useSyncStatus();

const busy = ref(false);
const notice = ref("");
usePageToast({ error, notice });

const editorOpen = ref(false);
const editorItem = ref(null);
const terminalCodes = ref("");
// 编辑器只负责内容：桌面端由 ScDialog 包装，关闭统一转发给内容组件的 requestClose。
const editorRef = ref(null);
const editorDialogOpen = ref(true);
watch(editorOpen, (open) => {
  if (open) editorDialogOpen.value = true;
});
function requestCloseEditor() {
  // 内部目录选择器仍打开时 requestClose 返回 false，恢复对话框 open。
  if (editorRef.value?.requestClose() === false) editorDialogOpen.value = true;
}

// 保存按钮在对话框 #actions 里，状态读编辑器暴露的 ref（defineExpose 已解包）。
const editorBusy = computed(() => !!editorRef.value?.busy);
const editorRunning = computed(() => !!editorRef.value?.running);

const ACTIONS = {
  start: { run: syncStart, messageKey: "sync.tasks.noticeStarted" },
  stop: { run: syncStop, messageKey: "sync.tasks.noticeStopped" },
  scan: { run: syncScan, messageKey: "sync.tasks.noticeScan" },
  sync: { run: syncRun, messageKey: "sync.tasks.noticeRun" },
};

const editorStatus = computed(() => (editorItem.value ? statusOf(editorItem.value.id) : null));

const FOLDER_COLUMNS = [
  { key: "name", label: "common.field.name", width: 180, value: (row) => row.name },
  { key: "status", label: "sync.logs.syncStatus", width: 190, class: "col-status", value: (row) => statusText(row) },
  { key: "pending", label: "sync.col.pending", width: 110, class: "col-count", value: (row) => pendingText(row) },
  { key: "sync", label: "sync.folders.syncDirection", width: 100, class: "col-type", value: (row) => syncModeText(row.sync) },
  { key: "inc", label: "sync.folders.syncPolicy", width: 90, class: "col-type", value: (row) => syncPolicyText(row) },
  { key: "feqType", label: "sync.col.frequency", width: 110, class: "col-type", value: (row) => syncFrequencyText(row) },
  {
    key: "lastTime", label: "sync.tasks.lastSync", width: 150, class: "col-time",
    value: (row) => formatTime(task(row).lastTime)
  },
  {
    key: "error", label: "sync.tasks.error", width: 0, minWidth: 120, class: "cell-error",
    value: (row) => task(row).error || "—"
  },
  {
    key: "localPath", label: "sync.folders.localDir", width: 200, class: "cell-path",
    value: (row) => localPathText(row.localPath)
  },
  {
    key: "remotePath", label: "sync.folders.remoteDir", width: 220, class: "cell-path",
    value: (row) => `${nodeLabel(row.remoteNode)} ${row.remotePath}`
  },
  { key: "actions", label: "common.field.actions", width: 120, class: "col-actions" },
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
  // 状态接口失败不应挡住表格刷新；useTable 的 load 自己处理错误提示。
  await refreshStatus().catch(() => { });
  await load();
}

function openCreate() {
  notice.value = "";
  editorItem.value = null;
  editorOpen.value = true;
}

// 从服务端拉取本设备已登记的目录配置，补建本地缺失项（已存在的由后端跳过）
async function restoreFolders() {
  if (busy.value) return;
  busy.value = true;
  error.value = "";
  notice.value = "";
  try {
    const result = await syncFolderRestore();
    notice.value = result?.restored > 0
      ? t("sync.folders.restored", { count: result.restored })
      : t("sync.folders.restoreNone");
    await refresh();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

function openEdit(row) {
  notice.value = "";
  editorItem.value = row;
  editorOpen.value = true;
}

async function onEditorSaved(payload) {
  editorOpen.value = false; error.value = "";
  notice.value = payload?.backedUp === false
    ? t("sync.folders.savedWithRulesPending")
    : t("sync.folders.savedWithRules");
  await refresh();
}

function task(row) {
  return statusOf(row.id) ?? {};
}

function pendingText(row) {
  const info = task(row);
  return `${info.pendingUpload ?? 0}/${info.pendingDownload ?? 0}`;
}

// 列里显示「待上传/待下载」两个数字，悬停提示说明各自含义
const pendingTitle = computed(() =>
  `${t("sync.tasks.pendingUpload")}/${t("sync.tasks.pendingDownload")}`,
);

// 手动任务提交后在后台运行：按钮本身显示进行中文案并转圈，同时挡住重复点击。
const MANUAL_LABEL = {
  [MANUAL.SCAN]: { idle: "sync.tasks.scan", busy: "sync.tasks.stateScanning" },
  [MANUAL.RUN]: { idle: "sync.tasks.run", busy: "sync.tasks.stateSyncing" },
};

function actionLabel(row, kind) {
  const label = MANUAL_LABEL[kind];
  return t(task(row).manual === kind ? label.busy : label.idle);
}

function isManual(row) {
  return !!task(row).manual;
}

async function run(row, kind) {
  const action = ACTIONS[kind];
  if (!action || busy.value) return;
  busy.value = true;
  error.value = "";
  notice.value = "";
  try {
    await action.run(row.id);
    notice.value = t("sync.task.notice", {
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
  openFolderFiles(row, "1");
  goTo(PAGE_KEYS.sync);
}

function openFolderLogs(row) {
  filterLogsByFolder(row);
  goTo(PAGE_KEYS.logs);
}

function nodeLabel(node) {
  const nodes = [
    { value: REMOTE_NODE.DEVICE, label: "sync.node.devices" },
    { value: REMOTE_NODE.PUBLIC, label: "common.space.public" },
    { value: REMOTE_NODE.SECRET, label: "common.space.secret" },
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
  await refresh();
  loadTerminalCodes();
});

onBeforeUnmount(() => {
  document.removeEventListener("click", closeMenusOnOutsideClick);
});

// 页签切走后停止状态轮询，返回时立即补一次状态，避免最长 5 秒的旧数据
let activated = false;

onActivated(() => {
  startStatusTimer();
  if (activated) refreshStatus().catch(() => { });
  activated = true;
});

onDeactivated(stopStatusTimer);
</script>

<template>
  <ScPage fill :title="$t('menu.space.folders')" :description="$t('sync.folders.description')">
    <template #actions>
      <ScButton icon :title="$t('common.action.refresh')" :aria-label="$t('common.action.refresh')" :disabled="loading || busy" @click="refresh">
        <ScIcon name="refresh" />
      </ScButton>
    </template>
    <div class="toolbar">
      <div class="toolbar-group">
        <ScButton type="primary" :disabled="busy" @click="openCreate">
          <ScIcon name="foldersync" />
          {{ $t("sync.folders.create") }}
        </ScButton>
        <ScButton :disabled="busy" @click="restoreFolders">
          <ScIcon name="folderarrowdown" />
          {{ $t("sync.folders.restoreFromServer") }}
        </ScButton>
      </div>
    </div>

    <div v-if="gateBanner" class="notice sync-gate-banner">{{ gateBanner }}</div>

    <ScTable class="table-body" :columns="visibleColumns" :rows="items" :selectable="false" :loading="loading"
      :empty-text="$t('sync.folders.empty')">
      <template #cell-name="{ row }">
        <button type="button" class="folder-link" :title="$t('sync.folders.openFolder')" @click="openFolderSync(row)">{{
          row.name }}</button>
      </template>
      <template #cell-localPath="{ row }">
        <span :title="row.localPath">{{ localPathText(row.localPath) }}</span>
      </template>
      <template #cell-remotePath="{ row }">
        <span class="tag">{{ nodeLabel(row.remoteNode) }}</span>
        <span :title="row.remotePath">{{ row.remotePath }}</span>
      </template>
      <template #cell-sync="{ row }">{{ syncModeText(row.sync) }}</template>
      <template #cell-inc="{ row }">{{ syncPolicyText(row) }}</template>
      <template #cell-feqType="{ row }">{{ syncFrequencyText(row) }}</template>
      <template #cell-pending="{ row }">
        <button type="button" class="pending-link" :title="pendingTitle" @click="openFolderLogs(row)">{{
          pendingText(row) }}</button>
      </template>
      <template #cell-lastTime="{ row }">{{ formatTime(task(row).lastTime) }}</template>
      <template #cell-error="{ row }"><span :title="task(row).error">{{ task(row).error || "—" }}</span></template>
      <template #cell-status="{ row }">
        <div class="task-status">
          <span class="state" :class="{ on: isRunning(row) }">{{ statusText(row) }}</span>
          <div class="row-actions">
            <ScButton icon class="stop" v-if="isRunning(row)" :title="$t('sync.tasks.stop')"
              :aria-label="$t('sync.tasks.stop')" :disabled="busy" @click.stop="run(row, 'stop')">
              <ScIcon name="stop" />
            </ScButton>
            <ScButton icon class="start" v-else :title="$t('sync.tasks.start')" :aria-label="$t('sync.tasks.start')"
              :disabled="busy" @click.stop="run(row, 'start')">
              <ScIcon name="play_arrow" />
            </ScButton>
          </div>
        </div>
      </template>
      <template #cell-actions="{ row }">
        <div class="row-actions">
          <ScButton icon :title="$t('common.action.edit')" :aria-label="$t('common.action.edit')"
            :disabled="busy || isRunning(row) || isManual(row)" @click.stop="openEdit(row)">
            <ScIcon name="edit" />
          </ScButton>
          <ScButton icon :title="actionLabel(row, MANUAL.SCAN)" :aria-label="actionLabel(row, MANUAL.SCAN)"
            :loading="task(row).manual === MANUAL.SCAN" :aria-busy="task(row).manual === MANUAL.SCAN"
            :disabled="busy || isManual(row) || task(row).watch === WATCH.STOPPED" @click.stop="run(row, 'scan')">
            <ScIcon name="scan" />
          </ScButton>
          <ScButton icon :title="actionLabel(row, MANUAL.RUN)" :aria-label="actionLabel(row, MANUAL.RUN)"
            :loading="task(row).manual === MANUAL.RUN" :aria-busy="task(row).manual === MANUAL.RUN"
            :disabled="busy || isManual(row) || task(row).watch === WATCH.STOPPED" @click.stop="run(row, 'sync')">
            <ScIcon name="sync" />
          </ScButton>
        </div>
      </template>
    </ScTable>

    <div class="toolbar table-footer">
      <div class="toolbar-group">
        <span class="toolbar-text">{{ $t("sync.folders.total", { count: total }) }}</span>
        <div class="pager">
          <ScButton :disabled="!canPrev || loading" @click="changePage(-1)">{{ $t("files.list.prevPage") }}</ScButton>
          <span class="pager-text">{{ $t("files.table.pageInfo", { page, pages: totalPages }) }}</span>
          <ScButton :disabled="!canNext || loading" @click="changePage(1)">{{ $t("files.list.nextPage") }}</ScButton>
        </div>
      </div>
      <div class="footer-tools">
        <div class="tool-menu">
          <ScButton icon :title="$t('common.action.export')" :aria-label="$t('common.action.export')"
            :disabled="items.length === 0 || exporting" @click="toggleExportMenu">
            <ScIcon name="download" />
          </ScButton>
          <div v-if="exportMenuOpen" class="tool-popover export-menu">
            <button type="button" class="menu-item" @click="pickExport('csv')">{{ $t("files.table.exportCsv")
            }}</button>
            <button type="button" class="menu-item" @click="pickExport('json')">{{ $t("files.table.exportJson")
            }}</button>
          </div>
        </div>
        <ColumnSettings v-model:open="columnPanelOpen" :columns="columns" :visible-count="visibleColumns.length"
          :title="$t('files.table.columns')" :auto-label="$t('files.table.columnAuto')"
          :reset-label="$t('files.table.columnReset')" @toggle="toggleColumn" @move="moveColumn" @width="setColumnWidth"
          @reset="resetColumns" />
      </div>
    </div>
  </ScPage>

  <ScDialog v-if="editorOpen" v-model:open="editorDialogOpen"
    :title="editorItem?.id ? $t('sync.folders.editTitle') : $t('sync.folders.createTitle')" width="620px"
    @close="requestCloseEditor">
    <SyncFolderEditor ref="editorRef" :folder="editorItem" :status="editorStatus" :terminal-codes="terminalCodes"
      @close="editorOpen = false" @saved="onEditorSaved" />
    <template #actions>
      <ScButton :disabled="editorBusy" @click="requestCloseEditor">
        {{ $t("common.action.cancel") }}
      </ScButton>
      <ScButton type="primary" :disabled="editorBusy || editorRunning" :loading="editorBusy"
        :aria-busy="editorBusy" @click="editorRef?.save()">
        {{ $t("common.action.save") }}
      </ScButton>
    </template>
  </ScDialog>
</template>

<style scoped>
.sync-gate-banner {
  margin: 0;
}

.folder-link {
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--sc-primary);
  font-weight: 600;
  text-align: left;
  cursor: pointer;
}

.folder-link:hover {
  text-decoration: underline;
}

.pending-link {
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--sc-primary);
  cursor: pointer;
  font-variant-numeric: tabular-nums;
}

.pending-link:hover {
  text-decoration: underline;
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

.task-status {
  display: flex;
  align-items: center;
  gap: 8px;
  white-space: nowrap;
}

.task-status .state {
  min-width: 42px;
}

.task-status .start {
  color: var(--sc-primary);
}

.task-status .stop {
  color: var(--danger);
}

.state {
  color: var(--muted);
  font-size: 12px;
}

.state.on {
  color: var(--success);
}
</style>
