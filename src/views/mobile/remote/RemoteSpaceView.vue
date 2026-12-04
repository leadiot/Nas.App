<!--
 * 远端空间移动端列表：原生行样式，左滑露出「详情 / 重命名 / 删除」，
 * 点目录进入、点文件预览；目录内底部固定「返回上层」。
 -->
<script setup>
import { computed, onActivated, onDeactivated, onMounted, reactive, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import AudioPlayerView from "@/views/desktop/viewer/AudioPlayerView.vue";
import ImageViewerView from "@/views/desktop/viewer/ImageViewerView.vue";
import TextViewerView from "@/views/desktop/viewer/TextViewerView.vue";
import VideoPlayerView from "@/views/desktop/viewer/VideoPlayerView.vue";
import { remoteDownloadUrl, remoteMediaUrl, remoteText } from "@/api";
import { useLoadMore } from "@/composables/useLoadMore";
import { useRemoteExplorer } from "@/composables/useRemoteExplorer";
import { usePageToast } from "@/composables/useToast";
import { FILE_TYPE } from "@/enums";
import { errorText, formatSize } from "@/utils/format";
import { mediaKind } from "@/utils/media";
import { fileIconName } from "@/utils/fileIcon";

const props = defineProps({
  // devices / public / secret
  space: { type: String, required: true },
  secret: { type: String, default: "" },
});

const emit = defineEmits(["lock", "unauthorized"]);

const {
  stack,
  crumbs,
  canGoUp,
  items,
  canLoadMore,
  loading,
  error,
  selectedIds,
  keyword,
  key,
  busy,
  notice,
  dialog,
  dialogValue,
  load,
  loadMore,
  enter,
  goTo,
  goUp,
  toggle,
  clearSelection,
  applySearch,
  clearSearch,
  openCreate,
  openRename,
  openDelete,
  closeDialog,
  confirmDialog,
  formatTime,
} = useRemoteExplorer({
  space: props.space,
  secret: () => props.secret,
  onUnauthorized: () => emit("unauthorized"),
  append: true,
});

usePageToast({ error, notice });

const active = ref(false);
const root = ref(null);
const sentinel = useLoadMore(loadMore, () => !loading.value && canLoadMore.value);

function scrollToTop() {
  root.value?.scrollIntoView({ block: "start" });
}

// 私密空间解锁后才挂载本组件，此时页面已激活，不会再收到首次 onActivated，挂载时自行加载
onMounted(() => {
  active.value = true;
  load();
});

onActivated(() => {
  if (active.value) {
    return;
  }
  active.value = true;
  load();
});

onDeactivated(() => {
  active.value = false;
  openRowId.value = null;
  resetSwipe();
});

// 左滑露出的菜单宽度：三个 80px 操作块
const SWIPE_WIDTH = 240;

const openRowId = ref(null);
const swipe = ref({ id: null, startX: 0, startY: 0, base: 0, dx: 0, active: false });
let swipedAt = 0;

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

// 详情
const infoRow = ref(null);

const infoPath = computed(() => {
  if (!infoRow.value) {
    return "";
  }

  const prefix = stack.value.slice(1).map((node) => node.name);
  return `/${[...prefix, infoRow.value.name].join("/")}`;
});

function openDetail(row) {
  openRowId.value = null;
  infoRow.value = row;
}

// 重命名 / 删除复用 explorer 的选择集与确认框
function selectRow(row) {
  clearSelection();
  toggle(row);
}

function openRenameFor(row) {
  openRowId.value = null;
  selectRow(row);
  openRename();
}

function openDeleteFor(row) {
  openRowId.value = null;
  selectRow(row);
  openDelete();
}

function onCreate() {
  openRowId.value = null;
  openCreate();
}

function onGoUp() {
  openRowId.value = null;
  goUp();
  scrollToTop();
}

function onCrumb(index) {
  openRowId.value = null;
  goTo(index);
  scrollToTop();
}

function submitSearch() {
  openRowId.value = null;
  applySearch();
  scrollToTop();
}

function resetSearch() {
  openRowId.value = null;
  clearSearch();
  scrollToTop();
}

// 预览地址由服务端流式返回，无需下载到本地
const mediaUrls = reactive(new Map());
const opening = ref(false);
const viewer = ref(null);
const textContent = ref("");
const textName = ref("");
const textLoading = ref(false);
const unknownRow = ref(null);

// Vf 只用于图片预览；音视频用 Df 下载地址，与原生播放器一致。
function mediaCacheKey(row, kind) {
  return `${kind === "image" ? "vf" : "df"}:${row.id}`;
}

async function ensureUrl(row, kind) {
  const key = mediaCacheKey(row, kind);
  if (mediaUrls.has(key)) {
    return mediaUrls.get(key);
  }

  const url = kind === "image"
    ? await remoteMediaUrl(row.id)
    : await remoteDownloadUrl(row.id);
  mediaUrls.set(key, url);
  return url;
}

const viewerImages = computed(() => {
  if (viewer.value?.kind !== "image") {
    return [];
  }

  return viewer.value.rows.map((row) => ({
    name: row.name,
    url: mediaUrls.get(mediaCacheKey(row, "image")) || "",
  }));
});

const viewerAudios = computed(() => {
  if (viewer.value?.kind !== "audio") {
    return [];
  }

  return viewer.value.rows.map((row) => ({
    name: row.name,
    path: mediaUrls.get(mediaCacheKey(row, "download")) || "",
  }));
});

const viewerRow = computed(() => viewer.value?.rows[viewer.value?.index] ?? null);

const viewerSrc = computed(() => {
  const row = viewerRow.value;
  if (!row) {
    return "";
  }
  const kind = viewer.value?.kind === "image" ? "image" : "download";
  return mediaUrls.get(mediaCacheKey(row, kind)) || "";
});

async function openPreview(row) {
  const kind = mediaKind(row.name);
  if (!kind) {
    unknownRow.value = row;
    return;
  }
  if (opening.value) {
    return;
  }

  opening.value = true;
  error.value = "";

  try {
    if (kind === "text") {
      // 文本不走媒体地址，直接取回内容交给文本查看器
      textLoading.value = true;
      textContent.value = "";
      textName.value = row.name;
      viewer.value = { kind, rows: [row], index: 0 };
      textContent.value = await remoteText(row.id);
      return;
    }

    const siblings = items.value.filter(
      (item) => item.type !== FILE_TYPE.DIR && mediaKind(item.name) === kind,
    );
    const rows = siblings.length ? siblings : [row];
    await Promise.all(rows.map((row) => ensureUrl(row, kind)));
    const index = Math.max(0, rows.findIndex((item) => item.id === row.id));
    viewer.value = { kind, rows, index };
  } catch (e) {
    error.value = errorText(e);
    viewer.value = null;
  } finally {
    textLoading.value = false;
    opening.value = false;
  }
}

function closeViewer() {
  viewer.value = null;
  textContent.value = "";
  textName.value = "";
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

  if (row.type === FILE_TYPE.DIR) {
    enter(row);
    scrollToTop();
    return;
  }

  openPreview(row);
}
</script>

<template>
  <div ref="root" class="mr">
    <Teleport v-if="active" to="#mobile-appbar-actions">
      <button
        type="button"
        class="appbar-add"
        :disabled="busy"
        :title="$t('files.newFolder')"
        :aria-label="$t('files.newFolder')"
        @click="onCreate"
      >
        <AppIcon name="plus" />
      </button>
      <button
        v-if="space === 'secret'"
        type="button"
        class="appbar-add"
        :disabled="busy"
        :title="$t('files.private.lock')"
        :aria-label="$t('files.private.lock')"
        @click="$emit('lock')"
      >
        <AppIcon name="lock" />
      </button>
    </Teleport>

    <div class="mr-search">
      <input
        v-model="keyword"
        class="input"
        type="search"
        :placeholder="$t('files.table.searchPlaceholder')"
        @keyup.enter="submitSearch"
        @keyup.esc="resetSearch"
      />
      <button type="button" class="btn" :disabled="loading" @click="submitSearch">
        {{ $t("common.search") }}
      </button>
    </div>

    <nav v-if="stack.length > 1" class="crumbs mr-crumbs" :aria-label="$t('common.path')">
      <template v-for="(node, index) in crumbs" :key="node.gap ? 'gap' : node.id || 'root'">
        <span v-if="index > 0" class="crumb-sep">/</span>
        <span v-if="node.gap" class="crumb-sep">…</span>
        <button v-else type="button" class="crumb" :class="{ current: node.current }" @click="onCrumb(node.index)">
          {{ node.index === 0 ? $t("files.rootDir") : node.name }}
        </button>
      </template>
    </nav>

    <p v-if="loading && items.length === 0" class="mr-empty">{{ $t("common.loading") }}</p>
    <p v-else-if="items.length === 0" class="mr-empty">
      {{ key ? $t("files.table.emptyFiltered") : $t("files.currentEmpty") }}
    </p>
    <ul v-else class="mr-list">
      <li v-for="row in items" :key="row.id" class="mr-row">
        <div
          class="mr-swipe"
          :class="{ dragging: swipe.active && swipe.id === row.id }"
          :style="{ transform: `translateX(${SWIPE_WIDTH + rowOffset(row)}px)` }"
          :aria-hidden="rowOffset(row) === 0"
        >
          <button
            type="button"
            class="mr-swipe-btn mr-detail"
            :tabindex="rowOffset(row) === 0 ? -1 : 0"
            @click.stop="openDetail(row)"
          >
            {{ $t("files.remote.detail") }}
          </button>
          <button
            type="button"
            class="mr-swipe-btn mr-rename"
            :tabindex="rowOffset(row) === 0 ? -1 : 0"
            @click.stop="openRenameFor(row)"
          >
            {{ $t("common.rename") }}
          </button>
          <button
            type="button"
            class="mr-swipe-btn mr-delete"
            :tabindex="rowOffset(row) === 0 ? -1 : 0"
            @click.stop="openDeleteFor(row)"
          >
            {{ $t("common.delete") }}
          </button>
        </div>

        <div
          class="mr-foreground"
          :class="{ dragging: swipe.active && swipe.id === row.id }"
          :style="{ transform: `translateX(${rowOffset(row)}px)` }"
          @touchstart.passive="onTouchStart($event, row)"
          @touchmove="onTouchMove($event, row)"
          @touchend="onTouchEnd($event, row)"
          @touchcancel="onTouchEnd($event, row)"
          @click="onRowClick(row)"
        >
          <span class="mr-icon" :class="row.type === FILE_TYPE.DIR ? 'dir' : 'doc'" aria-hidden="true">
            <AppIcon :name="fileIconName(row)" />
          </span>

          <div class="mr-texts">
            <span class="mr-name" :title="row.name">{{ row.name }}</span>
            <span class="mr-time">{{ formatTime(row) }}</span>
          </div>

          <AppIcon class="mr-chevron" name="chevron-right" />
        </div>
      </li>
    </ul>

    <div ref="sentinel" class="mr-more">
      <span v-if="items.length && loading">{{ $t("common.loading") }}</span>
      <span v-else-if="items.length && !canLoadMore">{{ $t("common.noMore") }}</span>
    </div>

    <div v-if="canGoUp" class="mr-up">
      <button type="button" class="btn" :disabled="loading" @click="onGoUp">
        {{ $t("files.remote.goUp") }}
      </button>
    </div>

    <div v-if="dialog" class="dialog-mask" @click.self="closeDialog">
      <div class="dialog">
        <h3 class="dialog-title">{{ dialog.title }}</h3>
        <p v-if="dialog.mode === 'delete'" class="dialog-text">
          {{ $t("files.remote.deleteConfirm", { count: selectedIds.length }) }}
        </p>
        <input
          v-else
          v-model="dialogValue"
          class="dialog-input"
          :placeholder="dialog.mode === 'create'
            ? $t('files.folderNamePlaceholder')
            : $t('files.newNamePlaceholder')"
          @keyup.enter="confirmDialog"
        />
        <div class="dialog-actions">
          <button type="button" class="btn" :disabled="busy" @click="closeDialog">
            {{ $t("common.cancel") }}
          </button>
          <button type="button" class="btn btn-danger" :disabled="busy" @click="confirmDialog">
            {{ dialog.confirmText }}
          </button>
        </div>
      </div>
    </div>

    <div v-if="infoRow" class="dialog-mask" @click.self="infoRow = null">
      <div class="dialog">
        <h3 class="dialog-title">{{ $t("files.remote.detail") }}</h3>
        <dl class="mr-info">
          <dt>{{ $t("common.name") }}</dt>
          <dd>{{ infoRow.name }}</dd>
          <dt>{{ $t("common.type") }}</dt>
          <dd>{{ infoRow.type === FILE_TYPE.DIR ? $t("files.folder") : $t("files.file") }}</dd>
          <dt>{{ $t("common.size") }}</dt>
          <dd>{{ infoRow.type === FILE_TYPE.DIR ? "—" : formatSize(infoRow.size) }}</dd>
          <dt>{{ $t("common.modified") }}</dt>
          <dd>{{ formatTime(infoRow) }}</dd>
          <dt>{{ $t("common.path") }}</dt>
          <dd>{{ infoPath }}</dd>
        </dl>
        <div class="dialog-actions">
          <button type="button" class="btn" @click="infoRow = null">
            {{ $t("common.close") }}
          </button>
        </div>
      </div>
    </div>

    <div v-if="unknownRow" class="dialog-mask" @click.self="unknownRow = null">
      <div class="dialog">
        <h3 class="dialog-title">{{ $t("files.remote.unknownTitle") }}</h3>
        <p class="dialog-text mr-dialog-name">{{ unknownRow.name }}</p>
        <p class="dialog-text">{{ $t("files.remote.unsupported") }}</p>
        <div class="dialog-actions">
          <button type="button" class="btn btn-primary" @click="unknownRow = null">
            {{ $t("common.confirm") }}
          </button>
        </div>
      </div>
    </div>

    <div v-if="viewer" class="mr-viewer" @click.self="closeViewer">
      <div v-if="viewer.kind !== 'image' && viewer.kind !== 'video' && viewer.kind !== 'audio'" class="mr-viewer-head">
        <span class="mr-viewer-name" :title="viewerRow?.name">
          {{ viewer.kind === "text" ? "" : viewerRow?.name }}
        </span>
        <button type="button" class="mr-viewer-close" :aria-label="$t('common.close')" @click="closeViewer">
          <AppIcon name="close" />
        </button>
      </div>

      <div class="mr-viewer-body">
        <ImageViewerView
          v-if="viewer.kind === 'image'"
          class="mr-player"
          :images="viewerImages"
          :default-index="viewer.index"
          @close="closeViewer"
        />
        <div v-else-if="viewer.kind === 'text'" class="mr-player mr-text-stage">
          <p v-if="textLoading" class="mr-viewer-loading">{{ $t("common.loading") }}</p>
          <TextViewerView v-else :text="textContent" :name="textName" />
        </div>
        <AudioPlayerView
          v-else-if="viewer.kind === 'audio'"
          class="mr-player"
          :src="viewerSrc"
          :name="viewerRow?.name"
          :tracks="viewerAudios"
          :default-index="viewer.index"
          @close="closeViewer"
        />
        <VideoPlayerView v-else class="mr-player" :src="viewerSrc" :name="viewerRow?.name" @close="closeViewer" />
      </div>
    </div>
  </div>
</template>

<style scoped>
.mr {
  display: flex;
  flex-direction: column;
  gap: 10px;
  min-height: 100%;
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

.mr-search {
  display: flex;
  flex: none;
  gap: 8px;
  /* 页面无四周边衬，工具区自行保留水平留白 */
  padding: 12px 14px 0;
}

.mr-search .input {
  flex: 1;
  min-width: 0;
}

.mr-crumbs {
  flex: none;
  flex-wrap: nowrap;
  overflow-x: auto;
  padding: 0 14px;
}

.mr-crumbs::-webkit-scrollbar {
  height: 0;
}

.mr-crumbs .crumb {
  flex: none;
}

.mr-empty {
  padding: 36px 12px;
  font-size: 13px;
  color: var(--muted);
  text-align: center;
}

.mr-list {
  margin: 0;
  padding: 0;
  overflow: hidden;
  list-style: none;
  border-bottom: 1px solid var(--border);
  background: var(--row-bg);
}

.mr-row {
  position: relative;
  overflow: hidden;
  background: var(--row-bg);
  /* 长列表由浏览器跳过屏幕外行的布局与绘制，配合 useTable 的页数上限使用 */
  content-visibility: auto;
  contain-intrinsic-size: auto 64px;
}

.mr-swipe {
  position: absolute;
  top: 0;
  right: 0;
  bottom: 0;
  display: flex;
  /* 关闭时整体移出可视区，避免 transform 合成层取整导致底部漏出 1px 按钮色 */
  transition: transform 0.15s ease;
  will-change: transform;
}

.mr-swipe.dragging {
  transition: none;
}

.mr-swipe-btn {
  width: 80px;
  border: 0;
  color: #ffffff;
  font-size: 14px;
}

.mr-detail {
  background: #525252;
}

.mr-rename {
  background: var(--brand);
}

.mr-delete {
  background: var(--danger);
}

.mr-foreground {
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

.mr-foreground.dragging {
  transition: none;
}

.mr-foreground:active {
  background: var(--panel-alt);
}

.mr-row:last-child .mr-foreground {
  border-bottom: 0;
}

.mr-icon {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  border-radius: 50%;
}

.mr-icon svg {
  width: 22px;
  height: 22px;
}

.mr-icon.dir {
  background: var(--brand-soft);
  color: #ffd700;
}

.mr-icon.doc {
  background: var(--brand-soft);
  color: var(--accent);
}

.mr-texts {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.mr-name {
  overflow: hidden;
  color: var(--text);
  font-size: 15px;
  font-weight: 500;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.mr-time {
  overflow: hidden;
  color: var(--muted);
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.mr-chevron {
  flex: none;
  width: 18px;
  height: 18px;
  color: var(--muted);
}

.mr-more {
  display: flex;
  flex: none;
  justify-content: center;
  padding: 12px 0 16px;
  color: var(--muted);
  font-size: 12px;
}

.mr-up {
  position: sticky;
  bottom: 0;
  z-index: 2;
  display: flex;
  margin-top: auto;
  padding: 8px 14px 12px;
  background: var(--row-bg);
}

.mr-up .btn {
  flex: 1;
  justify-content: center;
}

.mr-info {
  display: grid;
  grid-template-columns: 72px 1fr;
  gap: 8px 12px;
  margin: 0;
  font-size: 13px;
}

.mr-info dt {
  color: var(--muted);
}

.mr-info dd {
  margin: 0;
  word-break: break-all;
}

.mr-dialog-name {
  color: var(--text);
  font-weight: 600;
  word-break: break-all;
}

.mr-viewer {
  position: fixed;
  inset: 0;
  z-index: 60;
  display: flex;
  flex-direction: column;
  padding: var(--inset-top) 0 var(--inset-bottom);
  background: #171a20;
}

.mr-viewer-head {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  padding: 8px 8px 4px 16px;
}

.mr-viewer-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  color: #ffffff;
  font-size: 14px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.mr-viewer-close {
  display: inline-flex;
  flex: none;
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

.mr-viewer-close:active {
  background: rgba(255, 255, 255, 0.16);
}

.mr-viewer-close svg {
  width: 20px;
  height: 20px;
}

.mr-viewer-body {
  display: flex;
  flex: 1;
  min-height: 0;
  padding: 0 8px 8px;
}

.mr-player {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
}

.mr-player :deep(.player-head) {
  flex-wrap: nowrap;
  overflow-x: auto;
}

.mr-player :deep(.player-actions) {
  flex-wrap: nowrap;
}

.mr-text-stage {
  overflow: hidden;
  border-radius: 8px;
  background: var(--panel);
}

.mr-viewer-loading {
  display: flex;
  flex: 1;
  align-items: center;
  justify-content: center;
  color: var(--muted);
  font-size: 13px;
}
</style>
