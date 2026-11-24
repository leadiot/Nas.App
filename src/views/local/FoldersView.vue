/**
 * 文件夹视图
 */
<script setup>
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import ColumnSettings from "@/components/ColumnSettings.vue";
import DataTable from "@/components/DataTable.vue";
import PageShell from "@/components/PageShell.vue";
import {
  localHome,
  localList,
  localRoots,
  remoteList,
  syncFolderDelete,
  syncFolderList,
  syncFolderSave,
  syncFolderSetEnabled,
  terminalStatus,
} from "@/api";
import { t } from "@/i18n";
import { useColumnSettings } from "@/composables/useColumnSettings";
import { useTable } from "@/composables/useTable";
import { useTableExport } from "@/composables/useTableExport";
import {
  BOOLEAN,
  CONFLICT,
  DELETE_STRATEGY,
  FILE_KIND,
  FILE_TYPE,
  FREQUENCY,
  FREQUENCY_UNIT,
  PAGE,
  REMOTE_NODE,
  SYNC_MODE,
} from "@/enums";
import { errorText } from "@/utils/format";
import { syncModeText } from "@/utils/sync";

const NODES = [
  { value: REMOTE_NODE.DEVICE, label: "sync.node.devices" },
  { value: REMOTE_NODE.PUBLIC, label: "sync.node.public" },
  { value: REMOTE_NODE.SECRET, label: "sync.node.secret" },
];

const SPACES = {
  [REMOTE_NODE.DEVICE]: "devices",
  [REMOTE_NODE.PUBLIC]: "public",
  [REMOTE_NODE.SECRET]: "secret",
};

const SYNC_OPTIONS = [
  { value: SYNC_MODE.UPLOAD, label: "sync.direction.uploadOnly" },
  { value: SYNC_MODE.DOWNLOAD, label: "sync.direction.downloadOnly" },
  { value: SYNC_MODE.BOTH, label: "sync.direction.twoWay" },
];

const INC_OPTIONS = [
  { value: BOOLEAN.NO, label: "sync.policy.full" },
  { value: BOOLEAN.YES, label: "sync.policy.incremental" },
];

const DSS_OPTIONS = [
  // { value: DELETE_STRATEGY.SKIP, label: "sync.delete.skip" },
  { value: DELETE_STRATEGY.LOGICAL, label: "sync.delete.logical" },
  { value: DELETE_STRATEGY.PHYSICAL, label: "sync.delete.physical" },
];

const CSS_OPTIONS = [
  { value: CONFLICT.SMART, label: "sync.conflict.smart" },
  { value: CONFLICT.LOCAL_FIRST, label: "sync.conflict.localFirst" },
  { value: CONFLICT.REMOTE_FIRST, label: "sync.conflict.remoteFirst" },
  // { value: CONFLICT.TIME_FIRST, label: "sync.conflict.timeFirst" },
];

const FEQ_OPTIONS = [
  { value: FREQUENCY.REALTIME, label: "sync.feq.realtime" },
  { value: FREQUENCY.INTERVAL, label: "sync.feq.interval" },
  { value: FREQUENCY.AT, label: "sync.feq.at" },
  { value: FREQUENCY.MANUAL, label: "sync.feq.manual" },
];

const FEQ_UNITS = [
  { value: FREQUENCY_UNIT.SECOND, label: "sync.unit.second" },
  { value: FREQUENCY_UNIT.MINUTE, label: "sync.unit.minute" },
  { value: FREQUENCY_UNIT.HOUR, label: "sync.unit.hour" },
  { value: FREQUENCY_UNIT.DAY, label: "sync.unit.day" },
];

const CATS = [
  { value: FILE_KIND.IMAGE, label: "sync.cat.image" },
  { value: FILE_KIND.AUDIO, label: "sync.cat.audio" },
  { value: FILE_KIND.VIDEO, label: "sync.cat.video" },
  { value: FILE_KIND.OFFICE, label: "sync.cat.office" },
  { value: FILE_KIND.ARCHIVE, label: "sync.cat.archive" },
];

const SIZE_UNITS = [
  { value: 1, label: "B" },
  { value: 1024, label: "KB" },
  { value: 1048576, label: "MB" },
  { value: 1073741824, label: "GB" },
];

