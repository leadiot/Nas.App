<!--
 * 移动端同步目录入口页（宿主 chrome 方案）：
 *   - 顶栏 / 分段 / 全局通知由 MobileLayout 统一渲染，本页只通过 ScPage 的
 *     #actions 注册「新建 + 更多」两个操作；「更多」用标准 ScPopupMenu；
 *   - 内容骨架 = ScPage(layout="fill") → ScPanel（单一滚动层）→ ScList / ScSwipeRow
 *     → ScLoadMore，不再手写 ul / 底部提示 / 页面内边距；
 *   - 同步闸门暂停提示属于「持续状态通知」，交给全局 ScNoticeBar（pushNotice），
 *     失活 / 卸载时撤销，页面不再自绘横幅；
 *   - 编辑复用 SyncFolderEditor，由 ScFullscreenDialog 包装成 Activity 窗口。
 * 对应 Nas.Android CfgFolderActivity；桌面端保留表格版本。
 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import { computed, onActivated, onBeforeUnmount, onDeactivated, onMounted, ref, watch } from "vue";
import ScDialog from "@/components/ScDialog.vue";
import ScFullscreenDialog from "@/components/ScFullscreenDialog.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import ScLoadMore from "@/components/ScLoadMore.vue";
import ScPage from "@/components/ScPage.vue";
import ScPanel from "@/components/ScPanel.vue";
import ScPopupMenu from "@/components/ScPopupMenu.vue";
import ScSwipeRow from "@/components/ScSwipeRow.vue";
import SyncFolderEditor from "@/views/common/SyncFolderEditor.vue";
import {
  syncCommonFolderCandidates,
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
import { dismissNotice, pushNotice } from "@/composables/useGlobalNotices";
import { BOOLEAN, CONFLICT, DELETE_STRATEGY, FREQUENCY, REMOTE_NODE, SYNC_MODE, WATCH } from "@/enums";
import { errorText } from "@/utils/format";
import { openFolderFiles } from "@/views/common/folderFiles";
import { filterLogsByFolder } from "@/views/common/logFilter";
import { ensureStoragePermission } from "@/composables/useStoragePermission";
import { closeOpenSwipe } from "@/composables/useSwipe";

const { folderStatus, gateBanner, refreshStatus, startStatusTimer, stopStatusTimer, statusOf } = useSyncStatus();

const rows = ref([]);
// 首帧即「加载中」：避免 ScList 先闪一下空态再切到加载态（旧模板也有该问题）。
const loading = ref(true);
const active = ref(false);

// 同步闸门暂停提示：页面只负责「注册 / 撤销」，真实渲染由宿主 ScNoticeBar 在
// appbar 正下方统一完成（与离线通知同源），不再在页面内容区自绘横幅。
const GATE_NOTICE_ID = "sync-gate";
function updateGateNotice() {
  if (active.value && gateBanner.value) {
    pushNotice({ id: GATE_NOTICE_ID, message: gateBanner.value });
  } else {
    dismissNotice(GATE_NOTICE_ID);
  }
}
watch(gateBanner, updateGateNotice);
onBeforeUnmount(() => dismissNotice(GATE_NOTICE_ID));

const busy = ref(false);
// watch 操作独立守卫：不与「常用目录 / 恢复目录」共享 busy，避免某个异步操作
// 长时间挂起时把整列 watch 按钮都变成 disabled（表现为点了没反应）。
const watchBusyId = ref(null);
// 乐观状态：点击瞬间先翻转图标 / aria-label，等 refresh() 拉回真实状态再撤销，
// 让按钮在 API 往返期间就有明确反馈。
const pendingWatch = ref({});
const error = ref("");
const notice = ref("");

usePageToast({ error, notice });

const editorOpen = ref(false);
const editorItem = ref(null);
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
  // 只与自身操作互斥：不与「常用目录 / 恢复目录」共享 busy，
  // 否则任何长时间挂起的批量操作都会把整列 watch 按钮变成 disabled。
  if (watchBusyId.value !== null) return;
  watchBusyId.value = row.id;
  error.value = "";
  notice.value = "";
  const stopping = row.status?.watch === WATCH.RUNNING;
  pendingWatch.value = {
    ...pendingWatch.value,
    [String(row.id)]: stopping ? WATCH.STOPPED : WATCH.RUNNING,
  };
  try {
    if (stopping) {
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
    const next = { ...pendingWatch.value };
    delete next[String(row.id)];
    pendingWatch.value = next;
    watchBusyId.value = null;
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

async function loadTerminalCodes() {
  try {
    const info = await terminalStatus();
    terminalCodes.value = info?.terminal_codes ?? "";
  } catch {
    terminalCodes.value = "";
  }
}

onMounted(async () => {
  active.value = true;
  await refresh();
  loadTerminalCodes();
});

let activated = false;

onActivated(() => {
  active.value = true;
  startStatusTimer();
  if (activated) refresh();
  activated = true;
  updateGateNotice();
});

onDeactivated(() => {
  active.value = false;
  stopStatusTimer();
  // KeepAlive 缓存页失活即撤销通知，避免把同步暂停状态带到其它页面。
  updateGateNotice();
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
  const pending = pendingWatch.value[String(row.id)];
  return (pending ?? row.status?.watch) === WATCH.RUNNING;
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

// 「更多」菜单改用标准 ScPopupMenu：开关 / 返回键 / 外部点击 / Escape 由组件自管，
// 页面只提供 items 与选中后的业务动作；候选由 Rust 扫描设备目录并过滤已配置项。
const MENU_ITEMS = [
  { key: "common", labelKey: "sync.folders.addCommon" },
  { key: "restore", labelKey: "sync.folders.restoreFromServer" },
];
const commonOpen = ref(false);
const commonLoading = ref(false);
const commonError = ref("");
const candidates = ref([]);
const selected = ref({});

// 「常用目录」对话框由 ScDialog 内部接管返回键关闭
const selectedItems = computed(() =>
  candidates.value.filter((item) => selected.value[item.path]),
);

function onMenu(key) {
  if (key === "common") openCommon();
  else if (key === "restore") restoreFolders();
}

async function openCommon() {
  if (!(await ensureStoragePermission())) return;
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

/**
 * watch 按钮的触摸兜底：部分 Android WebView 在祖先 touch-action / 手势接管下
 * 会吞掉合成 click，只靠 @click 会表现为「点了没反应」。这里在 touchend 上
 * 判定为短距离轻触即执行业务，并用 lastTap 去重避免与随后的 click 双触发。
 */
const tapStart = { x: 0, y: 0, id: null };
let lastTapId = null;
let lastTapAt = 0;

function onWatchTouchStart(event, row) {
  const touch = event.changedTouches?.[0];
  tapStart.x = touch?.clientX ?? 0;
  tapStart.y = touch?.clientY ?? 0;
  tapStart.id = row.id;
}

function onWatchTouchEnd(event, row) {
  if (tapStart.id !== row.id) return;
  tapStart.id = null;
  const touch = event.changedTouches?.[0];
  // 有位移说明是滑动意图，交给 ScSwipeRow 的手势，不算点击
  if (
    touch &&
    (Math.abs(touch.clientX - tapStart.x) > 10 ||
      Math.abs(touch.clientY - tapStart.y) > 10)
  ) {
    return;
  }
  lastTapId = row.id;
  lastTapAt = Date.now();
  startWatch(row);
}

function onWatchClick(row) {
  alert(row.id);
  if (lastTapId === row.id && Date.now() - lastTapAt < 700) {
    lastTapId = null;
    return;
  }
  alert("row.id");
  startWatch(row);
}

function startWatch(row) {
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
  <!-- #actions 经 pageMeta 注册给宿主 ScAppBar；ownerKey 保证只有激活页会被渲染，
       因此不再需要 Teleport 时代的 active 守卫。 -->
  <ScPage :title="$t('menu.local')" layout="fill">
    <template #actions>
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
      <ScPopupMenu
        :items="MENU_ITEMS"
        align="end"
        :disabled="busy"
        :aria-label="$t('sync.folders.more')"
        @select="onMenu"
      />
    </template>

    <!-- ScPanel 是唯一滚动承载层：列表 / 空态 / 尾部提示都在其中，
         ScPage(layout="fill") 只提供高度链路，宿主 .host-body 不再承担页面滚动。 -->
    <ScPanel surface>
      <ScList
        :loading="loading && displayRows.length === 0"
        :empty="!loading && displayRows.length === 0"
      >
        <template #empty>
          <div class="mf-empty">
            <span class="mobile-empty-icon" aria-hidden="true"><ScIcon name="folder" /></span>
            <p class="mobile-empty-text">{{ $t("sync.folders.empty") }}</p>
            <ScButton type="primary" class="mf-create-btn" :disabled="busy" @click="onCreate">
              {{ $t("sync.folders.create") }}
            </ScButton>
          </div>
        </template>
        <ScSwipeRow
          v-for="row in displayRows"
          :key="row.id"
          :ref="(el) => setRowRef(row.id, el)"
          :actions="SWIPE_ACTIONS"
          @action="onSwipeAction(row, $event)"
          @click="onRowClick(row)"
          @open="openRowId = row.id"
          @close="openRowId = null"
        >
          <!-- 行内含 watch / more 两个按钮，不能用 ScListItem（其根节点是 button）。
               分隔线由 ScList 统一提供，本行只补布局与点击态。 -->
          <div
            class="mf-row-front"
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

            <!-- 忙碌态用 aria-disabled / aria-busy，不用 disabled：后者会让合成 click
                 穿透到行，冒泡到 onFrontClick 后误打开同步文件 -->
            <button
              type="button"
              class="mf-watch"
              :class="{ running: isRunning(row) }"
              :aria-disabled="watchBusyId === row.id"
              :aria-busy="watchBusyId === row.id"
              :aria-label="isRunning(row) ? $t('sync.tasks.stop') : $t('sync.tasks.start')"
              @touchstart.passive="onWatchTouchStart($event, row)"
              @touchend="onWatchTouchEnd($event, row)"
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
      </ScList>

      <!-- 一次性列完即「没有更多数据了」；刷新期间显示加载中。 -->
      <ScLoadMore
        v-if="displayRows.length"
        :loading="loading"
        :has-more="false"
        :count="displayRows.length"
      />
    </ScPanel>
  </ScPage>

  <!-- 编辑/创建文件夹弹窗 -->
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

  <!-- 公共文件夹弹窗：加载 / 空态 / 分隔与行骨架统一交给 ScList + ScListItem，
       勾选框走 #leading，页面只保留候选数据与选中态。
       ScDialog__content 已是唯一滚动层，故 ScList 不再自带 overflow。 -->
  <ScDialog v-model:open="commonOpen" :title="$t('sync.folders.commonDialogTitle')">
    <p v-if="commonError" class="mf-dialog-tip danger">{{ commonError }}</p>
    <ScList
      v-else
      class="mf-dialog-list"
      :divided="false"
      :loading="commonLoading"
      :empty="!commonLoading && candidates.length === 0"
    >
      <template #empty>
        <p class="mf-dialog-tip">{{ $t("sync.folders.commonEmpty") }}</p>
      </template>
      <ScListItem
        v-for="item in candidates"
        :key="item.path"
        :title="item.name"
        :subtitle="item.path"
        :arrow="false"
        @click="toggleCandidate(item.path)"
      >
        <template #leading>
          <input
            type="checkbox"
            class="mf-dialog-check"
            :checked="!!selected[item.path]"
            :aria-label="item.name"
            @click.stop="toggleCandidate(item.path)"
          />
        </template>
      </ScListItem>
    </ScList>
    <template #actions>
      <ScButton @click="commonOpen = false">
        {{ $t("common.cancel") }}
      </ScButton>
      <ScButton type="primary" :disabled="selectedItems.length === 0 || busy" @click="confirmCommon">
        {{ $t("common.confirm") }}
      </ScButton>
    </template>
  </ScDialog>
</template>

<style scoped>
/* 行内容：分隔线由 ScList 统一提供（.sc-list--divided > * + *），这里只做横向布局
   与点击 / 焦点态，不再自带 border-bottom，避免与列表分隔线叠成双线。
   背景交给 ScSwipeRow 的 .sc-swipe__front（--sc-row），故用 transparent。 */
.mf-row-front {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 12px 14px;
  background: transparent;
}

.mf-row-front:active {
  background: var(--sc-hover);
}

.mf-row-front:focus-visible {
  outline: 2px solid var(--sc-focus-ring);
  outline-offset: -2px;
}

/* 空态：ScList 的 .sc-list__state 已居中并给最小高度，这里只补纵向间距。 */
.mf-empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 12px;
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
  /* 行内按钮压在前置层之上，避免被前景层 / 手势层的合成层遮挡命中测试 */
  position: relative;
  z-index: 2;
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 36px;
  height: 36px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: var(--brand-soft);
  color: var(--text);
  /* 禁用双击缩放等延迟手势，让 WebView 尽快派发点击 */
  touch-action: manipulation;
  cursor: pointer;
}

.mf-watch:active {
  background: var(--hover);
}

.mf-watch:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}

.mf-watch.running {
  color: var(--accent);
}

.mf-watch svg {
  width: 16px;
  height: 16px;
}

/* 忙碌态只用 aria 语义 + 视觉，绝不用 disabled 属性：
   disabled 的 button 不派发 click，合成 click 会落到父级 .mf-row-front 并冒泡到
   ScSwipeRow.onFrontClick，表现为「点 watch 却打开了同步文件」。
   防重复由 toggleWatch 的 watchBusyId 守卫负责。 */
.mf-watch[aria-busy="true"] {
  opacity: 0.6;
}

.mf-more {
  position: relative;
  z-index: 2;
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 36px;
  height: 36px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: var(--muted);
  touch-action: manipulation;
  cursor: pointer;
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

/* 常用目录弹窗：纵向布局与滚动由 ScDialog__content 提供，行骨架 / 加载 / 空态
   由 ScList + ScListItem 提供，本块只补提示文案与勾选框尺寸。 */
.mf-dialog-tip {
  margin: 0;
  color: var(--muted);
  font-size: 13px;
  line-height: 1.6;
}

.mf-dialog-tip.danger {
  color: var(--danger);
}

.mf-dialog-list :deep(.sc-list-item:last-child) {
  border-bottom: 0;
}

.mf-dialog-check {
  width: 16px;
  height: 16px;
  margin: 0;
  accent-color: var(--accent);
}
</style>
