<!--
 * 同步目录移动端列表：点击整行默认打开同步文件，左滑或点击更多按钮露出
 * 「详情（同步日志）/ 编辑（映射配置）」，右侧播放暂停当前同步。
 -->
<script setup>
import { computed, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import { syncCommonFolderCandidates } from "@/api";
import { t } from "@/i18n";
import { ensureStoragePermission } from "@/composables/useStoragePermission";
import { WATCH } from "@/enums";
import { errorText } from "@/utils/format";

defineProps({
  rows: { type: Array, default: () => [] },
  loading: { type: Boolean, default: false },
  busy: { type: Boolean, default: false },
  active: { type: Boolean, default: false },
});

const emit = defineEmits(["create", "view", "edit", "logs", "toggle", "add-common", "restore"]);

const WATCH_TEXT = {
  [WATCH.IDLE]: "sync.tasks.state.pending",
  [WATCH.RUNNING]: "sync.tasks.state.running",
  [WATCH.PAUSED]: "sync.tasks.state.paused",
  [WATCH.STOPPED]: "sync.tasks.state.stopped",
};

// 左滑露出的菜单宽度，与原生 CfgFolderSwipeCallback 的 160dp 对齐
const SWIPE_WIDTH = 160;

const openRowId = ref(null);
const swipe = ref({ id: null, startX: 0, startY: 0, base: 0, dx: 0, active: false });
let swipedAt = 0;

function statusText(status) {
  const key = WATCH_TEXT[status?.watch];
  return key ? t(key) : t("sync.tasks.state.pending");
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
  return statusText(status);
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

function rowOffset(row) {
  if (swipe.value.active && swipe.value.id === row.id) {
    return swipe.value.dx;
  }
  return openRowId.value === row.id ? -SWIPE_WIDTH : 0;
}

function resetSwipe() {
  swipe.value = { id: null, startX: 0, startY: 0, base: 0, dx: 0, active: false };
}

function onTouchStart(event, row) {
  const touch = event.touches[0];
  if (!touch) {
    return;
  }

  if (openRowId.value && openRowId.value !== row.id) {
    openRowId.value = null;
  }

  const base = openRowId.value === row.id ? -SWIPE_WIDTH : 0;
  swipe.value = {
    id: row.id,
    startX: touch.clientX,
    startY: touch.clientY,
    base,
    dx: base,
    active: false,
  };
}

function onTouchMove(event, row) {
  const current = swipe.value;
  const touch = event.touches[0];
  if (!touch || current.id !== row.id) {
    return;
  }

  const deltaX = touch.clientX - current.startX;
  const deltaY = touch.clientY - current.startY;
  if (!current.active) {
    // 横向位移明显大于纵向才认定为左滑，避免抢走列表滚动
    if (Math.abs(deltaX) < 8 || Math.abs(deltaX) <= Math.abs(deltaY)) {
      return;
    }
    current.active = true;
  }

  event.preventDefault();
  current.dx = Math.max(-SWIPE_WIDTH, Math.min(0, current.base + deltaX));
}

function onTouchEnd(event, row) {
  const current = swipe.value;
  if (!current.active || current.id !== row.id) {
    resetSwipe();
    return;
  }

  openRowId.value = current.dx < -SWIPE_WIDTH / 2 ? row.id : null;
  swipedAt = Date.now();
  resetSwipe();
}

function onCreate() {
  openRowId.value = null;
  emit("create");
}

// 「更多」菜单与常用目录对话框：候选由 Rust 扫描设备目录并过滤已配置项。
const menuOpen = ref(false);
const commonOpen = ref(false);
const commonLoading = ref(false);
const commonError = ref("");
const candidates = ref([]);
const selected = ref({});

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
  emit("add-common", selectedItems.value);
}

function onRestore() {
  menuOpen.value = false;
  emit("restore");
}

// 整行默认动作：打开该目录的同步文件（对齐原生列表项进入目录视图）
function openView(row) {
  openRowId.value = null;
  emit("view", row);
}

function openEdit(row) {
  openRowId.value = null;
  emit("edit", row);
}

function openLogs(row) {
  openRowId.value = null;
  emit("logs", row);
}

function onRowClick(row) {
  // 滑动手势结束时浏览器仍会补一次 click，忽略掉
  if (Date.now() - swipedAt < 400) {
    return;
  }

  if (openRowId.value === row.id) {
    openRowId.value = null;
    return;
  }

  openView(row);
}

function onWatchClick(row) {
  // 左滑结束时的合成 click 不应触发播放/暂停
  if (Date.now() - swipedAt < 400) {
    return;
  }

  openRowId.value = null;
  emit("toggle", row);
}

function onMoreClick(row) {
  if (Date.now() - swipedAt < 400) {
    return;
  }
  // 点击右侧更多按钮与左滑等价，供不便使用手势的场景展开操作菜单
  openRowId.value = openRowId.value === row.id ? null : row.id;
}

function onRowKeydown(event, row) {
  // 内部按钮自行处理回车/空格，只有焦点落在行本身时才打开同步文件
  if (event.target !== event.currentTarget) {
    return;
  }
  if (event.key === "Enter" || event.key === " ") {
    event.preventDefault();
    onRowClick(row);
  }
}
</script>

<template>
  <div class="mobile-folders">
    <Teleport v-if="active" to="#mobile-appbar-actions">
      <button
        type="button"
        class="appbar-add"
        :disabled="busy"
        :title="$t('sync.folders.create')"
        :aria-label="$t('sync.folders.create')"
        @click="onCreate"
      >
        <AppIcon name="plus" />
      </button>
      <button
        type="button"
        class="appbar-add"
        :disabled="busy"
        :title="$t('sync.folders.more')"
        :aria-label="$t('sync.folders.more')"
        :aria-expanded="menuOpen"
        @click.stop="toggleMenu"
      >
        <AppIcon name="more" />
      </button>
    </Teleport>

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

    <div v-if="commonOpen" class="mf-dialog-mask" @click.self="commonOpen = false">
      <div class="mf-dialog" role="dialog" :aria-label="$t('sync.folders.commonDialogTitle')">
        <h3 class="mf-dialog-title">{{ $t("sync.folders.commonDialogTitle") }}</h3>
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
        <div class="mf-dialog-actions">
          <button type="button" class="mf-btn" @click="commonOpen = false">
            {{ $t("common.cancel") }}
          </button>
          <button
            type="button"
            class="mf-btn primary"
            :disabled="selectedItems.length === 0 || busy"
            @click="confirmCommon"
          >
            {{ $t("common.confirm") }}
          </button>
        </div>
      </div>
    </div>

    <p v-if="loading && rows.length === 0" class="mf-empty">
      {{ $t("common.loading") }}
    </p>
    <div v-else-if="rows.length === 0" class="mf-empty-card">
      <span class="mf-empty-icon" aria-hidden="true"><AppIcon name="folder" /></span>
      <p class="mf-empty-text">{{ $t("sync.folders.empty") }}</p>
      <button type="button" class="mf-create-btn" :disabled="busy" @click="onCreate">
        {{ $t("sync.folders.create") }}
      </button>
    </div>
    <ul v-else class="mf-list">
      <li v-for="row in rows" :key="row.id" class="mf-row">
        <div
          class="mf-swipe"
          :class="{ dragging: swipe.active && swipe.id === row.id }"
          :style="{ transform: `translateX(${SWIPE_WIDTH + rowOffset(row)}px)` }"
          :aria-hidden="rowOffset(row) === 0"
        >
          <button
            type="button"
            class="mf-swipe-btn mf-detail"
            :tabindex="rowOffset(row) === 0 ? -1 : 0"
            @click.stop="openLogs(row)"
          >
            {{ $t("sync.folders.detail") }}
          </button>
          <button
            type="button"
            class="mf-swipe-btn mf-edit"
            :tabindex="rowOffset(row) === 0 ? -1 : 0"
            @click.stop="openEdit(row)"
          >
            {{ $t("common.edit") }}
          </button>
        </div>

        <div
          class="mf-foreground"
          role="button"
          tabindex="0"
          :aria-label="rowAriaLabel(row)"
          :class="{ dragging: swipe.active && swipe.id === row.id }"
          :style="{ transform: `translateX(${rowOffset(row)}px)` }"
          @touchstart.passive="onTouchStart($event, row)"
          @touchmove="onTouchMove($event, row)"
          @touchend="onTouchEnd($event, row)"
          @touchcancel="onTouchEnd($event, row)"
          @click="onRowClick(row)"
          @keydown="onRowKeydown($event, row)"
        >
          <span class="mf-icon" aria-hidden="true">
            <AppIcon name="folder" />
          </span>

          <div class="mf-texts">
            <span class="mf-name" :title="row.name">{{ row.name }}</span>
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
            <span v-if="rowMeta(row)" class="mf-meta" :title="rowMeta(row)">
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
            <AppIcon v-if="isRunning(row)" name="watch-pause" />
            <AppIcon v-else name="watch-play" />
          </button>

          <button
            type="button"
            class="mf-more"
            :aria-label="$t('sync.folders.moreActions')"
            :aria-expanded="rowOffset(row) !== 0"
            @click.stop="onMoreClick(row)"
          >
            <AppIcon name="more" />
          </button>
        </div>
      </li>
    </ul>

    <div v-if="rows.length" class="mf-list-end">
      <span v-if="loading">{{ $t("common.loading") }}</span>
      <span v-else>{{ $t("common.noMore") }}</span>
    </div>
  </div>
</template>

<style scoped>
.mobile-folders {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.appbar-add {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: #ffffff;
}

.appbar-add svg {
  width: 24px;
  height: 24px;
}

.appbar-add:active {
  background: rgba(255, 255, 255, 0.16);
}

.appbar-add:disabled {
  opacity: 0.5;
}

.mf-empty {
  padding: 36px 12px;
  font-size: 13px;
  color: var(--muted);
  text-align: center;
}

.mf-empty-card {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 12px;
  padding: 48px 24px;
  text-align: center;
}

.mf-empty-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 56px;
  height: 56px;
  border-radius: 50%;
  background: var(--brand-soft);
  color: #ffd700;
}

.mf-empty-icon svg {
  width: 28px;
  height: 28px;
}

.mf-empty-text {
  margin: 0;
  color: var(--muted);
  font-size: 13px;
  line-height: 1.6;
}

.mf-create-btn {
  padding: 8px 20px;
  border: 0;
  border-radius: 6px;
  background: var(--brand);
  color: #ffffff;
  font-size: 14px;
}

.mf-create-btn:disabled {
  opacity: 0.5;
}

/* 与其他移动端列表一致：加载中显示 loading，全部加载完显示「没有更多数据了」 */
.mf-list-end {
  display: flex;
  flex: none;
  justify-content: center;
  padding: 12px 0 16px;
  color: var(--muted);
  font-size: 12px;
}

.mf-list {
  margin: 0;
  padding: 0;
  overflow: hidden;
  list-style: none;
  border-bottom: 1px solid var(--border);
  background: var(--row-bg);
}

.mf-row {
  position: relative;
  overflow: hidden;
  background: var(--row-bg);
}

.mf-swipe {
  position: absolute;
  top: 0;
  right: 0;
  bottom: 0;
  display: flex;
  /* 关闭时整体移出可视区，避免 transform 合成层取整导致底部漏出 1px 按钮色 */
  transition: transform 0.15s ease;
  will-change: transform;
}

.mf-swipe.dragging {
  transition: none;
}

.mf-swipe-btn {
  width: 80px;
  border: 0;
  color: #ffffff;
  font-size: 14px;
}

.mf-detail {
  background: #525252;
}

.mf-edit {
  background: var(--brand);
}

.mf-foreground {
  position: relative;
  z-index: 1;
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 12px 14px;
  border-bottom: 1px solid var(--border);
  background: var(--row-bg);
  touch-action: pan-y;
  user-select: none;
  -webkit-user-select: none;
  will-change: transform;
  transition: transform 0.15s ease;
}

.mf-foreground.dragging {
  transition: none;
}

.mf-foreground:active {
  background: var(--panel-alt);
}

.mf-foreground:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: -2px;
}

