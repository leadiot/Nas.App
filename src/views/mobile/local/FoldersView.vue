<!--
 * 移动端同步目录入口页：列表 + 左滑操作 + 顶部「+ / 更多」菜单，编辑复用 SyncFolderEditor。
 * 对应 Nas.Android CfgFolderActivity + activity_cfg_folder_swipe.xml。
 * 数据加载/状态轮询逻辑抽自原 desktop/FoldersView.vue 的 mobile 分支；桌面端保留表格版本。
 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import { computed, onActivated, onDeactivated, onMounted, ref } from "vue";
import ScDialog from "@/components/ScDialog.vue";
import ScFullscreenDialog from "@/components/ScFullscreenDialog.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScPage from "@/components/ScPage.vue";
import ScSwipeRow from "@/components/ScSwipeRow.vue";
import SyncFolderEditor from "@/views/common/SyncFolderEditor.vue";
import {
  syncCommonFolderCandidates,
  syncFolderDelete,
  syncFolderList,
  syncFolderRestore,
  syncFolderSave,
  syncFolderSetEnabled,
  syncStart,
  syncStop,
  terminalStatus,
} from "@/api";
import { t } from "@/i18n";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { useSyncStatus, watchStatusText } from "@/composables/useSyncStatus";
import { usePageToast, showToast } from "@/composables/useToast";
import { BOOLEAN, CONFLICT, DELETE_STRATEGY, FREQUENCY, REMOTE_NODE, SYNC_MODE, WATCH } from "@/enums";
import { errorText } from "@/utils/format";
import { openFolderFiles } from "@/views/common/folderFiles";
import { filterLogsByFolder } from "@/views/common/logFilter";
import { ensureStoragePermission } from "@/composables/useStoragePermission";
import { closeOpenSwipe } from "@/composables/useSwipe";
import { useBackHandler } from "@/composables/useBackHandler";

const { folderStatus, gateBanner, refreshStatus, startStatusTimer, stopStatusTimer, statusOf } = useSyncStatus();

const rows = ref([]);
const loading = ref(false);
const active = ref(false);

const busy = ref(false);
const error = ref("");
const notice = ref("");

usePageToast({ error, notice });

const editorOpen = ref(false);
const editorItem = ref(null);
const deleting = ref(null);
const terminalCodes = ref("");
// 编辑器只负责内容：移动端由 ScFullscreenDialog 包装成 Activity 窗口。
const editorRef = ref(null);
function requestCloseEditor() {
  // 内部目录选择器仍打开时由它们自己消费返回，不关闭窗口。
  return editorRef.value?.requestClose() ?? true;
}

const editorStatus = computed(() => (editorItem.value ? statusOf(editorItem.value.id) : null));

// 列表展示数据：把状态轮询结果合并到行上，供模板直接渲染。
const displayRows = computed(() =>
  rows.value.map((row) => ({ ...row, status: folderStatus[String(row.id)] ?? null })),
);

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
  openFolderFiles(row, "1");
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
// 「详情 / 编辑」两项操作，总宽 160px，与原生 CfgFolderSwipeCallback 对齐
const SWIPE_ACTIONS = computed(() => [
  { key: "detail", label: t("sync.folders.detail"), variant: "muted" },
  { key: "edit", label: t("common.edit") },
]);

const openRowId = ref(null);
// 「更多」按钮通过组件实例展开对应行，与左滑手势等价
const rowRefs = new Map();

function setRowRef(id, el) {
  if (el) {
    rowRefs.set(id, el);
  } else {
    rowRefs.delete(id);
  }
}

function toggleSwipe(row) {
  rowRefs.get(row.id)?.toggle();
}

// 移动端行宽有限，时间只保留必要精度，避免「最近同步 2026/11/27 2…」这种截断。
function formatRowTime(value) {
  const time = Number(value ?? 0);
  if (!time) {
    return "";
  }

  const date = new Date(time);
  const now = new Date();
  const clock = date.toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  });

  if (date.toDateString() === now.toDateString()) {
    return clock;
  }
  if (date.getFullYear() === now.getFullYear()) {
    return `${date.getMonth() + 1}/${date.getDate()} ${clock}`;
  }
  return `${date.getFullYear()}/${date.getMonth() + 1}/${date.getDate()}`;
}

function isRunning(row) {
  return row.status?.watch === WATCH.RUNNING;
}

