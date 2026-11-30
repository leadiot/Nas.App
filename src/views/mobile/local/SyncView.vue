<!--
 * 移动版「同步文件」：布局参照 Nas.Android 的 ResLocalActivity ——
 * 浏览某个同步目录（activeFolder.localPath）下的本地文件，目录栈下钻、
 * 全屏原生列表（圆形图标 + 名称 + 描述 + 右箭头）、文件项左滑露出「详情」、
 * 底部固定「返回上层」大按钮。点击文件按类型压栈打开 views/mobile/viewer 下的独立查看器，
 * 列表页由 KeepAlive 保留目录层级。与桌面版 views/desktop/local/SyncView.vue
 * （同步任务列表）拆分独立；提示统一走全局 Toast。
 -->
<script setup>
import { computed, onActivated, onBeforeUnmount, onDeactivated, onMounted, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import { localList } from "@/api";
import { showToast, usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { goBack, setMobileTitle } from "@/mobileNav";
import { goTo } from "@/navigate";
import { errorText, formatShortTime, formatSize, formatTime } from "@/utils/format";
import { mediaKind } from "@/utils/media";
import { activeFolder } from "@/views/common/folderFiles";
import { openFilePreview, VIEWER_PAGE_KEYS } from "@/views/common/filePreview";
import { recordAccess } from "@/views/common/openFile";

// 仅文件项可左滑，露出一个「详情」按钮（对齐 ResLocalFileAdapter：目录项不参与滑动）
const SWIPE_WIDTH = 88;

const root = ref(null);
const stack = ref([]); // [{ path, name }]，首项为该同步目录的根
const current = ref({ path: "", parent: "", entries: [] });
const loading = ref(false);
const error = ref("");

// 移动端统一用全局 Toast 展示错误，不渲染内联提示
usePageToast({ error });

const active = ref(false); // 控制顶栏 Teleport 的刷新按钮
const detail = ref(null); // 左滑「详情」弹窗的条目

const openRowId = ref(null);
const swipe = ref({ id: null, startX: 0, startY: 0, base: 0, dx: 0, active: false });
let swipedAt = 0;

const folderName = computed(() => activeFolder.name || t("menu.syncFiles"));
const crumbs = computed(() => stack.value);
const currentPath = computed(() => current.value.path || stack.value.at(-1)?.path || "");
const countText = computed(() => t("files.itemCount", { count: current.value.entries.length }));

function rowOffset(entry) {
  if (swipe.value.active && swipe.value.id === entry.path) {
    return swipe.value.dx;
  }
  return openRowId.value === entry.path ? -SWIPE_WIDTH : 0;
}

function resetSwipe() {
  swipe.value = { id: null, startX: 0, startY: 0, base: 0, dx: 0, active: false };
}

function onTouchStart(event, entry) {
  const touch = event.touches[0];
  // 目录项不支持滑动操作，保持点击进入下级（对齐原生适配器）
  if (!touch || entry.isDir) {
    return;
  }

  if (openRowId.value && openRowId.value !== entry.path) {
    openRowId.value = null;
  }

  const base = openRowId.value === entry.path ? -SWIPE_WIDTH : 0;
  swipe.value = {
    id: entry.path,
    startX: touch.clientX,
    startY: touch.clientY,
    base,
    dx: base,
    active: false,
  };
}

function onTouchMove(event, entry) {
  const state = swipe.value;
  const touch = event.touches[0];
  if (!touch || state.id !== entry.path) {
    return;
  }

  const deltaX = touch.clientX - state.startX;
  const deltaY = touch.clientY - state.startY;
  if (!state.active) {
    // 横向位移明显大于纵向才认定为左滑，避免抢走列表滚动
    if (Math.abs(deltaX) < 8 || Math.abs(deltaX) <= Math.abs(deltaY)) {
      return;
    }
    state.active = true;
  }

  event.preventDefault();
  state.dx = Math.max(-SWIPE_WIDTH, Math.min(0, state.base + deltaX));
}

function onTouchEnd(event, entry) {
  const state = swipe.value;
  if (!state.active || state.id !== entry.path) {
    resetSwipe();
    return;
  }

  openRowId.value = state.dx < -SWIPE_WIDTH / 2 ? entry.path : null;
  swipedAt = Date.now();
  resetSwipe();
}

function entryDesc(entry) {
  if (entry.isDir) {
    return t("files.folder");
  }

  const size = formatSize(entry.size, "");
  const time = formatShortTime(entry.modified, "");
  return [size, time].filter(Boolean).join(" · ") || t("files.file");
}

function rowAriaLabel(entry) {
  return `${t("common.open")} ${entry.name}`;
}

async function loadDir(path) {
  loading.value = true;
  error.value = "";

  try {
    current.value = await localList(path);
  } catch (e) {
    error.value = errorText(e);
    current.value = { path, parent: "", entries: [] };
  } finally {
    loading.value = false;
  }
}

function scrollToTop() {
  root.value?.closest(".view")?.scrollTo({ top: 0 });
}

function enter(entry) {
  stack.value = [...stack.value, { path: entry.path, name: entry.name }];
  openRowId.value = null;
  resetSwipe();
  scrollToTop();
  loadDir(entry.path);
}

function goToCrumb(index) {
  if (index >= stack.value.length - 1) {
    return;
  }

  stack.value = stack.value.slice(0, index + 1);
  const target = stack.value.at(-1);
  openRowId.value = null;
  resetSwipe();
  scrollToTop();
  loadDir(target.path);
}

// 底部固定「返回上层」：子目录弹出一级，根目录退回同步目录列表
// （对齐原生 selectLast：目录栈清空后 finish 回到配置页）
function goUp() {
  if (stack.value.length > 1) {
    goToCrumb(stack.value.length - 2);
    return;
  }

  if (!goBack()) {
    goTo("folders");
  }
}

// 预览改为压栈打开独立页面（对齐原生启动独立 Activity），列表页由 KeepAlive 保留状态
function openPreview(entry) {
  const kind = mediaKind(entry.name);
  if (!kind) {
    showToast(t("files.remote.unsupported"));
    return;
  }

  // 原生图片/音频播放器会重建同目录同类列表并按当前文件定位索引，这里对齐该行为
  const entries = ["image", "audio"].includes(kind)
    ? current.value.entries
        .filter((item) => !item.isDir && mediaKind(item.name) === kind)
        .map((item) => ({ path: item.path, name: item.name }))
    : [];
  recordAccess({
    resType: 0,
    resId: "",
    kind: 0,
    name: entry.name,
    path: entry.path,
    realPath: entry.path,
  });
  openFilePreview({ kind, path: entry.path, name: entry.name, local: true }, entries);
  // 查看器页顶栏显示文件名，返回/切页时由导航统一清空
  setMobileTitle(entry.name);
  goTo(VIEWER_PAGE_KEYS[kind]);
}

function onRowClick(entry) {
  // 滑动手势结束时浏览器仍会补一次 click，忽略掉
  if (Date.now() - swipedAt < 400) {
    return;
  }

  if (openRowId.value === entry.path) {
    openRowId.value = null;
    return;
  }

  if (entry.isDir) {
    enter(entry);
    return;
  }

  openPreview(entry);
}

function onRowKeydown(event, entry) {
  if (event.target !== event.currentTarget) {
    return;
  }
  if (event.key === "Enter" || event.key === " ") {
    event.preventDefault();
    onRowClick(entry);
  }
}

function showDetail(entry) {
  openRowId.value = null;
  detail.value = entry;
}

function refresh() {
  const path = stack.value.at(-1)?.path;
  if (path) {
    loadDir(path);
  }
}

// KeepAlive 缓存下按 token 区分「切换了另一个目录」与「切回同一目录」。
let appliedToken = -1;
let skipFirstActivate = true;

function applyFolder() {
  if (activeFolder.token === appliedToken) {
    // 同一目录切回：刷新当前层级，不重置目录栈
    refresh();
    return;
  }

  appliedToken = activeFolder.token;
  detail.value = null;
  openRowId.value = null;
  resetSwipe();

  const path = activeFolder.localPath;
  // 相册数据源没有可浏览的本地目录，文件列表保持为空而不是报路径错误。
  if (String(path ?? "").trim().startsWith("media://")) {
    stack.value = [];
    current.value = { path: "", parent: "", entries: [] };
    return;
  }
  stack.value = path ? [{ path, name: activeFolder.name || folderName.value }] : [];
  current.value = { path: "", parent: "", entries: [] };

  if (path) {
    loadDir(path);
  }
}

onMounted(() => {
  active.value = true;
  applyFolder();
});

// 首次挂载紧跟的 onActivated 由 onMounted 负责，跳过以免重复请求
onActivated(() => {
  active.value = true;
  if (skipFirstActivate) {
    skipFirstActivate = false;
    return;
  }
  applyFolder();
});

onDeactivated(() => {
  active.value = false;
});

onBeforeUnmount(() => {
  active.value = false;
});
</script>

<template>
  <div ref="root" class="ms-page">
    <Teleport v-if="active" to="#mobile-appbar-actions">
      <button
        type="button"
        class="appbar-refresh"
        :aria-label="$t('common.refresh')"
        :disabled="loading"
        @click="refresh"
      >
        <AppIcon name="refresh" />
      </button>
    </Teleport>

    <div class="ms-header">
      <div class="ms-crumbs">
        <template v-for="(crumb, index) in crumbs" :key="crumb.path">
          <button
            v-if="index < crumbs.length - 1"
            type="button"
            class="ms-crumb"
            @click="goToCrumb(index)"
          >
            {{ crumb.name }}
          </button>
          <span v-else class="ms-crumb current">{{ crumb.name }}</span>
          <span v-if="index < crumbs.length - 1" class="ms-sep">/</span>
        </template>
      </div>
      <p class="ms-path" :title="currentPath">{{ currentPath || "—" }}</p>
      <div class="ms-summary">{{ countText }}</div>
    </div>

    <p v-if="loading && current.entries.length === 0" class="ms-empty">
      {{ $t("common.loading") }}
    </p>
    <div v-else-if="current.entries.length === 0" class="ms-empty-card">
      <span class="ms-empty-icon" aria-hidden="true"><AppIcon name="folder" /></span>
      <p class="ms-empty-text">{{ $t("files.currentEmpty") }}</p>
    </div>
    <ul v-else class="ms-list">
      <li v-for="entry in current.entries" :key="entry.path" class="ms-row">
        <div
          v-if="!entry.isDir"
          class="ms-swipe"
          :class="{ dragging: swipe.active && swipe.id === entry.path }"
          :style="{ transform: `translateX(${SWIPE_WIDTH + rowOffset(entry)}px)` }"
          :aria-hidden="rowOffset(entry) === 0"
        >
          <button
            type="button"
            class="ms-swipe-btn"
            :tabindex="rowOffset(entry) === 0 ? -1 : 0"
            @click.stop="showDetail(entry)"
          >
            {{ $t("files.remote.detail") }}
          </button>
        </div>

        <div
          class="ms-foreground"
          role="button"
          tabindex="0"
          :aria-label="rowAriaLabel(entry)"
          :class="{ dragging: swipe.active && swipe.id === entry.path }"
          :style="{ transform: `translateX(${rowOffset(entry)}px)` }"
          @touchstart.passive="onTouchStart($event, entry)"
          @touchmove="onTouchMove($event, entry)"
          @touchend="onTouchEnd($event, entry)"
          @touchcancel="onTouchEnd($event, entry)"
          @click="onRowClick(entry)"
          @keydown="onRowKeydown($event, entry)"
        >
          <span class="ms-icon" :class="{ file: !entry.isDir }" aria-hidden="true">
            <AppIcon :name="entry.isDir ? 'folder' : 'file'" />
          </span>

          <div class="ms-texts">
            <span class="ms-name" :title="entry.name">{{ entry.name }}</span>
            <span class="ms-desc" :title="entryDesc(entry)">{{ entryDesc(entry) }}</span>
          </div>

          <AppIcon class="ms-chevron" name="chevron-right" />
        </div>
      </li>
    </ul>

    <!-- 对齐原生 foot_item_res_file：一次性列完即「没有更多数据了」 -->
    <div v-if="current.entries.length" class="ms-more-tip">
      <span v-if="loading">{{ $t("common.loading") }}</span>
      <span v-else>{{ $t("common.noMore") }}</span>
    </div>

    <!-- 对齐原生 activity_res_local 底部固定的「返回上层」大按钮 -->
    <div class="ms-footer">
      <button type="button" class="ms-up-btn" @click="goUp">
        <AppIcon name="go-up" />
        <span>{{ $t("files.remote.goUp") }}</span>
      </button>
    </div>

    <!-- 左滑「详情」：只读展示文件属性（原生另一项「删除」涉及物理删除，本工程暂不提供） -->
    <div v-if="detail" class="dialog-mask" @click.self="detail = null">
      <div class="dialog">
        <h3 class="dialog-title">{{ $t("files.remote.detail") }}</h3>
        <dl class="ms-detail">
          <dt>{{ $t("common.name") }}</dt>
          <dd>{{ detail.name }}</dd>
          <dt>{{ $t("common.type") }}</dt>
          <dd>{{ detail.isDir ? $t("files.folder") : $t("files.file") }}</dd>
          <dt>{{ $t("common.path") }}</dt>
          <dd>{{ detail.path }}</dd>
          <dt>{{ $t("common.size") }}</dt>
          <dd>{{ detail.isDir ? "—" : formatSize(detail.size, "0 B") }}</dd>
          <dt>{{ $t("common.modified") }}</dt>
          <dd>{{ formatTime(detail.modified) }}</dd>
        </dl>
        <div class="dialog-actions">
          <button type="button" class="btn" @click="detail = null">
            {{ $t("common.close") }}
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.ms-page {
  display: flex;
  flex-direction: column;
  min-height: 100%;
}

.appbar-refresh {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 36px;
  height: 36px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: #ffffff;
}

.appbar-refresh svg {
  width: 20px;
  height: 20px;
}

.appbar-refresh:disabled {
  opacity: 0.5;
}

/* 页面已无四周边衬，非列表区域自己补回水平留白 */
.ms-header {
  flex: none;
  padding: 10px 14px 6px;
}

.ms-crumbs {
  display: flex;
  flex-wrap: nowrap;
  align-items: center;
  overflow-x: auto;
  white-space: nowrap;
}

.ms-crumb {
  flex: none;
  padding: 2px 0;
  border: 0;
  background: transparent;
  color: var(--accent);
  font-size: 13px;
}

.ms-crumb.current {
  color: var(--text);
  font-weight: 500;
}

.ms-sep {
  flex: none;
  padding: 0 6px;
  color: var(--muted);
  font-size: 12px;
}

.ms-path {
  margin: 4px 0 0;
  overflow: hidden;
  color: var(--muted);
  font-size: 11px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ms-summary {
  margin-top: 2px;
  color: var(--muted);
  font-size: 12px;
}

.ms-empty {
  padding: 36px 12px;
  color: var(--muted);
  font-size: 13px;
  text-align: center;
}

.ms-empty-card {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 12px;
  padding: 48px 24px;
  text-align: center;
}

.ms-empty-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 56px;
  height: 56px;
  border-radius: 50%;
  background: var(--brand-soft);
  color: #ffd700;
}

.ms-empty-icon svg {
  width: 28px;
  height: 28px;
}

.ms-empty-text {
  margin: 0;
  color: var(--muted);
  font-size: 13px;
  line-height: 1.6;
}

.ms-list {
  margin: 0;
  padding: 0;
  overflow: hidden;
  list-style: none;
  border-bottom: 1px solid var(--border);
  background: var(--row-bg);
}

.ms-row {
  position: relative;
  overflow: hidden;
  background: var(--row-bg);
}

.ms-swipe {
  position: absolute;
  top: 0;
  right: 0;
  bottom: 0;
  display: flex;
  /* 关闭时整体移出可视区，避免 transform 合成层取整导致底部漏出 1px 按钮色 */
  transition: transform 0.15s ease;
  will-change: transform;
}

.ms-swipe.dragging {
  transition: none;
}

.ms-swipe-btn {
  width: 88px;
  border: 0;
  background: var(--brand);
  color: #ffffff;
  font-size: 13px;
}

.ms-foreground {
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

.ms-foreground.dragging {
  transition: none;
}

.ms-foreground:active {
  background: var(--panel-alt);
}

.ms-foreground:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: -2px;
}

.ms-row:last-child .ms-foreground {
  border-bottom: 0;
}

.ms-icon {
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

.ms-icon.file {
  background: var(--hover);
  color: var(--muted);
}

.ms-icon svg {
  width: 22px;
  height: 22px;
}

.ms-texts {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}

.ms-name {
  overflow: hidden;
  color: var(--text);
  font-size: 15px;
  font-weight: 500;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ms-desc {
  overflow: hidden;
  color: var(--muted);
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ms-chevron {
  flex: none;
  width: 18px;
  height: 18px;
  color: var(--muted);
}

.ms-more-tip {
  display: flex;
  flex: none;
  justify-content: center;
  padding: 12px 0 16px;
  color: var(--muted);
  font-size: 12px;
}

.ms-footer {
  position: sticky;
  bottom: 0;
  z-index: 2;
  margin-top: auto;
  padding: 10px 14px calc(10px + var(--inset-bottom));
  border-top: 1px solid var(--border);
  background: var(--panel);
}

.ms-up-btn {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  width: 100%;
  padding: 10px;
  border: 0;
  border-radius: 6px;
  background: var(--brand);
  color: #ffffff;
  font-size: 14px;
}

.ms-up-btn svg {
  width: 18px;
  height: 18px;
}

/* 详情弹窗 */
.ms-detail {
  display: grid;
  grid-template-columns: 84px minmax(0, 1fr);
  gap: 8px 12px;
  margin: 4px 0 0;
  font-size: 13px;
}

.ms-detail dt {
  color: var(--muted);
}

.ms-detail dd {
  margin: 0;
  color: var(--text);
  word-break: break-all;
}
</style>