.mf-row:last-child .mf-foreground {
  border-bottom: 0;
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

.mf-texts {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.mf-name {
  overflow: hidden;
  color: var(--text);
  font-size: 15px;
  font-weight: 500;
  text-overflow: ellipsis;
  white-space: nowrap;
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

.mf-meta {
  overflow: hidden;
  color: var(--muted);
  font-size: 11px;
  line-height: 1.35;
  text-overflow: ellipsis;
  white-space: nowrap;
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

.mf-dialog-mask {
  position: fixed;
  z-index: 50;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 24px;
  background: rgba(0, 0, 0, 0.45);
}

.mf-dialog {
  display: flex;
  flex-direction: column;
  gap: 12px;
  width: 100%;
  max-width: 420px;
  max-height: 76vh;
  padding: 18px;
  border-radius: 12px;
  background: var(--row-bg);
}

.mf-dialog-title {
  margin: 0;
  font-size: 16px;
}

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

.mf-dialog-actions {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}

.mf-btn {
  padding: 8px 18px;
  border: 1px solid var(--border);
  border-radius: 6px;
  background: transparent;
  color: var(--text);
  font-size: 14px;
}

.mf-btn.primary {
  border-color: var(--brand);
  background: var(--brand);
  color: #ffffff;
}

.mf-btn:disabled {
  opacity: 0.5;
}
</style>
