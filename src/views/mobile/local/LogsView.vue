<!--
 * 移动版日志视图：布局参照 Nas.Android 的 LogFileActivity ——
 * SafeSwipeRefreshLayout 下拉刷新 + 全屏 RecyclerView；列表项对齐 item_log_file
 * （圆形文件图标、文件名、方向小图标 + 时间、描述、右侧箭头、1dp 分隔线），
 * 点击整行进入详情（原生 LogInfoActivity），触底加载更多 + foot item。
 * 与桌面版 views/desktop/local/LogsView.vue 拆分独立；提示统一走全局 Toast。
 -->
<script setup>
import { onActivated, onBeforeUnmount, onDeactivated, onMounted, reactive, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import {
  syncFolderList,
  syncLogClear,
  syncLogDelete,
  syncLogList,
  syncLogRetry,
} from "@/api";
import { useLoadMore } from "@/composables/useLoadMore";
import { useTable } from "@/composables/useTable";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { DIRECTION, FILE_TYPE, HANDLE, OPT, PAGE, RESULT } from "@/enums";
import { errorText, formatShortTime, formatSize } from "@/utils/format";
import { fileIconName } from "@/utils/fileIcon";
import { logFilter } from "@/views/common/logFilter";

const PULL_THRESHOLD = 64;
const MAX_PULL = 96;

const folders = ref([]);
const busy = ref(false);
const notice = ref("");
const detail = ref(null);
const dialog = ref(null);
const clearDays = ref("30");
const advancedOpen = ref(false);
const active = ref(false);
const selectMode = ref(false);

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
  page,
  canLoadMore,
  loading,
  error,
  selectedIds,
  load,
  loadMore,
  search: reloadFirstPage,
  toggle,
} = useTable({
  fetcher: (params) => syncLogList(params),
  params: buildParams,
  pageSize: PAGE.SIZE,
  append: true,
});

// 移动端 error / notice 统一由全局 Toast 展示，不渲染内联提示
usePageToast({ error, notice });

// 触底追加下一页，对齐原生 ScmScrollAdapter + foot_item_res_file
const sentinel = useLoadMore(loadMore, () => !loading.value && canLoadMore.value);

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
    const result = await syncFolderList();
    folders.value = result.items ?? [];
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

// 从同步目录页 / 同步视图跳转过来时，只看该目录的日志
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

function openDetail(row) {
  detail.value = row;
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

// 列表项三段信息，对齐原生 NasLogFileDvo.getDesc()：操作名 + 状态/消息
function rowDesc(row) {
  const parts = [optText(row.opt), row.message || handleText(row.handle)];
  return parts.join(" · ");
}

function rowIconName(row) {
  return fileIconName(row);
}

function dirIconName(row) {
  if (row.dir === DIRECTION.UPLOAD) {
    return "dir-upload";
  }
  if (row.dir === DIRECTION.DOWNLOAD) {
    return "dir-download";
  }
  return "dir-none";
}

function dirColor(row) {
  if (row.dir === DIRECTION.UPLOAD) {
    return "var(--danger)";
  }
  if (row.dir === DIRECTION.DOWNLOAD) {
    return "var(--accent)";
  }
  return "var(--muted)";
}

function isFailed(row) {
  return row.result === RESULT.FAILURE;
}

// 顶栏「多选」开关：默认态完全对齐原生列表（点击行进详情），
// 开启后点击行切换勾选，底部出现批量操作栏。
function toggleSelectMode() {
  selectMode.value = !selectMode.value;
  if (!selectMode.value) {
    selectedIds.value = [];
  }
}

function isSelected(row) {
  return selectedIds.value.includes(row.id);
}

function onRowClick(row) {
  if (selectMode.value) {
    toggle(row);
    return;
  }
  openDetail(row);
}

function onRowKeydown(event, row) {
  if (event.target !== event.currentTarget) {
    return;
  }
  if (event.key === "Enter" || event.key === " ") {
    event.preventDefault();
    onRowClick(row);
  }
}

// ===== 下拉刷新（对齐原生 SafeSwipeRefreshLayout）=====
const root = ref(null);
const pullDistance = ref(0);
const releaseReady = ref(false);
let pullStartY = 0;
let pullActive = false;

function onPullStart(event) {
  const view = root.value?.closest(".view");
  const touch = event.touches[0];
  // 弹窗 / 抽屉打开时不要响应下拉，避免遮罩上的手势误触发刷新
  if (
    !view ||
    !touch ||
    view.scrollTop > 0 ||
    loading.value ||
    dialog.value ||
    detail.value ||
    advancedOpen.value
  ) {
    return;
  }
  pullStartY = touch.clientY;
  pullActive = true;
}

function onPullMove(event) {
  if (!pullActive) {
    return;
  }

  const touch = event.touches[0];
  const view = root.value?.closest(".view");
  if (!touch) {
    return;
  }

  const delta = touch.clientY - pullStartY;
  if (delta <= 0 || (view && view.scrollTop > 0)) {
    pullActive = false;
    pullDistance.value = 0;
    releaseReady.value = false;
    return;
  }

  event.preventDefault();
  pullDistance.value = Math.min(MAX_PULL, delta * 0.6);
  releaseReady.value = delta >= PULL_THRESHOLD;
}

function onPullEnd() {
  if (!pullActive) {
    return;
  }

  pullActive = false;
  const shouldRefresh = releaseReady.value;
  pullDistance.value = 0;
  releaseReady.value = false;
  if (shouldRefresh) {
    notice.value = "";
    load();
  }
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
  active.value = true;
  await loadFolders();
  await load();
  applyLogFilter();
  activatedOnce = true;
});