// 主状态单独一行；错误文案可能较长，允许折到第二行。
function rowState(row) {
  if (!row.enabled) {
    return t("common.disabled");
  }

  const status = row.status;
  if (!status) {
    return t("sync.tasks.state.stopped");
  }
  if (status.error) {
    return status.error;
  }
  return watchStatusText(status);
}

// 次要信息另起一行，避免待上传/待下载/最近同步挤在主状态后被截断。
function rowMeta(row) {
  if (!row.enabled) {
    return "";
  }

  const status = row.status;
  if (!status || status.error || status.watch !== WATCH.RUNNING) {
    return "";
  }

  const parts = [];
  if (status.pendingUpload > 0) {
    parts.push(`${t("sync.tasks.pendingUpload")} ${status.pendingUpload}`);
  }
  if (status.pendingDownload > 0) {
    parts.push(`${t("sync.tasks.pendingDownload")} ${status.pendingDownload}`);
  }
  if (
    status.pendingUpload === 0 &&
    status.pendingDownload === 0 &&
    status.lastTime
  ) {
    parts.push(`${t("sync.tasks.lastSync")} ${formatRowTime(status.lastTime)}`);
  }
  return parts.join(" · ");
}

function rowAriaLabel(row) {
  return `${t("common.open")} ${row.name} ${t("menu.syncFiles")}`;
}

function onCreate() {
  closeOpenSwipe();
  openCreate();
}

// 「更多」菜单与常用目录对话框：候选由 Rust 扫描设备目录并过滤已配置项。
const menuOpen = ref(false);
const commonOpen = ref(false);
const commonLoading = ref(false);
const commonError = ref("");
const candidates = ref([]);
const selected = ref({});

useBackHandler(menuOpen, () => { menuOpen.value = false; });
// 「常用目录」对话框由 ScDialog 内部接管返回键关闭

const selectedItems = computed(() =>
  candidates.value.filter((item) => selected.value[item.path]),
);

function toggleMenu() {
  menuOpen.value = !menuOpen.value;
}

async function openCommon() {
  if (!(await ensureStoragePermission())) return;
  menuOpen.value = false;
  commonOpen.value = true;
  commonLoading.value = true;
  commonError.value = "";
  candidates.value = [];
  selected.value = {};

  try {
    candidates.value = (await syncCommonFolderCandidates()) ?? [];
    // 默认全选，与原生一键添加常用目录的行为对齐，用户可再逐项取消。
    const map = {};
    for (const item of candidates.value) {
      map[item.path] = true;
    }
    selected.value = map;
  } catch (e) {
    commonError.value = errorText(e);
  } finally {
    commonLoading.value = false;
  }
}

function toggleCandidate(path) {
  selected.value = { ...selected.value, [path]: !selected.value[path] };
}

function confirmCommon() {
  if (selectedItems.value.length === 0) {
    return;
  }

  commonOpen.value = false;
  addCommonFolders(selectedItems.value);
}

function onRestore() {
  menuOpen.value = false;
  restoreFolders();
}

// 整行默认动作：打开该目录的同步文件（对齐原生列表项进入目录视图）
function openView(row) {
  closeOpenSwipe();
  openFolderSync(row);
}

function openLogs(row) {
  closeOpenSwipe();
  openFolderLogs(row);
}

function onSwipeAction(row, key) {
  if (key === "detail") {
    openLogs(row);
  } else if (key === "edit") {
    closeOpenSwipe();
    openEdit(row);
  }
}

function onRowClick(row) {
  openView(row);
}

function onWatchClick(row) {
  closeOpenSwipe();
  toggleWatch(row);
}

function onMoreClick(row) {
  // 点击右侧更多按钮与左滑等价，供不便使用手势的场景展开操作菜单
  toggleSwipe(row);
}

function onRowKeydown(event, row) {
  // 内部按钮自行处理回车/空格，只有焦点落在行本身时才打开同步文件
  if (event.target !== event.currentTarget) {
    return;
  }
  if (event.key === "Enter" || event.key === " ") {
    event.preventDefault();
    if (openRowId.value === row.id) {
      closeOpenSwipe();
      return;
    }
    openView(row);
  }
}
</script>

