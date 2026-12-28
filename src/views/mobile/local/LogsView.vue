<!--
 * 移动版日志视图：顶部搜索 + ScDrawer 高级筛选，
 * 列表行用 ScListItem 的 #trailing 承载时间 / 方向 / 结果，主区只留文件名与一行描述，
 * 失败行左侧高亮，点行进详情、多选由顶栏「选择」切换，触底加载更多。
 * 全部复用现有 sc 组件；提示统一走全局 Toast。
 * 与桌面版 views/desktop/local/LogsView.vue 拆分独立。
 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScSelect from "@/components/ScSelect.vue";
import { computed, onActivated, onBeforeUnmount, onDeactivated, onMounted, reactive, ref } from "vue";
import ScDialog from "@/components/ScDialog.vue";
import ScDrawer from "@/components/ScDrawer.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScInput from "@/components/ScInput.vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import ScLoadMore from "@/components/ScLoadMore.vue";
import ScPage from "@/components/ScPage.vue";
import ScPanel from "@/components/ScPanel.vue";
import ScPopupMenu from "@/components/ScPopupMenu.vue";
import {
  syncFolderList,
  syncLogClear,
  syncLogDelete,
  syncLogList,
  syncLogRetry,
} from "@/api";
import { useTable } from "@/composables/useTable";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { DIRECTION, FILE_TYPE, PAGE, RESULT } from "@/enums";
import { errorText, formatShortTime, formatSize } from "@/utils/format";
import { fileIconName } from "@/utils/fileIcon";
import { logFilter } from "@/views/common/logFilter";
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
import { useBackHandler } from "@/composables/useBackHandler";

const PULL_THRESHOLD = 64;
const MAX_PULL = 96;

const folders = ref([]);
const busy = ref(false);
const notice = ref("");
const detail = ref(null);
const dialog = ref(null);
const clearDays = ref("30");
// 清理范围（天）：只保留这么多天以后的日志；0 表示清空全部。
const CLEAR_DAY_OPTIONS = [1, 2, 3, 7, 10, 20, 30, 90];
const advancedOpen = ref(false);
const active = ref(false);
const selectMode = ref(false);

// 系统返回键：退出多选。筛选抽屉由 ScDrawer 内部 useBackHandler 接管，
// 确认框 / 详情弹层由 ScDialog 接管，这里不要重复注册。
useBackHandler(selectMode, toggleSelectMode);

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
  allSelected,
  load,
  loadMore,
  search: reloadFirstPage,
  toggle,
  toggleAll,
} = useTable({
  fetcher: (params) => syncLogList(params),
  params: buildParams,
  pageSize: PAGE.SIZE,
  append: true,
});

// 移动端 error / notice 统一由全局 Toast 展示，不渲染内联提示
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
    const result = await syncFolderList();
    folders.value = result.items ?? [];
  } catch {
    folders.value = [];
  }
}

function onSubmitSearch(event) {
  // 提交时收起软键盘，便于立即查看结果
  event?.currentTarget?.querySelector?.("input")?.blur?.();
  document.activeElement?.blur?.();
  search();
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
    return "cloud_upload";
  }
  if (row.dir === DIRECTION.DOWNLOAD) {
    return "cloud_download";
  }
  return "folder_off";
}

