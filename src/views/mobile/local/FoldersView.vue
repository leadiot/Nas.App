<!--
 * 移动端同步目录入口页：列表 + 左滑操作 + 顶部「+ / 更多」菜单，编辑复用 SyncFolderEditor。
 * 对应 Nas.Android CfgFolderActivity + activity_cfg_folder_swipe.xml。
 * 数据加载/状态轮询逻辑抽自原 desktop/FoldersView.vue 的 mobile 分支；桌面端保留表格版本。
 -->
<script setup>
import { computed, onActivated, onBeforeUnmount, onDeactivated, onMounted, ref } from "vue";
import FoldersList from "@/views/mobile/local/FoldersList.vue";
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
import { PAGE_KEYS } from "@/pageKeys";
import { usePageToast, showToast } from "@/composables/useToast";
import { BOOLEAN, CONFLICT, DELETE_STRATEGY, FREQUENCY, REMOTE_NODE, SYNC_MODE, WATCH } from "@/enums";
import { errorText } from "@/utils/format";
import { openFolderFiles } from "@/views/common/folderFiles";
import { filterLogsByFolder } from "@/views/common/logFilter";
import { ensureStoragePermission } from "@/composables/useStoragePermission";

const rows = ref([]);
const loading = ref(false);
const folderStatus = ref({});
const active = ref(false);

const busy = ref(false);
const error = ref("");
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

async function refresh() {
  loading.value = true;
  error.value = "";
  try {
    await refreshStatus();
    const result = await syncFolderList(1, 0);
    rows.value = result?.items ?? [];
  } catch (e) {
    error.value = errorText(e);
  } finally {
    loading.value = false;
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

let statusTimer = null;

function startStatusTimer() {
  if (statusTimer) return;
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
  if (busy.value) return;
  busy.value = true;
  error.value = "";
  notice.value = "";
  try {
    if (row.status?.watch === WATCH.RUNNING) {
      await syncStop(row.id);
    } else if (row.enabled) {
      await syncStart(row.id);
    } else {
      await syncFolderSetEnabled(row.id, true);
    }
    await refresh();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

async function addCommonFolders(items) {
  if (busy.value || !items?.length) return;
  if (!(await ensureStoragePermission())) return;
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
    for (const id of created) {
      await syncStart(id).catch(() => {});
    }
    const text = t("sync.folders.commonAdded", { count: created.length });
    notice.value = text;
    showToast(text);
    await refresh();
  } catch (e) {
    error.value = errorText(e);
    await refresh();
  } finally {
    busy.value = false;
  }
}

async function restoreFolders() {
  if (busy.value) return;
  if (!(await ensureStoragePermission())) return;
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
    showToast(text);
    await refresh();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

function openFolderLogs(row) {
  filterLogsByFolder(row);
  goTo(PAGE_KEYS.logs);
}

function openFolderSync(row) {
  openFolderFiles(row);
  goTo(PAGE_KEYS.sync);
}

async function openCreate() {
  if (!(await ensureStoragePermission())) return;
  notice.value = "";
  editorItem.value = null;
  editorOpen.value = true;
}

function openEdit(item) {
  notice.value = "";
  refreshStatus().catch(() => {});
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

async function remove() {
  if (!deleting.value || busy.value) return;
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

async function loadTerminalCodes() {
  try {
    const info = await terminalStatus();
    terminalCodes.value = info?.terminal_codes ?? "";
  } catch {
    terminalCodes.value = "";
  }
}

onMounted(async () => {
  await refresh();
  loadTerminalCodes();
});

let activated = false;

onActivated(() => {
  active.value = true;
  startStatusTimer();
  if (activated) refresh();
  activated = true;
});

onDeactivated(() => {
  active.value = false;
  stopStatusTimer();
});

onBeforeUnmount(() => {
  stopStatusTimer();
});
</script>

<template>
  <FoldersList
    :rows="rows.map((row) => ({ ...row, status: folderStatus[String(row.id)] ?? null }))"
    :loading="loading"
    :busy="busy"
    :active="active"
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
.dialog-mask {
  position: fixed;
  z-index: 100;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 24px;
  background: rgba(0, 0, 0, 0.45);
}

.dialog {
  width: min(100%, 360px);
  padding: 20px;
  border-radius: 12px;
  background: var(--row-bg);
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.18);
}

.dialog-title {
  margin: 0 0 12px;
  font-size: 16px;
}

.dialog-text {
  margin: 0 0 18px;
  color: var(--muted);
  font-size: 14px;
  line-height: 1.6;
}

.dialog-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}

.btn {
  padding: 8px 18px;
  border: 1px solid var(--border);
  border-radius: 6px;
  background: transparent;
  color: var(--text);
  font-size: 14px;
}

.btn:disabled {
  opacity: 0.5;
}

.btn-danger {
  border-color: var(--danger);
  background: var(--danger);
  color: #fff;
}
</style>