<template>
  <ScPage :title="$t('menu.local')" layout="flush">
    <template #actions>
      <template v-if="active">
      <button
        type="button"
        class="appbar-btn"
        :disabled="busy"
        :title="$t('sync.folders.create')"
        :aria-label="$t('sync.folders.create')"
        @click="onCreate"
      >
        <ScIcon name="plus" />
      </button>
      <button
        type="button"
        class="appbar-btn"
        :disabled="busy"
        :title="$t('sync.folders.more')"
        :aria-label="$t('sync.folders.more')"
        :aria-expanded="menuOpen"
        @click.stop="toggleMenu"
      >
        <ScIcon name="more" />
      </button>
      </template>
    </template>

    <div v-if="menuOpen" class="mf-menu-mask" @click="menuOpen = false"></div>
    <div v-if="menuOpen" class="mf-menu" role="menu">
      <button type="button" class="mf-menu-item" role="menuitem" @click="openCommon">
        {{ $t("sync.folders.addCommon") }}
      </button>
      <button
        type="button"
        class="mf-menu-item"
        role="menuitem"
        :disabled="busy"
        @click="onRestore"
      >
        {{ $t("sync.folders.restoreFromServer") }}
      </button>
    </div>

    <ScDialog v-model:open="commonOpen" :title="$t('sync.folders.commonDialogTitle')">
      <p v-if="commonLoading" class="mf-dialog-tip">{{ $t("common.loading") }}</p>
      <p v-else-if="commonError" class="mf-dialog-tip danger">{{ commonError }}</p>
      <p v-else-if="candidates.length === 0" class="mf-dialog-tip">
        {{ $t("sync.folders.commonEmpty") }}
      </p>
      <div v-else class="mf-dialog-list">
        <label v-for="item in candidates" :key="item.path" class="mf-dialog-item">
          <input
            type="checkbox"
            :checked="!!selected[item.path]"
            @change="toggleCandidate(item.path)"
          />
          <span class="mf-dialog-texts">
            <span class="mf-dialog-name">{{ item.name }}</span>
            <span class="mf-dialog-path">{{ item.path }}</span>
          </span>
        </label>
      </div>
      <template #actions>
        <ScButton @click="commonOpen = false">
          {{ $t("common.cancel") }}
        </ScButton>
        <ScButton type="primary" :disabled="selectedItems.length === 0 || busy" @click="confirmCommon">
          {{ $t("common.confirm") }}
        </ScButton>
      </template>
    </ScDialog>

    <p v-if="gateBanner" class="notice sync-gate-banner">
      {{ gateBanner }}
    </p>
    <p v-if="loading && displayRows.length === 0" class="mobile-empty">
      {{ $t("common.loading") }}
    </p>
    <div v-else-if="displayRows.length === 0" class="mobile-empty-card">
      <span class="mobile-empty-icon" aria-hidden="true"><ScIcon name="folder" /></span>
      <p class="mobile-empty-text">{{ $t("sync.folders.empty") }}</p>
      <ScButton type="primary" class="mf-create-btn" :disabled="busy" @click="onCreate">
        {{ $t("sync.folders.create") }}
      </ScButton>
    </div>
    <ul v-else class="mobile-list">
      <li v-for="row in displayRows" :key="row.id" class="mobile-row">
        <ScSwipeRow
          :ref="(el) => setRowRef(row.id, el)"
          :actions="SWIPE_ACTIONS"
          @action="onSwipeAction(row, $event)"
          @click="onRowClick(row)"
          @open="openRowId = row.id"
          @close="openRowId = null"
        >
          <div
            class="mobile-row-front"
            role="button"
            tabindex="0"
            :aria-label="rowAriaLabel(row)"
            @keydown="onRowKeydown($event, row)"
          >
            <span class="mf-icon" aria-hidden="true">
              <ScIcon name="folder" />
            </span>

            <div class="cell-body">
              <span class="cell-title" :title="row.name">{{ row.name }}</span>
              <span
                class="mf-state"
                :class="{
                  danger: !!row.status?.error,
                  running: row.enabled && isRunning(row) && !row.status?.error,
                }"
                :title="rowState(row)"
              >
                {{ rowState(row) }}
              </span>
              <span v-if="rowMeta(row)" class="cell-sub" :title="rowMeta(row)">
                {{ rowMeta(row) }}
              </span>
            </div>

            <button
              type="button"
              class="mf-watch"
              :class="{ running: isRunning(row) }"
              :disabled="busy"
              :aria-label="isRunning(row) ? $t('sync.tasks.stop') : $t('sync.tasks.start')"
              @click.stop="onWatchClick(row)"
            >
              <ScIcon v-if="isRunning(row)" name="watch-pause" />
              <ScIcon v-else name="watch-play" />
            </button>

            <button
              type="button"
              class="mf-more"
              :aria-label="$t('sync.folders.moreActions')"
              :aria-expanded="openRowId === row.id"
              @click.stop="onMoreClick(row)"
            >
              <ScIcon name="more" />
            </button>
          </div>
        </ScSwipeRow>
      </li>
    </ul>

    <div v-if="displayRows.length" class="mobile-more">
      <span v-if="loading">{{ $t("common.loading") }}</span>
      <span v-else>{{ $t("common.noMore") }}</span>
    </div>
  </ScPage>

  <ScFullscreenDialog v-if="editorOpen" :open="true"
    :title="editorItem?.id ? $t('sync.folders.editTitle') : $t('sync.folders.createTitle')"
    :back="requestCloseEditor" @close="editorOpen = false">
    <template #actions>
      <button v-if="editorItem?.id" type="button"
        :disabled="editorStatus?.watch === WATCH.RUNNING" :aria-label="$t('common.delete')"
        @click="editorRef?.askDelete()">
        <ScIcon name="trash" />
      </button>
    </template>
    <SyncFolderEditor ref="editorRef"
      :folder="editorItem"
      :status="editorStatus"
      :terminal-codes="terminalCodes"
      :show-cancel="false"
      @close="editorOpen = false"
      @saved="onEditorSaved"
      @deleted="onEditorDeleted"
    />
  </ScFullscreenDialog>

  <ScDialog :open="!!deleting" :title="$t('sync.folders.deleteTitle')" @close="deleting = null">
    <p class="dialog-text">
      {{ $t("sync.folders.deleteConfirm", { name: deleting.name }) }}
    </p>
    <template #actions>
      <ScButton :disabled="busy" @click="deleting = null">
        {{ $t("common.cancel") }}
      </ScButton>
      <ScButton type="danger" :disabled="busy" :loading="busy" :aria-busy="busy" @click="remove">
        {{ $t("common.delete") }}
      </ScButton>
    </template>
  </ScDialog>