function dirColor(row) {
  if (row.dir === DIRECTION.UPLOAD) {
    return "var(--sc-highlight)";
  }
  if (row.dir === DIRECTION.DOWNLOAD) {
    return "var(--sc-primary)";
  }
  return "var(--sc-on-surface-hint)";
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

// 顶栏使用 ScPopupMenu 内置 menu 图标；全选 / 反选 / 退出选择仅在多选态可用。
const selectMenuItems = computed(() => [
  { key: "select", labelKey: "common.action.select", disabled: selectMode.value },
  { key: "all", labelKey: "common.action.selectAll", disabled: !selectMode.value || !items.value.length || allSelected.value },
  { key: "invert", labelKey: "common.action.invertSelection", disabled: !selectMode.value || !items.value.length },
  { key: "exit", labelKey: "common.action.exitSelect", disabled: !selectMode.value },
]);

function invertSelection() {
  const chosen = new Set(selectedIds.value);
  selectedIds.value = items.value.map((row) => row.id).filter((id) => !chosen.has(id));
}

function onSelectMenu(key) {
  if (key === "select") {
    if (!selectMode.value) selectMode.value = true;
    return;
  }
  if (key === "exit") {
    if (selectMode.value) toggleSelectMode();
    return;
  }
  if (!selectMode.value) return;
  if (key === "all" && !allSelected.value) toggleAll();
  else if (key === "invert") invertSelection();
}


// ===== 下拉刷新（对齐原生 SafeSwipeRefreshLayout）=====
const root = ref(null);
const pullDistance = ref(0);
const releaseReady = ref(false);
let pullStartY = 0;
let pullActive = false;

// 列表滚动已移入 ScPanel 内部（.sc-panel__body），下拉刷新需读它的 scrollTop
function panelScrollEl() {
  // 优先 ScPanel 内部滚动层，其次 ScPage(fill) 的 .sc-page__body，最后退回宿主 .host-body。
  return (
    root.value?.$el?.querySelector(".sc-panel__body") ||
    root.value?.$el?.querySelector(".sc-page__body") ||
    root.value?.$el?.closest(".host-body")
  );
}

function onPullStart(event) {
  const view = panelScrollEl();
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
  const view = panelScrollEl();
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
  <ScPage ref="root" layout="flush" fill @touchstart.passive="onPullStart" @touchmove="onPullMove" @touchend="onPullEnd"
    @touchcancel="onPullEnd">
    <template #actions>
      <template v-if="active">
        <ScPopupMenu :items="selectMenuItems" align="end" @select="onSelectMenu" />
      </template>
    </template>

    <ScPanel surface>
      <template #header>
        <div class="ml-pull" :style="{ height: `${pullDistance}px` }">
          <span v-if="pullDistance > 0">
            {{ releaseReady ? $t("sync.logs.releaseHint") : $t("sync.logs.pullHint") }}
          </span>
        </div>

        <form class="ml-search" @submit.prevent="onSubmitSearch">
          <ScInputGroup class="ml-search__group">
            <ScInput v-model="filters.keyword" clearable size="large" type="search"
              :placeholder="$t('sync.logs.keywordPlaceholder')" :aria-label="$t('sync.logs.keywordPlaceholder')">
              <template #prefix><ScIcon name="search" /></template>
            </ScInput>
            <ScButton type="primary" size="large" native-type="submit" :disabled="loading">
              {{ $t("common.action.search") }}
            </ScButton>
            <ScButton size="large" :aria-expanded="advancedOpen" @click="advancedOpen = !advancedOpen">
              {{ $t("sync.logs.advanced") }}
            </ScButton>
          </ScInputGroup>
        </form>

        <div v-if="filters.folderId" class="ml-folder-filter">
          <span>{{ $t("sync.logs.folderFilter", { name: folderName(filters.folderId) }) }}</span>
          <ScButton variant="link" @click="clearFolderFilter">
            {{ $t("common.option.all") }}
          </ScButton>
        </div>
      </template>

      <ScList
        :loading="loading && items.length === 0"
        :empty="!loading && items.length === 0"
      >
        <template #empty>
          <p>{{ $t("sync.logs.empty") }}</p>
        </template>
        <ScListItem v-for="row in items" :key="row.id"
          class="ml-row" :class="{ selected: selectMode && isSelected(row), failed: isFailed(row), dir: row.type === FILE_TYPE.DIR }"
          :aria-label="row.name" @click="onRowClick(row)">
          <template #leading>
            <span v-if="selectMode" class="ml-check" :class="{ on: isSelected(row) }" aria-hidden="true">
              <ScIcon :name="isSelected(row) ? 'check' : 'circle'" />
            </span>
          </template>
          <template #icon><ScIcon :name="rowIconName(row)" /></template>
          <span class="cell-title" :title="row.name">{{ row.name }}</span>
          <span class="ml-desc" :class="{ failed: isFailed(row) }" :title="rowDesc(row)">{{ rowDesc(row) }}</span>
          <template #trailing>
            <span class="ml-row-meta">
              <span class="ml-time">{{ formatShortTime(row.updateTime) }}</span>
              <span class="ml-row-badges">
                <span class="ml-dir" :style="{ color: dirColor(row) }">
                  <ScIcon :name="dirIconName(row)" />
                </span>
                <span v-if="isFailed(row)" class="ml-result failed">{{ resultText(row.result) }}</span>
                <span v-else-if="row.result === RESULT.SUCCESS" class="ml-result success">{{ resultText(row.result) }}</span>
              </span>
            </span>
          </template>
        </ScListItem>
      </ScList>

      <!-- 对齐原生 foot_item_res_file：加载中 / 没有更多数据了 -->
      <ScLoadMore :loading="loading" :has-more="canLoadMore" :count="items.length" @load="loadMore" />

      <template #footer>
        <div v-if="selectMode" class="ml-footer">
          <span class="ml-selected">{{ $t("common.state.selected", { count: selectedIds.length }) }}</span>
          <div class="ml-footer-actions">
            <ScButton :disabled="busy || selectedIds.length === 0" @click="retrySelected">
              {{ $t("common.action.retry") }}
            </ScButton>
            <ScButton type="primary" :disabled="busy" @click="openClear">
              {{ $t("sync.logs.clear") }}
            </ScButton>
            <ScButton type="danger" :disabled="busy || selectedIds.length === 0" @click="openDelete">
              {{ $t("common.action.delete") }}
            </ScButton>
          </div>
        </div>
      </template>
    </ScPanel>

    <!-- 操作弹窗 -->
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
        <ScButton type="danger" :disabled="busy" :loading="busy" :aria-busy="busy"
          @click="confirmDialog">
          {{ $t(dialog.confirmKey) }}
        </ScButton>
      </template>
    </ScDialog>

    <!-- 详情弹窗 -->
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
        <dd>{{ formatShortTime(detail.modifyTime) }}</dd>
        <dt>{{ $t("sync.logs.updatedAt") }}</dt>
        <dd>{{ formatShortTime(detail.updateTime) }}</dd>
        <dt>{{ $t("common.field.created") }}</dt>
        <dd>{{ formatShortTime(detail.createTime) }}</dd>
      </dl>
      <template #actions>
        <ScButton @click="detail = null">
          {{ $t("common.action.close") }}
        </ScButton>
      </template>
    </ScDialog>

    <ScDrawer v-model:open="advancedOpen" :title="$t('sync.logs.advancedTitle')" width="min(340px, 88vw)">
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
      </template>
    </ScDrawer>

  </ScPage>
</template>

<style scoped>
.ml-pull {
  display: flex;
  flex: none;
  align-items: center;
  justify-content: center;
  overflow: hidden;
  color: var(--sc-on-surface-hint);
  font-size: var(--sc-font-xs);
  transition: height var(--sc-motion-fast) ease;
}

.ml-search {
  padding: 10px 14px;
}

.ml-search__group {
  display: flex;
  width: 100%;
}

.ml-search__group :deep(.sc-input) {
  flex: 1;
}

/* 目录筛选提示：对齐原生 item 上方的浅色通栏条 + 强调色链接 */
.ml-folder-filter {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  padding: 8px 14px;
  background: var(--sc-primary-soft);
  color: var(--sc-on-surface-variant);
  font-size: var(--sc-font-xs);
}

.ml-folder-filter .sc-button--link {
  color: var(--sc-primary);
  font-weight: 600;
}

.ml-check {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  border-radius: 50%;
  color: var(--sc-on-surface-hint);
}

.ml-check svg {
  width: 20px;
  height: 20px;
}

.ml-check.on {
  background: var(--sc-primary);
  color: var(--sc-on-primary);
}

/* 右侧状态区：时间与结果右对齐，扫读时与左侧文件名形成清晰对照 */
.ml-row-meta {
  display: flex;
  flex: none;
  flex-direction: column;
  align-items: flex-end;
  gap: 4px;
}

.ml-time {
  color: var(--sc-on-surface-hint);
  font-size: var(--sc-font-xs);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.ml-row-badges {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}

/* 文件类型图标：文件用主题色，目录用强调色（与桌面同步日志一致） */
.ml-row :deep(.sc-list-item__icon) {
  background: var(--sc-primary-soft);
  color: var(--sc-primary);
}

.ml-row.dir :deep(.sc-list-item__icon) {
  background: var(--sc-highlight-soft);
  color: var(--sc-highlight);
}

.ml-dir {
  display: inline-flex;
  flex: none;
  align-items: center;
}

.ml-dir svg {
  width: 14px;
  height: 14px;
}

.ml-result {
  flex: none;
  padding: 1px 8px;
  border-radius: 4px;
  font-size: 11px;
  line-height: 1.6;
}

.ml-result.failed {
  background: var(--sc-error-soft);
  color: var(--sc-error);
}

.ml-result.success {
  background: var(--sc-success-soft);
  color: var(--sc-success);
}

/* 原生描述只有一行；长消息用省略号并保留 title 悬浮全文 */
.ml-desc {
  overflow: hidden;
  color: var(--sc-on-surface-variant);
  font-size: 12px;
  line-height: 1.4;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ml-desc.failed {
  color: var(--sc-error);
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
  padding: 10px 14px;
  border-top: 1px solid var(--sc-outline);
  background: var(--sc-surface);
}

.ml-selected {
  color: var(--sc-on-surface-variant);
  font-size: 12px;
}

.ml-footer-actions {
  display: flex;
  gap: 8px;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 6px;
  min-width: 0;
  font-size: 12px;
  color: var(--sc-on-surface-hint);
}

.dialog-field {
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 12px;
  color: var(--sc-on-surface-hint);
}

.detail-list {
  display: grid;
  grid-template-columns: 84px 1fr;
  gap: 8px 12px;
  min-height: 0;
  margin: 0;
  overflow-y: auto;
  font-size: 12px;
}

.detail-list dt {
  color: var(--sc-on-surface-hint);
}

.detail-list dd {
  margin: 0;
  color: var(--sc-on-surface-variant);
  word-break: break-all;
}
</style>
