<!--
 * 移动版「同步文件」：布局参照 Nas.Android 的 ResLocalActivity ——
 * 按本地资源台账浏览某个同步目录下已同步的文件，目录栈下钻、
 * 全屏原生列表（圆形图标 + 名称 + 描述 + 右箭头）、文件项左滑露出「详情」、
 * 底部固定「返回上层」大按钮。点击文件按类型压栈打开 views/mobile/viewer 下的独立查看器，
 * 列表页由 KeepAlive 保留目录层级。提示统一走全局 Toast。
 -->
<script setup>
import { computed, onActivated, onBeforeUnmount, onDeactivated, onMounted, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import DialogShell from "@/components/DialogShell.vue";
import SwipeRow from "@/components/SwipeRow.vue";
import { closeOpenSwipe } from "@/components/swipeState";
import { syncFileList } from "@/api";
import { showToast, usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { goBack, setMobileTitle } from "@/mobileNav";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { errorText, formatShortTime, formatSize, formatTime } from "@/utils/format";
import { fileIconName } from "@/utils/fileIcon";
import { mediaKind } from "@/utils/media";
import { activeFolder } from "@/views/common/folderFiles";
import { openFilePreview, VIEWER_PAGE_KEYS } from "@/views/common/filePreview";
import { joinLocalPath, recordAccess } from "@/views/common/openFile";
import { useBackHandler } from "@/composables/useBackHandler";

// 仅文件项可左滑，露出一个「详情」按钮（对齐 ResLocalFileAdapter：目录项不参与滑动）
const SWIPE_ACTIONS = computed(() => [{ key: "detail", label: t("files.remote.detail") }]);

const root = ref(null);
// 目录栈：根层不带 dirId，由后端解析成根记录编号；进入子目录时按记录 id 下钻。
const stack = ref([]);
const entries = ref([]);
const loading = ref(false);
const error = ref("");

// 移动端统一用全局 Toast 展示错误，不渲染内联提示
usePageToast({ error });

const active = ref(false); // 控制顶栏 Teleport 的刷新按钮
const detail = ref(null); // 左滑「详情」弹窗的条目

// 系统返回键：目录下钻时回上一级，根目录交由布局退页面（详情弹层由 DialogShell 接管）
useBackHandler(() => stack.value.length > 1, () => goToCrumb(stack.value.length - 2));

const folderName = computed(() => activeFolder.name || t("menu.syncFiles"));
const crumbs = computed(() => stack.value);
const countText = computed(() => t("files.itemCount", { count: entries.value.length }));

/** 台账里存的是虚拟路径（nas:/ 开头），预览与详情需要同步根下的真实路径。 */
function realPathOf(row) {
  return joinLocalPath(activeFolder.localPath, row?.path);
}

function entryDesc(entry) {
  if (entry.isDir) {
    return t("files.folder");
  }

  const size = formatSize(entry.size, "");
  const time = formatShortTime(entry.modifyTime, "");
  return [size, time].filter(Boolean).join(" · ") || t("files.file");
}

function rowAriaLabel(entry) {
  return `${t("common.open")} ${entry.name}`;
}

async function loadDir() {
  const folderId = activeFolder.id;
  if (!folderId) {
    entries.value = [];
    return;
  }

  const dirId = stack.value.at(-1)?.dirId ?? activeFolder.dirId ?? "1";
  loading.value = true;
  error.value = "";

  try {
    const rows = (await syncFileList(folderId, dirId)) ?? [];
    entries.value = rows.map((row) => ({
      ...row,
      isDir: Number(row.fileType) === 10,
      realPath: realPathOf(row),
    }));
  } catch (e) {
    error.value = errorText(e);
    entries.value = [];
  } finally {
    loading.value = false;
  }
}

function scrollToTop() {
  root.value?.closest(".view")?.scrollTo({ top: 0 });
}

function enter(entry) {
  stack.value = [...stack.value, { dirId: entry.id, name: entry.name }];
  closeOpenSwipe();
  scrollToTop();
  loadDir();
}

function goToCrumb(index) {
  if (index >= stack.value.length - 1) {
    return;
  }

  stack.value = stack.value.slice(0, index + 1);
  closeOpenSwipe();
  scrollToTop();
  loadDir();
}

// 底部固定「返回上层」：子目录弹出一级，根目录退回同步目录列表
// （对齐原生 selectLast：目录栈清空后 finish 回到配置页）
function goUp() {
  // 上钻一层；目录栈清空后回到同步目录列表。
  stack.value = stack.value.slice(0, -1);
  if (stack.value.length === 0) {
    if (!goBack()) {
      goTo(PAGE_KEYS.folders);
    }
    return;
  }

  closeOpenSwipe();
  scrollToTop();
  loadDir();
}

// 预览改为压栈打开独立页面（对齐原生启动独立 Activity），列表页由 KeepAlive 保留状态
function openPreview(entry) {
  const kind = mediaKind(entry.name);
  if (!kind) {
    showToast(t("files.remote.unsupported"));
    return;
  }

  // 原生图片/音频播放器会重建同目录同类列表并按当前文件定位索引，这里对齐该行为
  const siblings = ["image", "audio"].includes(kind)
    ? entries.value
      .filter((item) => !item.isDir && mediaKind(item.name) === kind)
      .map((item) => ({ path: item.realPath, name: item.name }))
    : [];
  recordAccess({
    resType: 0,
    resId: "",
    kind: 0,
    name: entry.name,
    path: entry.path,
    realPath: entry.realPath,
  });
  openFilePreview({ kind, path: entry.realPath, name: entry.name, local: true }, siblings);
  // 查看器页顶栏显示文件名，返回/切页时由导航统一清空
  setMobileTitle(entry.name);
  goTo(VIEWER_PAGE_KEYS[kind]);
}

function onRowClick(entry) {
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
  closeOpenSwipe();
  detail.value = entry;
}

function refresh() {
  loadDir();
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
  closeOpenSwipe();

  // 相册数据源没有本地台账，文件列表保持为空而不是报路径错误。
  if (!activeFolder.id || String(activeFolder.localPath ?? "").trim().startsWith("media://")) {
    stack.value = [];
    entries.value = [];
    return;
  }
  stack.value = [{ dirId: activeFolder.dirId || "1", name: activeFolder.name || folderName.value }];
  loadDir();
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
  closeOpenSwipe();
});

onBeforeUnmount(() => {
  active.value = false;
});
</script>

<template>
  <div ref="root" class="mobile-page">
    <Teleport v-if="active" to="#mobile-appbar-actions">
      <button type="button" class="appbar-btn" :aria-label="$t('common.refresh')" :disabled="loading" @click="refresh">
        <AppIcon name="refresh" />
      </button>
    </Teleport>

    <div class="ms-header">
      <div class="ms-crumbs">
        <template v-for="(crumb, index) in crumbs" :key="crumb.dirId">
          <button v-if="index < crumbs.length - 1" type="button" class="ms-crumb" @click="goToCrumb(index)">
            {{ crumb.name }}
          </button>
          <span v-else class="ms-crumb current">{{ crumb.name }}</span>
          <span v-if="index < crumbs.length - 1" class="ms-sep">/</span>
        </template>
      </div>
      <div class="ms-summary">{{ countText }}</div>
    </div>

    <p v-if="loading && entries.length === 0" class="mobile-empty">
      {{ $t("common.loading") }}
    </p>
    <div v-else-if="entries.length === 0" class="mobile-empty-card">
      <span class="mobile-empty-icon" aria-hidden="true">
        <AppIcon name="folder" />
      </span>
      <p class="mobile-empty-text">{{ $t("files.currentEmpty") }}</p>
    </div>
    <ul v-else class="mobile-list">
      <li v-for="entry in entries" :key="entry.path" class="mobile-row">
        <SwipeRow :actions="entry.isDir ? [] : SWIPE_ACTIONS" :width="88" @action="showDetail(entry)"
          @click="onRowClick(entry)">
          <div class="mobile-row-front" role="button" tabindex="0" :aria-label="rowAriaLabel(entry)"
            @keydown="onRowKeydown($event, entry)">
            <span class="cell-icon" :class="{ dir: entry.isDir }" aria-hidden="true">
              <AppIcon :name="fileIconName(entry)" />
            </span>

            <div class="cell-body">
              <span class="cell-title" :title="entry.name">{{ entry.name }}</span>
              <span class="cell-sub" :title="entryDesc(entry)">{{ entryDesc(entry) }}</span>
            </div>

            <AppIcon class="ap-arrow" name="chevron-right" />
          </div>
        </SwipeRow>
      </li>
    </ul>

    <!-- 对齐原生 foot_item_res_file：一次性列完即「没有更多数据了」 -->
    <div v-if="entries.length" class="mobile-more">
      <span v-if="loading">{{ $t("common.loading") }}</span>
      <span v-else>{{ $t("common.noMore") }}</span>
    </div>

    <!-- 对齐原生 activity_res_local 底部固定的「返回上层」大按钮 -->
    <div class="mobile-footer">
      <button type="button" class="btn btn-primary btn-block ms-up-btn" @click="goUp">
        <AppIcon name="go-up" />
        <span>{{ $t("files.remote.goUp") }}</span>
      </button>
    </div>

    <!-- 左滑「详情」：只读展示文件属性（原生另一项「删除」涉及物理删除，本工程暂不提供） -->
    <DialogShell :open="!!detail" :title="$t('files.remote.detail')" @close="detail = null">
      <dl class="ms-detail">
        <dt>{{ $t("common.name") }}</dt>
        <dd>{{ detail.name }}</dd>
        <dt>{{ $t("common.type") }}</dt>
        <dd>{{ detail.isDir ? $t("files.folder") : $t("files.file") }}</dd>
        <dt>{{ $t("files.virtualPath") }}</dt>
        <dd>{{ detail.path }}</dd>
        <dt>{{ $t("files.localPath") }}</dt>
        <dd>{{ detail.realPath }}</dd>
        <dt>{{ $t("common.size") }}</dt>
        <dd>{{ detail.isDir ? "—" : formatSize(detail.size, "0 B") }}</dd>
        <dt>{{ $t("common.modified") }}</dt>
        <dd>{{ formatTime(detail.modifyTime) }}</dd>
      </dl>
      <template #actions>
        <button type="button" class="btn" @click="detail = null">
          {{ $t("common.close") }}
        </button>
      </template>
    </DialogShell>
  </div>
</template>

<style scoped>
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

.ms-summary {
  margin-top: 2px;
  color: var(--muted);
  font-size: 12px;
}

.ms-up-btn {
  gap: 8px;
  height: 44px;
  padding: 0 12px;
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