</template>

<style scoped>
.sync-gate-banner {
  margin: 0;
}

.mf-create-btn {
  height: 36px;
  padding: 0 20px;
  font-size: 14px;
}

.mf-icon {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  border-radius: 50%;
  background: var(--brand-soft);
  color: #ffd700;
}

.mf-icon svg {
  width: 22px;
  height: 22px;
}

.mf-state {
  display: -webkit-box;
  overflow: hidden;
  color: var(--muted);
  font-size: 12px;
  line-height: 1.35;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
}

.mf-state.danger {
  color: var(--danger);
}

.mf-state.running {
  color: var(--success);
}

.mf-watch {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 32px;
  height: 32px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: var(--brand-soft);
  color: var(--text);
}

.mf-watch.running {
  color: var(--accent);
}

.mf-watch svg {
  width: 16px;
  height: 16px;
}

.mf-watch:disabled {
  opacity: 0.5;
}

.mf-more {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 32px;
  height: 32px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: var(--muted);
}

.mf-more svg {
  width: 18px;
  height: 18px;
}

.mf-more:active {
  background: var(--hover);
}

.mf-more:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: -2px;
}

/* 「更多」菜单：固定在顶栏下方，遮罩点击关闭 */
.mf-menu-mask {
  position: fixed;
  z-index: 40;
  inset: 0;
}

.mf-menu {
  position: fixed;
  z-index: 41;
  top: 52px;
  right: 10px;
  display: flex;
  flex-direction: column;
  min-width: 168px;
  overflow: hidden;
  border: 1px solid var(--border);
  border-radius: 10px;
  background: var(--row-bg);
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.18);
}

.mf-menu-item {
  padding: 13px 16px;
  border: 0;
  background: transparent;
  color: var(--text);
  font-size: 14px;
  text-align: left;
}

.mf-menu-item:active {
  background: var(--hover);
}

.mf-menu-item:disabled {
  opacity: 0.5;
}

/* 常用目录弹窗的纵向布局与高度由 ScDialog 提供，本块只补列表与文本样式 */
.mf-dialog-tip {
  margin: 0;
  color: var(--muted);
  font-size: 13px;
  line-height: 1.6;
}

.mf-dialog-tip.danger {
  color: var(--danger);
}

.mf-dialog-list {
  overflow-y: auto;
}

.mf-dialog-item {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 0;
  border-bottom: 1px solid var(--border);
}

.mf-dialog-item:last-child {
  border-bottom: 0;
}

.mf-dialog-texts {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.mf-dialog-name {
  font-size: 14px;
}

.mf-dialog-path {
  overflow: hidden;
  color: var(--muted);
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