const TABS = [
  { key: "basic", label: "sync.tab.basic" },
  { key: "policy", label: "sync.tab.policy" },
  { key: "include", label: "sync.tab.include" },
  { key: "exclude", label: "sync.tab.exclude" },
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

const FOLDER_COLUMNS = [
  { key: "name", label: "common.name", width: 0, value: (row) => row.name },
  {
    key: "localPath",
    label: "sync.folders.localDir",
    width: 220,
    class: "cell-path",
    value: (row) => row.localPath,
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

const busy = ref(false);
const notice = ref("");
const editor = ref(null);
const editorError = ref("");
const activeTab = ref("basic");
const deleting = ref(null);
const terminalCodes = ref("");

const pickerOpen = ref(false);
const pickerLoading = ref(false);
const pickerError = ref("");
const roots = ref([]);
const picker = ref({ path: "", parent: "", entries: [] });

const remoteOpen = ref(false);
const remoteLoading = ref(false);
const remoteError = ref("");
const remoteSpace = ref("devices");
const remoteItems = ref([]);
const remoteSelected = ref(null);
const remoteStack = ref([{ id: "", name: "", path: "" }]);

const keepDaysEnabled = computed(
  () =>
    editor.value != null &&
    editor.value.sync === SYNC_MODE.UPLOAD &&
    editor.value.inc === BOOLEAN.YES,
);

const remoteCurrentPath = computed(
  () => remoteStack.value[remoteStack.value.length - 1]?.path || "",
);

function nodeLabel(node) {
  const item = NODES.find((entry) => entry.value === node);
  return item ? t(item.label) : t("sync.node.unknown", { node });
}

function splitList(text) {
  return String(text ?? "")
    .split(/[;；,，\n]/)
    .map((part) => part.trim())
    .filter(Boolean);
}

function folderName(path) {
  return String(path ?? "")
    .split(/[\\/]/)
    .filter(Boolean)
    .pop() ?? "";
}

function splitSize(bytes, defaultUnit) {
  const value = Number(bytes ?? 0);
  if (value <= 0) {
    return { value: 0, unit: defaultUnit };
  }
  if (value < 1024) {
    return { value, unit: 1 };
  }
  if (value < 1024 * 1024) {
    return { value: Math.floor(value / 1024), unit: 1024 };
  }
  if (value < 1024 * 1024 * 1024) {
    return { value: Math.floor(value / (1024 * 1024)), unit: 1024 * 1024 };
  }
  return { value: Math.floor(value / (1024 * 1024 * 1024)), unit: 1024 * 1024 * 1024 };
}

function bytesOf(enabled, value, unit) {
  if (!enabled) {
    return 0;
  }

  return Math.max(0, Math.floor(Number(value || 0) * Number(unit || 1)));
}

function emptyEditor() {
  return {
    id: null,
    name: "",
    localPath: "",
    remoteNode: REMOTE_NODE.DEVICE,
    remotePath: "",
    sync: SYNC_MODE.BOTH,
    inc: BOOLEAN.NO,
    css: CONFLICT.SMART,
    dss: DELETE_STRATEGY.LOGICAL,
    feq: FREQUENCY.REALTIME,
    feqQty: 0,
    feqUom: 0,
    autoClean: false,
    keepDays: 30,
    includeAll: true,
    includeCats: [],
    includeExtsText: "",
    includeDocsText: "",
    includeDirsText: "",
    excludeCats: [],
    excludeExtsText: "tmp;temp;swp;log;lnk",
    excludeDocsText: "",
    excludeDirsText: "",
    minSizeEnabled: false,
    minSizeValue: 0,
    minSizeUnit: 1024,
    maxSizeEnabled: false,
    maxSizeValue: 0,
    maxSizeUnit: 1048576,
  };
}

async function loadTerminalCodes() {
  try {
    const info = await terminalStatus();
    terminalCodes.value = info?.terminal_codes ?? "";
  } catch {
    terminalCodes.value = "";
  }
}

function openCreate() {
  notice.value = "";
  editorError.value = "";
  activeTab.value = "basic";
  editor.value = emptyEditor();
}

function openEdit(item) {
  const min = splitSize(item.minSize, 1024);
  const max = splitSize(item.maxSize, 1048576);

  notice.value = "";
  editorError.value = "";
  activeTab.value = "basic";
  editor.value = {
    id: item.id,
    name: item.name,
    localPath: item.localPath,
    remoteNode: item.remoteNode,
    remotePath: item.remotePath || "",
    sync: item.sync || SYNC_MODE.BOTH,
    inc: item.inc || BOOLEAN.NO,
    css: item.css ?? CONFLICT.SMART,
    dss: item.dss || DELETE_STRATEGY.LOGICAL,
    feq: item.feq ?? FREQUENCY.REALTIME,
    feqQty: item.feqQty ?? 0,
    feqUom: item.feqUom ?? 0,
    autoClean: item.autoClean === BOOLEAN.YES,
    keepDays: item.keepDays || 30,
    includeAll: item.includeAll === BOOLEAN.YES,
    includeCats: [...(item.includeCats ?? [])],
    includeExtsText: (item.includeExts ?? []).join(";"),
    includeDocsText: (item.includeDocs ?? []).join(";"),
    includeDirsText: (item.includeDirs ?? []).join(";"),
    excludeCats: [...(item.excludeCats ?? [])],
    excludeExtsText: (item.excludeExts ?? []).join(";"),
    excludeDocsText: (item.excludeDocs ?? []).join(";"),
    excludeDirsText: (item.excludeDirs ?? []).join(";"),
    minSizeEnabled: Number(item.minSize) > 0,
    minSizeValue: min.value,
    minSizeUnit: min.unit,
    maxSizeEnabled: Number(item.maxSize) > 0,
    maxSizeValue: max.value,
    maxSizeUnit: max.unit,
  };
}

function closeEditor() {
  if (!busy.value && !pickerOpen.value && !remoteOpen.value) {
    editor.value = null;
  }
}

function suggestRemotePath(force = false) {
  const current = editor.value;
  if (!current) {
    return;
  }
  // 编辑已有配置时，仅在切换远端节点时重新生成，避免覆盖手工选择的路径。
  if (current.id && !force) {
    return;
  }

  const name = folderName(current.localPath);
  if (!name) {
    return;
  }

  if (current.remoteNode === REMOTE_NODE.DEVICE) {
    current.remotePath = terminalCodes.value
      ? `/Devices/${terminalCodes.value}/${name}`
      : `/Devices/${name}`;
  } else if (current.remoteNode === REMOTE_NODE.SECRET) {
    current.remotePath = `/Secret/${name}`;
  } else {
    current.remotePath = `/Public/${name}`;
  }
}

function setNode(node) {
  if (!editor.value) {
    return;
  }

  editor.value.remoteNode = node;
  suggestRemotePath(true);
}

function toggleCat(field, value) {
  const list = editor.value[field];
  const index = list.indexOf(value);
  if (index >= 0) {
    list.splice(index, 1);
  } else {
    list.push(value);
  }
}

function validate() {
  const current = editor.value;
  if (!current.localPath.trim()) {
    return t("sync.folders.validation.localDir");
  }
  if (!(current.sync >= SYNC_MODE.UPLOAD && current.sync <= SYNC_MODE.BOTH)) {
    return t("sync.folders.validation.direction");
  }
  if (!(current.inc >= BOOLEAN.NO && current.inc <= BOOLEAN.YES)) {
    return t("sync.folders.validation.policy");
  }
  if (
    (current.sync === SYNC_MODE.DOWNLOAD || current.sync === SYNC_MODE.BOTH) &&
    !(current.dss >= DELETE_STRATEGY.SKIP && current.dss <= DELETE_STRATEGY.PHYSICAL)
  ) {
    return t("sync.folders.validation.deletePolicy");
  }
  if (
    (current.sync === SYNC_MODE.DOWNLOAD || current.sync === SYNC_MODE.BOTH) &&
    !(current.css >= CONFLICT.TIME_FIRST && current.css <= CONFLICT.SMART)
  ) {
    return t("sync.folders.validation.conflictPolicy");
  }
  if (
    !current.includeAll &&
    current.includeCats.length === 0 &&
    splitList(current.includeExtsText).length === 0
  ) {
    return t("sync.folders.validation.includeType");
  }

  return "";
}

async function save() {
  if (!editor.value || busy.value) {
    return;
  }

  const message = validate();
  if (message) {
    editorError.value = message;
    return;
  }

  const current = editor.value;
  busy.value = true;
  editorError.value = "";

  try {
    await syncFolderSave({
      id: current.id,
      name: current.name,
      localPath: current.localPath.trim(),
      remoteNode: current.remoteNode,
      remotePath: current.remotePath.trim(),
      sync: current.sync,
      inc: current.inc,
      css: current.css ?? CONFLICT.SMART,
      dss: current.dss,
      feq: current.feq,
      feqQty: Number(current.feqQty) || 0,
      feqUom: Number(current.feqUom) || 0,
      autoClean: current.autoClean ? BOOLEAN.YES : BOOLEAN.NO,
      keepDays: Number(current.keepDays) || 0,
      includeAll: current.includeAll ? BOOLEAN.YES : BOOLEAN.NO,
      includeCats: [...current.includeCats],
      includeExts: splitList(current.includeExtsText),
      includeDocs: splitList(current.includeDocsText),
      includeDirs: splitList(current.includeDirsText),
      excludeCats: [...current.excludeCats],
      excludeExts: splitList(current.excludeExtsText),
      excludeDocs: splitList(current.excludeDocsText),
      excludeDirs: splitList(current.excludeDirsText),
      minSize: bytesOf(current.minSizeEnabled, current.minSizeValue, current.minSizeUnit),
      maxSize: bytesOf(current.maxSizeEnabled, current.maxSizeValue, current.maxSizeUnit),
    });
    editor.value = null;
    notice.value = t("sync.folders.saved");
    await load();
  } catch (e) {
    editorError.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

async function toggle(item) {
  busy.value = true;
  error.value = "";

  try {
    await syncFolderSetEnabled(item.id, !item.enabled);
    await load();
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
    await load();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

async function openPicker() {
  pickerOpen.value = true;
  pickerError.value = "";
  notice.value = "";

  try {
    if (roots.value.length === 0) {
      roots.value = (await localRoots()) ?? [];
    }
  } catch (e) {
    pickerError.value = errorText(e);
  }

  let start = editor.value?.localPath?.trim();
  if (!start) {
    try {
      start = await localHome();
    } catch (e) {
      pickerError.value = errorText(e);
      return;
    }
  }

  await openDir(start);
}

async function openDir(path) {
  pickerLoading.value = true;
  pickerError.value = "";

  try {
    picker.value = await localList(path);
  } catch (e) {
    pickerError.value = errorText(e);
  } finally {
    pickerLoading.value = false;
  }
}

function enterDir(entry) {
  if (entry.isDir) {
    openDir(entry.path);
  }
}

function chooseDir() {
  if (editor.value && picker.value.path) {
    editor.value.localPath = picker.value.path;
    suggestRemotePath();
  }
  pickerOpen.value = false;
}

async function openRemotePicker() {
  if (!editor.value) {
    return;
  }

  remoteOpen.value = true;
  remoteError.value = "";
  remoteSelected.value = null;
  remoteSpace.value = SPACES[editor.value.remoteNode] ?? "public";
  remoteStack.value = [{ id: "", name: "", path: "" }];
  await loadRemote("");
}

async function loadRemote(dirId) {
  remoteLoading.value = true;
  remoteError.value = "";
  remoteSelected.value = null;

  try {
    const result = await remoteList(remoteSpace.value, dirId, 1, PAGE.REMOTE_LIMIT, "");
    remoteItems.value = (result.items ?? []).filter((item) => item.type === FILE_TYPE.DIR);
  } catch (e) {
    remoteItems.value = [];
    remoteError.value = errorText(e);
  } finally {
    remoteLoading.value = false;
  }
}

function selectRemote(item) {
  remoteSelected.value = item;
}

function enterRemote(item) {
  remoteStack.value.push({ id: item.id, name: item.name, path: item.path });
  loadRemote(item.id);
}

function goRemote(index) {
  if (index >= remoteStack.value.length - 1) {
    return;
  }

  remoteStack.value = remoteStack.value.slice(0, index + 1);
  loadRemote(remoteStack.value[remoteStack.value.length - 1].id);
}

function chooseRemotePath() {
  const path = remoteSelected.value?.path || remoteCurrentPath.value;
  if (!path) {
    remoteError.value = t("sync.folders.invalidRemoteDir");
    return;
  }

  editor.value.remotePath = path;
  remoteOpen.value = false;
}

onMounted(async () => {
  document.addEventListener("click", closeMenusOnOutsideClick);
  await loadColumns();
  await load();
  loadTerminalCodes();
});

onBeforeUnmount(() => {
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

    <DataTable
      class="table-body"
      :columns="visibleColumns"
      :rows="items"
      :selectable="false"
      :loading="loading"
      :empty-text="$t('sync.folders.empty')"
    >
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

    <div v-if="editor" class="dialog-mask" @click.self="closeEditor">
      <div class="dialog editor-dialog">
        <h3 class="dialog-title">
          {{ editor.id ? $t("sync.folders.editTitle") : $t("sync.folders.createTitle") }}
        </h3>

        <div class="tabs">
          <button
            v-for="tab in TABS"
            :key="tab.key"
            type="button"
            class="tab"
            :class="{ active: activeTab === tab.key }"
            @click="activeTab = tab.key"
          >
            {{ $t(tab.label) }}
          </button>
        </div>

        <div class="dialog-body">
          <div v-if="editorError" class="notice">{{ editorError }}</div>

          <template v-if="activeTab === 'basic'">
            <div class="form-row">
              <label>{{ $t("common.name") }}</label>
              <input
                v-model="editor.name"
                class="input"
                :placeholder="$t('sync.folders.namePlaceholder')"
              />
            </div>

            <div class="form-row">
              <label>{{ $t("sync.folders.localDir") }}</label>
              <div class="path-row">
                <input
                  v-model="editor.localPath"
                  class="input"
                  :placeholder="$t('sync.folders.localPathPlaceholder')"
                  @blur="suggestRemotePath()"
                />
                <button type="button" class="btn" :disabled="busy" @click="openPicker">
                  {{ $t("sync.folders.choose") }}
                </button>
              </div>
            </div>

            <div class="form-row">
              <label>{{ $t("sync.folders.remoteNode") }}</label>
              <div class="seg">
                <button
                  v-for="node in NODES"
                  :key="node.value"
                  type="button"
                  class="seg-item"
                  :class="{ active: editor.remoteNode === node.value }"
                  @click="setNode(node.value)"
                >
                  {{ $t(node.label) }}
                </button>
              </div>
            </div>

            <div class="form-row">
              <label>{{ $t("sync.folders.remotePath") }}</label>
              <div class="path-row">
                <input
                  v-model="editor.remotePath"
                  class="input"
                  :placeholder="$t('sync.folders.remotePathPlaceholder')"
                />
                <button type="button" class="btn" :disabled="busy" @click="openRemotePicker">
                  {{ $t("sync.folders.choose") }}
                </button>
              </div>
              <span class="hint">{{ $t("sync.folders.remotePathHint") }}</span>
            </div>
          </template>

          <template v-else-if="activeTab === 'policy'">
            <div class="form-row">
              <label>{{ $t("sync.folders.syncDirection") }}</label>
              <select v-model.number="editor.sync" class="select">
                <option v-for="item in SYNC_OPTIONS" :key="item.value" :value="item.value">
                  {{ $t(item.label) }}
                </option>
              </select>
            </div>

            <div class="form-row">
              <label>{{ $t("sync.folders.syncPolicy") }}</label>
              <select v-model.number="editor.inc" class="select">
                <option v-for="item in INC_OPTIONS" :key="item.value" :value="item.value">
                  {{ $t(item.label) }}
                </option>
              </select>
            </div>

            <div class="form-row">
              <label>{{ $t("sync.folders.deletePolicy") }}</label>
              <select v-model.number="editor.dss" class="select" :disabled="editor.sync === SYNC_MODE.UPLOAD">
                <option v-for="item in DSS_OPTIONS" :key="item.value" :value="item.value">
                  {{ $t(item.label) }}
                </option>
              </select>
              <span class="hint">{{ $t("sync.folders.deletePolicyHint") }}</span>
            </div>

            <div class="form-row">
              <label>{{ $t("sync.folders.conflictPolicy") }}</label>
              <select v-model.number="editor.css" class="select" :disabled="editor.sync === SYNC_MODE.UPLOAD">
                <option v-for="item in CSS_OPTIONS" :key="item.value" :value="item.value">
                  {{ $t(item.label) }}
                </option>
              </select>
              <span class="hint">{{ $t("sync.folders.conflictPolicyHint") }}</span>
            </div>

            <div class="form-row">
              <label>{{ $t("sync.folders.frequency") }}</label>
              <div class="inline-row">
                <select v-model.number="editor.feq" class="select">
                  <option v-for="item in FEQ_OPTIONS" :key="item.value" :value="item.value">
                    {{ $t(item.label) }}
                  </option>
                </select>
                <input
                  v-model.number="editor.feqQty"
                  class="input size-input"
                  type="number"
                  min="0"
                  :disabled="editor.feq !== FREQUENCY.INTERVAL && editor.feq !== FREQUENCY.AT"
                />
                <select
                  v-model.number="editor.feqUom"
                  class="select size-unit"
                  :disabled="editor.feq !== FREQUENCY.INTERVAL && editor.feq !== FREQUENCY.AT"
                >
                  <option v-for="item in FEQ_UNITS" :key="item.value" :value="item.value">
                    {{ $t(item.label) }}
                  </option>
                </select>
              </div>
            </div>

            <div class="form-row">
              <label class="checkbox">
                <input
                  v-model="editor.autoClean"
                  type="checkbox"
                  :disabled="!keepDaysEnabled"
                />
                {{ $t("sync.folders.keepEnabled") }}
              </label>
              <div class="inline-row">
                <input
                  v-model.number="editor.keepDays"
                  class="input size-input"
                  type="number"
                  min="1"
                  max="365"
                  :disabled="!keepDaysEnabled || !editor.autoClean"
                />
                <span class="hint">{{ $t("sync.unit.day") }}</span>
              </div>
              <span class="hint">{{ $t("sync.folders.keepHint") }}</span>
            </div>
          </template>

          <template v-else-if="activeTab === 'include'">
            <div class="form-row">
              <label class="checkbox">
                <input v-model="editor.includeAll" type="checkbox" />
                {{ $t("sync.folders.includeAll") }}
              </label>
              <span class="hint">{{ $t("sync.folders.includeAllHint") }}</span>
            </div>

            <div class="form-row">
              <label>{{ $t("sync.folders.fileCategories") }}</label>
              <div class="checks">
                <label
                  v-for="cat in CATS"
                  :key="cat.value"
                  class="checkbox"
                  :class="{ disabled: editor.includeAll }"
                >
                  <input
                    type="checkbox"
                    :checked="editor.includeCats.includes(cat.value)"
                    :disabled="editor.includeAll"
                    @change="toggleCat('includeCats', cat.value)"
                  />
                  {{ $t(cat.label) }}
                </label>
              </div>
            </div>

            <div class="form-row">
              <label>{{ $t("sync.folders.customExts") }}</label>
              <input
                v-model="editor.includeExtsText"
                class="input"
                :disabled="editor.includeAll"
                :placeholder="$t('sync.folders.extsPlaceholder')"
              />
              <span class="hint">{{ $t("sync.folders.extsHint") }}</span>
            </div>

            <div class="form-row">
              <label>{{ $t("sync.folders.includeNames") }}</label>
              <input
                v-model="editor.includeDocsText"
                class="input"
                :disabled="editor.includeAll"
                :placeholder="$t('sync.folders.includeNamesPlaceholder')"
              />
              <span class="hint">{{ $t("sync.folders.includeNamesHint") }}</span>
            </div>

            <div class="form-row">
              <label>{{ $t("sync.folders.includeDirs") }}</label>
              <input
                v-model="editor.includeDirsText"
                class="input"
                :disabled="editor.includeAll"
                :placeholder="$t('sync.folders.includeDirsPlaceholder')"
              />
              <span class="hint">{{ $t("sync.folders.dirsHint") }}</span>
            </div>
          </template>

          <template v-else>
            <div class="form-row">
              <label>{{ $t("sync.folders.excludeExts") }}</label>
              <input
                v-model="editor.excludeExtsText"
                class="input"
                :placeholder="$t('sync.folders.excludeExtsPlaceholder')"
              />
              <span class="hint">{{ $t("sync.folders.extsHint") }}</span>
            </div>

            <div class="form-row">
              <label>{{ $t("sync.folders.excludeNames") }}</label>
              <input
                v-model="editor.excludeDocsText"
                class="input"
                :placeholder="$t('sync.folders.excludeNamesPlaceholder')"
              />
              <span class="hint">{{ $t("sync.folders.excludeNamesHint") }}</span>
            </div>

            <div class="form-row">
              <label>{{ $t("sync.folders.excludeDirs") }}</label>
              <input
                v-model="editor.excludeDirsText"
                class="input"
                :placeholder="$t('sync.folders.excludeDirsPlaceholder')"
              />
              <span class="hint">{{ $t("sync.folders.dirsHint") }}</span>
            </div>

            <div class="form-row">
              <label class="checkbox">
                <input v-model="editor.minSizeEnabled" type="checkbox" />
                {{ $t("sync.folders.minSize") }}
              </label>
              <div class="inline-row">
                <input
                  v-model.number="editor.minSizeValue"
                  class="input size-input"
                  type="number"
                  min="0"
                  :disabled="!editor.minSizeEnabled"
                />
                <select
                  v-model.number="editor.minSizeUnit"
                  class="select size-unit"
                  :disabled="!editor.minSizeEnabled"
                >
                  <option v-for="unit in SIZE_UNITS" :key="unit.value" :value="unit.value">
                    {{ unit.label }}
                  </option>
                </select>
              </div>
            </div>

            <div class="form-row">
              <label class="checkbox">
                <input v-model="editor.maxSizeEnabled" type="checkbox" />
                {{ $t("sync.folders.maxSize") }}
              </label>
              <div class="inline-row">
                <input
                  v-model.number="editor.maxSizeValue"
                  class="input size-input"
                  type="number"
                  min="0"
                  :disabled="!editor.maxSizeEnabled"
                />
                <select
                  v-model.number="editor.maxSizeUnit"
                  class="select size-unit"
                  :disabled="!editor.maxSizeEnabled"
                >
                  <option v-for="unit in SIZE_UNITS" :key="unit.value" :value="unit.value">
                    {{ unit.label }}
                  </option>
                </select>
              </div>
            </div>
          </template>
        </div>

        <div class="dialog-actions">
          <button type="button" class="btn" :disabled="busy" @click="closeEditor">
            {{ $t("common.cancel") }}
          </button>
          <button type="button" class="btn primary" :disabled="busy" @click="save">
            {{ $t("common.save") }}
          </button>
        </div>
      </div>
    </div>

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

    <div v-if="pickerOpen" class="dialog-mask picker-mask">
      <div class="dialog picker-dialog">
        <h3 class="dialog-title">{{ $t("sync.folders.pickLocalTitle") }}</h3>

        <div class="picker-toolbar">
          <div class="drive-list">
            <button
              v-for="root in roots"
              :key="root"
              type="button"
              class="chip"
              @click="openDir(root)"
            >
              {{ root }}
            </button>
            <button type="button" class="chip" @click="openDir(picker.parent)">
              {{ $t("common.up") }}
            </button>
          </div>
        </div>

        <p class="path" :title="picker.path">{{ picker.path || "—" }}</p>
        <div v-if="pickerError" class="notice">{{ pickerError }}</div>

        <div class="picker-list">
          <p v-if="pickerLoading" class="picker-empty">{{ $t("common.loading") }}</p>
          <p v-else-if="picker.entries.filter((entry) => entry.isDir).length === 0" class="picker-empty">
            {{ $t("sync.folders.noSubdirs") }}
          </p>
          <button
            v-for="entry in picker.entries.filter((item) => item.isDir)"
            :key="entry.path"
            type="button"
            class="picker-item"
            @dblclick="enterDir(entry)"
            @click="enterDir(entry)"
          >
            <span class="file-mark dir">D</span>
            <span class="file-name">{{ entry.name }}</span>
          </button>
        </div>

        <div class="dialog-actions">
          <button type="button" class="btn" @click="pickerOpen = false">
            {{ $t("common.cancel") }}
          </button>
          <button type="button" class="btn primary" :disabled="!picker.path" @click="chooseDir">
            {{ $t("sync.folders.chooseThis") }}
          </button>
        </div>
      </div>
    </div>

    <div v-if="remoteOpen" class="dialog-mask picker-mask">
      <div class="dialog picker-dialog">
        <h3 class="dialog-title">{{ $t("sync.folders.pickRemoteTitle") }}</h3>

        <div class="crumbs">
          <template v-for="(node, index) in remoteStack" :key="node.id || 'root'">
            <button
              type="button"
              class="crumb"
              :class="{ current: index === remoteStack.length - 1 }"
              @click="goRemote(index)"
            >
              {{ index === 0 ? $t("sync.folders.rootDir") : node.name }}
            </button>
            <span v-if="index < remoteStack.length - 1" class="crumb-sep">/</span>
          </template>
        </div>

        <p class="path" :title="remoteCurrentPath">{{ remoteCurrentPath || "/" }}</p>
        <div v-if="remoteError" class="notice">{{ remoteError }}</div>

        <div class="picker-list">
          <p v-if="remoteLoading" class="picker-empty">{{ $t("common.loading") }}</p>
          <p v-else-if="remoteItems.length === 0" class="picker-empty">
            {{ $t("sync.folders.noSubdirs") }}
          </p>
          <button
            v-for="entry in remoteItems"
            :key="entry.id"
            type="button"
            class="picker-item"
            :class="{ active: remoteSelected?.id === entry.id }"
            @click="selectRemote(entry)"
            @dblclick="enterRemote(entry)"
          >
            <span class="file-mark dir">D</span>
            <span class="file-name">{{ entry.name }}</span>
          </button>
        </div>

        <div class="dialog-actions">
          <button type="button" class="btn" @click="remoteOpen = false">
            {{ $t("common.cancel") }}
          </button>
          <button
            type="button"
            class="btn primary"
            :disabled="!remoteSelected && !remoteCurrentPath"
            @click="chooseRemotePath"
          >
            {{ $t("sync.folders.chooseThis") }}
          </button>
        </div>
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
  max-width: 320px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.editor-dialog {
  width: 620px;
  max-height: 88vh;
  display: flex;
  flex-direction: column;
}

.dialog-body {
  padding: 12px 2px;
  overflow: auto;
  flex: 1;
}

.tag {
  display: inline-block;
  margin-right: 6px;
  padding: 1px 6px;
  border-radius: 4px;
  background: var(--chip-bg, #eef2f7);
  color: var(--muted);
  font-size: 12px;
}

.state {
  font-size: 12px;
}

.state.on {
  color: var(--success, #2e7d32);
}

.state.off {
  color: var(--muted);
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

.form-row {
  margin-bottom: 12px;
}

.path-row {
  display: flex;
  gap: 8px;
}

.path-row .input {
  flex: 1;
}

.hint {
  font-size: 12px;
  color: var(--muted);
}

.seg {
  display: inline-flex;
  border: 1px solid var(--border);
  border-radius: 6px;
  overflow: hidden;
}

.seg-item {
  padding: 6px 14px;
  border: 0;
  background: var(--panel);
  color: var(--text-soft);
  font-size: 13px;
  cursor: pointer;
}

.seg-item + .seg-item {
  border-left: 1px solid var(--border);
}

.seg-item.active {
  background: var(--accent-soft, #e8f0fe);
  color: var(--accent);
}

.tabs {
  display: flex;
  gap: 4px;
  padding-bottom: 8px;
  border-bottom: 1px solid var(--line, #e4e7ec);
}

.tab {
  padding: 6px 12px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--text-soft);
  font-size: 13px;
  cursor: pointer;
}

.tab:hover {
  background: var(--hover, #f4f6f8);
}

.tab.active {
  background: var(--accent-soft, #e8f0fe);
  color: var(--accent);
  font-weight: 600;
}

.inline-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.size-input {
  width: 120px;
}

.size-unit {
  width: 84px;
}

.checks {
  display: flex;
  flex-wrap: wrap;
  gap: 8px 16px;
}

.checkbox.disabled {
  color: var(--muted);
  cursor: not-allowed;
}

.picker-mask {
  z-index: 60;
}

.picker-dialog {
  width: 520px;
  display: flex;
  flex-direction: column;
}

.picker-toolbar {
  display: flex;
  justify-content: space-between;
  gap: 8px;
}

.drive-list {
  display: flex;
  gap: 6px;
  flex-wrap: wrap;
}

.path {
  margin: 8px 0;
  font-size: 12px;
  color: var(--text-soft);
  word-break: break-all;
}

.picker-list {
  height: 260px;
  overflow: auto;
  border: 1px solid var(--line, #e4e7ec);
  border-radius: 6px;
}

.picker-item {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 6px 10px;
  border: 0;
  background: transparent;
  font-size: 13px;
  text-align: left;
  cursor: pointer;
}

.picker-item:hover {
  background: var(--hover, #f4f6f8);
}

.picker-item.active {
  background: var(--accent-soft, #e8f0fe);
  color: var(--accent);
}

.picker-empty {
  margin: 0;
  padding: 16px;
  font-size: 13px;
  color: var(--muted);
  text-align: center;
}
</style>