onActivated(() => {
  active.value = true;
  // 首次挂载由 onMounted 处理，避免与初始化加载并发覆盖
  if (activatedOnce) {
    applyLogFilter();
  }
});

onDeactivated(() => {
  active.value = false;
});

onBeforeUnmount(() => {
  active.value = false;
});
</script>

<template>
  <div
    ref="root"
    class="ml-page"
    @touchstart.passive="onPullStart"
    @touchmove="onPullMove"
    @touchend="onPullEnd"
    @touchcancel="onPullEnd"
  >
    <Teleport v-if="active" to="#mobile-appbar-actions">
      <button
        type="button"
        class="appbar-select"
        :class="{ active: selectMode }"
        :title="$t('sync.logs.select')"
        :aria-label="$t('sync.logs.select')"
        :aria-pressed="selectMode"
        @click="toggleSelectMode"
      >
        {{ $t("sync.logs.select") }}
      </button>
    </Teleport>

    <div class="ml-pull" :style="{ height: `${pullDistance}px` }">
      <span v-if="pullDistance > 0">
        {{ releaseReady ? $t("sync.logs.releaseHint") : $t("sync.logs.pullHint") }}
      </span>
    </div>

    <div class="ml-tools">
      <div class="ml-search">
        <input
          v-model="filters.keyword"
          class="input"
          type="search"
          :placeholder="$t('sync.logs.keywordPlaceholder')"
          @keyup.enter="search"
        />
        <button type="button" class="btn" :disabled="loading" @click="search">
          {{ $t("common.search") }}
        </button>
      </div>
      <button type="button" class="btn ml-advanced" @click="advancedOpen = true">
        {{ $t("sync.logs.advanced") }}
      </button>
    </div>

    <div v-if="filters.folderId" class="ml-folder-filter">
      <span>{{ $t("sync.logs.folderFilter", { name: folderName(filters.folderId) }) }}</span>
      <button type="button" class="link-btn" @click="clearFolderFilter">
        {{ $t("common.all") }}
      </button>
    </div>

    <div v-if="selectMode" class="ml-select-hint">{{ $t("sync.logs.selectHint") }}</div>

    <p v-if="loading && items.length === 0" class="ml-empty">
      {{ $t("common.loading") }}
    </p>
    <p v-else-if="items.length === 0" class="ml-empty">{{ $t("sync.logs.empty") }}</p>
    <ul v-else class="ml-list">
      <li
        v-for="row in items"
        :key="row.id"
        class="ml-row"
        :class="{ selected: selectMode && isSelected(row) }"
        role="button"
        tabindex="0"
        :aria-label="row.name"
        @click="onRowClick(row)"
        @keydown="onRowKeydown($event, row)"
      >
        <span v-if="selectMode" class="ml-check" :class="{ on: isSelected(row) }" aria-hidden="true">
          <AppIcon :name="isSelected(row) ? 'check' : 'circle'" />
        </span>

        <span
          class="ml-icon"
          :class="row.type === FILE_TYPE.DIR ? 'dir' : 'doc'"
          aria-hidden="true"
        >
          <AppIcon :name="rowIconName(row)" />
        </span>

        <div class="ml-texts">
          <span class="ml-name" :title="row.name">{{ row.name }}</span>
          <span class="ml-sub">
            <span class="ml-dir" :style="{ color: dirColor(row) }">
              <AppIcon :name="dirIconName(row)" />
            </span>
            <span class="ml-time">{{ formatShortTime(row.updateTime) }}</span>
            <span v-if="isFailed(row)" class="ml-result failed">
              {{ resultText(row.result) }}
            </span>
            <span v-else-if="row.result === RESULT.SUCCESS" class="ml-result success">
              {{ resultText(row.result) }}
            </span>
          </span>
          <span class="ml-desc" :class="{ failed: isFailed(row) }" :title="rowDesc(row)">
            {{ rowDesc(row) }}
          </span>
        </div>

        <AppIcon class="ml-chevron" name="chevron-right" />
      </li>
    </ul>

    <!-- 对齐原生 foot_item_res_file：加载中 / 没有更多数据了 -->
    <div ref="sentinel" class="ml-more-tip">
      <span v-if="items.length && loading">{{ $t("common.loading") }}</span>
      <span v-else-if="items.length && !canLoadMore">{{ $t("common.noMore") }}</span>
    </div>

    <div v-if="selectMode" class="ml-footer">
      <span class="ml-selected">{{ $t("common.selected", { count: selectedIds.length }) }}</span>
      <div class="ml-footer-actions">
        <button
          type="button"
          class="ml-act"
          :disabled="busy || selectedIds.length === 0"
          @click="retrySelected"
        >
          {{ $t("common.retry") }}
        </button>
        <button
          type="button"
          class="ml-act danger"
          :disabled="busy || selectedIds.length === 0"
          @click="openDelete"
        >
          {{ $t("common.delete") }}
        </button>
        <button type="button" class="ml-act" :disabled="busy" @click="openClear">
          {{ $t("sync.logs.clear") }}
        </button>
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
          <dd>{{ formatShortTime(detail.modifyTime) }}</dd>
          <dt>{{ $t("sync.logs.updatedAt") }}</dt>
          <dd>{{ formatShortTime(detail.updateTime) }}</dd>
          <dt>{{ $t("sync.logs.createdAt") }}</dt>
          <dd>{{ formatShortTime(detail.createTime) }}</dd>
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
          <button
            type="button"
            class="icon-btn"
            :aria-label="$t('common.close')"
            @click="advancedOpen = false"
          >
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
  </div>
