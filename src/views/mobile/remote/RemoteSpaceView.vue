<!--
 * 远端空间移动端列表：原生行样式，左滑露出「详情 / 重命名 / 删除」，
 * 点目录进入、点文件预览；目录内底部固定「返回上层」。
 -->
<script setup>
import { computed, onActivated, onDeactivated, onMounted, reactive, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import SwipeRow from "@/components/SwipeRow.vue";
import { closeOpenSwipe } from "@/components/swipeState";
import { remoteDownloadUrl, remoteMediaUrl } from "@/api";
import { t } from "@/i18n";
import { goTo as goPage } from "@/navigate";
import { setMobileTitle } from "@/mobileNav";
import { openFilePreview, VIEWER_PAGE_KEYS } from "@/views/common/filePreview";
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
  closeOpenSwipe();
});

// 「详情 / 重命名 / 删除」三项操作，总宽 240px
const SWIPE_ACTIONS = computed(() => [
  { key: "detail", label: t("files.remote.detail"), variant: "muted" },
  { key: "rename", label: t("common.rename") },
  { key: "delete", label: t("common.delete") },
]);

function onSwipeAction(row, key) {
  if (key === "detail") {
    openDetail(row);
  } else if (key === "rename") {
    openRenameFor(row);
  } else if (key === "delete") {
    openDeleteFor(row);
  }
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
  closeOpenSwipe();
  infoRow.value = row;
}

// 重命名 / 删除复用 explorer 的选择集与确认框
function selectRow(row) {
  clearSelection();
  toggle(row);
}

function openRenameFor(row) {
  closeOpenSwipe();
  selectRow(row);
  openRename();
}

function openDeleteFor(row) {
  closeOpenSwipe();
  selectRow(row);
  openDelete();
}

function onCreate() {
  closeOpenSwipe();
  openCreate();
}

function onGoUp() {
  closeOpenSwipe();
  goUp();
  scrollToTop();
}

function onCrumb(index) {
  closeOpenSwipe();
  goTo(index);
  scrollToTop();
}

function submitSearch() {
  closeOpenSwipe();
  applySearch();
  scrollToTop();
}

function resetSearch() {
  closeOpenSwipe();
  clearSearch();
  scrollToTop();
}

// 预览地址由服务端流式返回，无需下载到本地
const mediaUrls = reactive(new Map());
const opening = ref(false);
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
      // 移动端文本查看器按 resId 自行取内容，这里只传定位信息
      openFilePreview({ kind, resId: String(row.id), name: row.name, local: false }, []);
    } else {
      const siblings = items.value.filter(
        (item) => item.type !== FILE_TYPE.DIR && mediaKind(item.name) === kind,
      );
      const rows = siblings.length ? siblings : [row];
      await Promise.all(rows.map((item) => ensureUrl(item, kind)));
      // 同类型兄弟文件组成歌单/图集，地址直接交给移动端查看器
      const entries = rows.map((item) => ({
        name: item.name,
        path: mediaUrls.get(mediaCacheKey(item, kind)) || "",
        resId: String(item.id),
        local: false,
      }));
      const current = entries[rows.findIndex((item) => item.id === row.id)] ?? entries[0];
      openFilePreview(
        { kind, path: current.path, name: current.name, resId: current.resId, local: false },
        entries,
      );
    }

    // 查看器页顶栏显示文件名，返回/切页时由导航统一清空
    setMobileTitle(row.name);
    goPage(VIEWER_PAGE_KEYS[kind]);
  } catch (e) {
    error.value = errorText(e);
  } finally {
    opening.value = false;
  }
}

function onRowClick(row) {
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
        <SwipeRow :actions="SWIPE_ACTIONS" @action="onSwipeAction(row, $event)" @click="onRowClick(row)">
          <div class="mr-foreground">
            <span class="mr-icon" :class="row.type === FILE_TYPE.DIR ? 'dir' : 'doc'" aria-hidden="true">
              <AppIcon :name="fileIconName(row)" />
            </span>

            <div class="mr-texts">
              <span class="mr-name" :title="row.name">{{ row.name }}</span>
              <span class="mr-time">{{ formatTime(row) }}</span>
            </div>

            <AppIcon class="mr-chevron" name="chevron-right" />
          </div>
        </SwipeRow>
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

.mr-foreground {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 12px 14px;
  border-bottom: 1px solid var(--border);
  background: var(--row-bg);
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
</style>