</template>

<style scoped>
.ml-page {
  display: flex;
  flex-direction: column;
  min-height: 100%;
}

.appbar-select {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  height: 32px;
  padding: 0 10px;
  border: 0;
  border-radius: 16px;
  background: transparent;
  color: #ffffff;
  font-size: 14px;
}

.appbar-select.active {
  background: rgba(255, 255, 255, 0.22);
}

.ml-pull {
  display: flex;
  flex: none;
  align-items: center;
  justify-content: center;
  overflow: hidden;
  color: var(--muted);
  font-size: 12px;
  transition: height 0.12s ease;
}

.ml-tools {
  display: flex;
  flex: none;
  gap: 8px;
  padding: 10px 14px 12px;
}

.ml-search {
  display: flex;
  flex: 1;
  gap: 8px;
  min-width: 0;
}

.ml-search .input {
  flex: 1;
  min-width: 0;
}

.ml-advanced {
  flex: none;
}

.ml-folder-filter {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  padding: 0 14px 10px;
  color: var(--text-soft);
  font-size: 12px;
}

.ml-select-hint {
  flex: none;
  padding: 0 14px 10px;
  color: var(--muted);
  font-size: 12px;
}

.ml-empty {
  padding: 36px 12px;
  color: var(--muted);
  font-size: 13px;
  text-align: center;
}

.ml-list {
  margin: 0;
  padding: 0;
  list-style: none;
  border-bottom: 1px solid var(--border);
  background: var(--row-bg);
}

.ml-row {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 12px 14px;
  border-bottom: 1px solid var(--border);
  background: var(--row-bg);
  touch-action: pan-y;
  /* 长列表由浏览器跳过屏幕外行的布局与绘制，配合 useTable 的页数上限使用 */
  content-visibility: auto;
  contain-intrinsic-size: auto 64px;
}

.ml-row:last-child {
  border-bottom: 0;
}

.ml-row:active {
  background: var(--panel-alt);
}

.ml-row.selected {
  background: var(--brand-soft);
}

.ml-row:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: -2px;
}

.ml-check {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  border-radius: 50%;
  color: var(--muted);
}

.ml-check svg {
  width: 20px;
  height: 20px;
}

.ml-check.on {
  background: var(--brand);
  color: #ffffff;
}

.ml-icon {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  border-radius: 50%;
  background: var(--brand-soft);
  color: var(--brand);
}

.ml-icon.dir {
  color: #ffb300;
}

.ml-icon svg {
  width: 22px;
  height: 22px;
}

.ml-texts {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}

.ml-name {
  overflow: hidden;
  color: var(--text);
  font-size: 15px;
  font-weight: 500;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ml-sub {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  color: var(--muted);
  font-size: 11px;
}

.ml-dir {
  display: inline-flex;
  flex: none;
  align-items: center;
}

.ml-dir svg {
  width: 12px;
  height: 12px;
}

.ml-time {
  flex: none;
}

.ml-result {
  flex: none;
  padding: 0 5px;
  border-radius: 4px;
  font-size: 10px;
}

.ml-result.failed {
  background: var(--danger-soft);
  color: var(--danger);
}

.ml-result.success {
  background: var(--success-soft);
  color: var(--success);
}

.ml-desc {
  display: -webkit-box;
  overflow: hidden;
  color: var(--text-soft);
  font-size: 12px;
  line-height: 1.4;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
}

.ml-desc.failed {
  color: var(--danger);
}

.ml-chevron {
  flex: none;
  width: 18px;
  height: 18px;
  color: var(--muted);
}

.ml-more-tip {
  display: flex;
  flex: none;
  justify-content: center;
  padding: 12px 0 16px;
  color: var(--muted);
  font-size: 12px;
}

.ml-footer {
  position: sticky;
  bottom: 0;
  z-index: 2;
  display: flex;
  flex: none;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  margin-top: auto;
  padding: 10px 14px calc(10px + var(--inset-bottom));
  border-top: 1px solid var(--border);
  background: var(--panel);
}

.ml-selected {
  color: var(--text-soft);
  font-size: 12px;
}

.ml-footer-actions {
  display: flex;
  gap: 8px;
}

.ml-act {
  padding: 7px 12px;
  border: 1px solid var(--border);
  border-radius: 6px;
  background: var(--panel);
  color: var(--text);
  font-size: 13px;
}

.ml-act.danger {
  border-color: var(--danger-border);
  color: var(--danger);
}

.ml-act:disabled {
  opacity: 0.45;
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
  width: min(340px, 88vw);
  height: 100%;
  background: var(--panel);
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
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 14px;
  min-height: 0;
  overflow-y: auto;
  padding: 16px;
}

.drawer-foot {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  padding: 12px 16px;
  border-top: 1px solid var(--border);
}

.dialog-wide {
  width: min(520px, calc(100vw - 32px));
  max-height: calc(100vh - 48px);
  overflow-y: auto;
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
  grid-template-columns: 84px 1fr;
  gap: 8px 12px;
  margin: 0;
  font-size: 12px;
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
