<!--
 * 远端空间移动端列表：原生行样式，左滑露出「详情 / 分享」（更名 / 删除暂隐藏，方案待定），
 * 点目录进入、点文件预览；目录内底部固定「返回上层」。
 -->
<script setup>
import ScBreadcrumb from "@/components/ScBreadcrumb.vue";
import ScActionSheet from "@/components/ScActionSheet.vue";
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import { computed, onActivated, onDeactivated, onMounted, reactive, ref, watch } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import ScInput from "@/components/ScInput.vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import ScLoadMore from "@/components/ScLoadMore.vue";
import ScPage from "@/components/ScPage.vue";
import ScPanel from "@/components/ScPanel.vue";
import ScSwipeRow from "@/components/ScSwipeRow.vue";
import { closeOpenSwipe } from "@/composables/useSwipe";
import { remoteDownloadUrl, secretTicket } from "@/api";
import { t } from "@/i18n";
import { goTo as goPage } from "@/navigate";
import { setMobileTitle } from "@/mobileNav";
import { openFilePreview, VIEWER_PAGE_KEYS } from "@/views/common/filePreview";
import { SPACE_LABEL_KEY, useRemoteExplorer } from "@/composables/useRemoteExplorer";
import { remoteCapabilities } from "@/composables/useRemoteCapabilities";
import { useRemoteUpload } from "@/composables/useRemoteUpload";
import { useRemoteMove } from "@/composables/useRemoteMove";
import MoveTargetDialog from "@/views/common/MoveTargetDialog.vue";
import SecretPasscodeDialog from "@/views/common/SecretPasscodeDialog.vue";
import { toastError, usePageToast } from "@/composables/useToast";
import { FILE_TYPE } from "@/enums";
import { errorText, formatSize } from "@/utils/format";
import { mediaKind } from "@/utils/media";
import { fileIconName } from "@/utils/fileIcon";
import { useBackHandler } from "@/composables/useBackHandler";
import { shareFileViaSystem, shareLinkViaSystem } from "@/composables/useFileShare";
import { fileMetaCaps } from "@/composables/useFileMeta";
import FileMetaDialog from "@/views/mobile/file/FileMetaDialog.vue";
import { useFileMetaWindow } from "@/composables/useFileMetaWindow";

const SHARE_SHEET_ITEMS = [
  { key: "link", labelKey: "share.action.shareLink", hintKey: "share.hint.shareLinkDesc", icon: "link" },
  { key: "file", labelKey: "share.action.shareFile", hintKey: "share.hint.shareFileDesc", icon: "download" },
];

const props = defineProps({
  // devices / public / secret
  space: { type: String, required: true },
  secret: { type: String, default: "" },
});

const emit = defineEmits(["lock", "unauthorized"]);

const {
  stack,
  current,
  crumbs,
  canGoUp,
  canCreate,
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

const caps = remoteCapabilities(props.space);

const { uploading, onUpload } = useRemoteUpload(props.space, () => props.secret, {
  canUpload: () => !busy.value,
  onError: (message) => { error.value = message; },
  onSuccess: load,
  toast: true,
});

const {
  busy: moveBusy,
  passcodeOpen,
  moveOpen,
  dirs: moveDirs,
  targetId: moveTargetId,
  loadingDirs: moveLoadingDirs,
  requestMoveInSecret,
  onUnlocked,
  requestMove,
  confirmMove,
  closeMove,
  dirLabel: moveDirLabel,
} = useRemoteMove(props.space, () => props.secret, {
  getSelectedIds: () => [...selectedIds.value],
  onError: (message) => { error.value = message; },
  onSuccess: async () => {
    notice.value = t("files.remote.moveSuccess");
    await load();
  },
  onUnauthorized: () => emit("unauthorized"),
});

async function onSecretUnlocked(token) {
  if (await onUnlocked(token)) {
    notice.value = t("files.remote.moveToSecretSuccess");
  }
}

usePageToast({ error, notice });

const active = ref(false);
const root = ref(null);

function scrollToTop() {
  root.value?.$el?.scrollIntoView({ block: "start" });
}

// 私密空间解锁后才挂载本组件，此时页面已激活，不会再收到首次 onActivated，挂载时自行加载
let skipFirstActivate = false;
onMounted(() => {
  active.value = true;
  skipFirstActivate = true;
  load();
});

onActivated(() => {
  active.value = true;
  // 从查看器返回时文件可能已在查看器里删除，重新激活都刷新一次列表
  if (skipFirstActivate) {
    skipFirstActivate = false;
    return;
  }
  load();
});

onDeactivated(() => {
  active.value = false;
  closeOpenSwipe();
});

// 左滑操作：标签与备注各占一项，公共/设备空间另含「分享」；目录不提供分享与元数据操作。
// 四项同时出现时收窄按钮宽度，避免左滑区过宽。
// 左滑操作：详情（含标签 / 备注入口）、分享（设备 / 公共文件）、移动、移入私密。
// 标签 / 备注同时保留在详情弹层底部，避免左滑区按钮过多挤压列表行。
const SWIPE_ACTIONS = computed(() => [
  { key: "detail", label: t("common.action.details"), variant: "muted" },
  ...(caps.share ? [{ key: "share", label: t("share.action.create") }] : []),
  ...(caps.move ? [{ key: "move", label: t("files.remote.move") }] : []),
  ...(caps.moveInSecret ? [{ key: "moveSecret", label: t("files.private.moveToSecret") }] : []),
]);
const SWIPE_WIDTH = computed(() => (SWIPE_ACTIONS.value.length >= 4 ? 60 : 68));

function swipeActions(row) {
  if (row.type !== FILE_TYPE.DIR) {
    return SWIPE_ACTIONS.value;
  }
  return SWIPE_ACTIONS.value.filter((action) => action.key !== "share");
}

function onSwipeAction(row, key) {
  if (key === "detail") {
    openDetail(row);
  } else if (key === "share") {
    openShareFor(row);
  } else if (key === "move" || key === "moveSecret") {
    selectRow(row);
    if (key === "move") {
      requestMove();
    } else {
      requestMoveInSecret();
    }
  }
}

// 文件级标签与备注（移动全屏弹层，覆盖私密空间）
const { metaIds, metaName, tagsOpen, remarkOpen, openMetaWindow } = useFileMetaWindow();

function openMeta(row, mode) {
  infoRow.value = null;
  openMetaWindow([row.id], row.name, mode);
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

// 系统分享方式选择（私密空间无入口）
const shareOpen = ref(false);
const shareTarget = ref(null);
const shareBusy = ref(false);

function openShareFor(row) {
  if (props.space === "secret" || row.type === FILE_TYPE.DIR) return;
  closeOpenSwipe();
  selectRow(row);
  shareTarget.value = { id: row.id, name: row.name };
  shareOpen.value = true;
}

async function onShareChoice(key) {
  const target = shareTarget.value;
  if (!target || shareBusy.value) return;
  shareBusy.value = true;
  try {
    if (key === "link") {
      await shareLinkViaSystem(target);
    } else if (key === "file") {
      await shareFileViaSystem(target);
    }
    shareOpen.value = false;
  } catch (e) {
    toastError(errorText(e));
    shareOpen.value = false;
  } finally {
    shareBusy.value = false;
  }
}

// 暂隐藏：远端更名 / 删除方案待定，恢复时在 SWIPE_ACTIONS 与 onSwipeAction 重新挂载即可。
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

// 底部左侧数量提示，与本地同步文件页一致
const countText = computed(() => t("files.list.itemCount", { count: items.value.length }));

// 完整层级映射为路径导航项：首级显示当前空间名，其余为目录名；中间折叠由 ScBreadcrumb 负责。
// 根目录（仅一级）也显示空间名，既标识当前所处空间，也作为进入子目录后的回根锚点。
const crumbItems = computed(() => crumbs.value.map((node) => ({
  label: node.index === 0 ? t(SPACE_LABEL_KEY[props.space] ?? "common.space.root") : (node.label || node.name),
  index: node.index,
  current: node.current,
})));

function onCrumb(index) {
  closeOpenSwipe();
  goTo(index);
  scrollToTop();
}

function onSubmitSearch(event) {
  // 提交时收起软键盘，便于立即查看结果
  event?.currentTarget?.querySelector?.("input")?.blur?.();
  document.activeElement?.blur?.();
  submitSearch();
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

// 仅系统返回键消费：在子目录时回上级目录；顶栏返回按钮跳过此项，直接退上一个页面
useBackHandler(canGoUp, goUp, "navigation");

// 图片与音视频统一走 Df 下载地址，与原生播放器一致；私密空间按短票隔离缓存。
const secretTickets = new Map();

watch(
  () => props.secret,
  (value) => {
    if (!value) {
      mediaUrls.clear();
      secretTickets.clear();
    }
  },
);

async function ensureTicket(id) {
  const key = String(id);
  const cached = secretTickets.get(key);
  if (cached) return cached;
  if (!props.secret) throw new Error("私密空间未解锁");
  const reply = await secretTicket([key], props.secret);
  const ticket = reply?.tickets?.[key];
  if (!ticket) throw new Error("无法获取私密文件访问凭据");
  secretTickets.set(key, ticket);
  return ticket;
}

function mediaCacheKey(row, ticket = "") {
  return `df:${ticket}:${row.id}`;
}

async function ensureUrl(row) {
  const ticket = props.secret ? await ensureTicket(row.id) : "";
  const key = mediaCacheKey(row, ticket);
  if (mediaUrls.has(key)) {
    return mediaUrls.get(key);
  }

  const url = await remoteDownloadUrl(row.id, ticket);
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
      // 移动端文本查看器按 resId 自行取内容，这里只传定位信息（私密文件附带短票）
      const ticket = props.secret ? await ensureTicket(row.id) : "";
      openFilePreview({ kind, resId: String(row.id), name: row.name, local: false, ticket }, []);
    } else {
      const siblings = items.value.filter(
        (item) => item.type !== FILE_TYPE.DIR && mediaKind(item.name) === kind,
      );
      const rows = siblings.length ? siblings : [row];
      await Promise.all(rows.map((item) => ensureUrl(item)));
      // 同类型兄弟文件组成歌单/图集，地址直接交给移动端查看器；
      // 透传原始行字段供信息侧栏展示，path 给播放器显示原图，photoPath 保留虚拟路径。
      const entries = rows.map((item) => ({
        ...item,
        name: item.name,
        path: mediaUrls.get(mediaCacheKey(item, secretTickets.get(String(item.id)) || "")) || "",
        photoPath: item.path,
        resId: String(item.id),
        local: false,
      }));
      const current = entries[rows.findIndex((item) => item.id === row.id)] ?? entries[0];
      openFilePreview({ ...current, kind, local: false }, entries);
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
  <ScPage ref="root" layout="flush" fill>
    <template #actions>
      <template v-if="active">
        <ScButton variant="on-primary" icon v-if="space === 'secret'" :disabled="busy"
          :title="$t('files.private.lock')" :aria-label="$t('files.private.lock')" @click="$emit('lock')">
          <ScIcon name="lock" />
        </ScButton>
        <ScButton variant="on-primary" icon :disabled="loading" :title="$t('common.action.refresh')"
          :aria-label="$t('common.action.refresh')" @click="load">
          <ScIcon name="refresh" />
        </ScButton>
        <ScButton variant="on-primary" icon :disabled="busy || !canCreate" :title="$t('files.action.newFolder')"
          :aria-label="$t('files.action.newFolder')" @click="onCreate">
          <ScIcon name="add" />
        </ScButton>
        <ScButton v-if="caps.upload" variant="on-primary" icon
          :disabled="busy || uploading" :title="$t('common.action.upload')"
          :aria-label="$t('common.action.upload')" @click="onUpload(current.value.id)">
          <ScIcon name="upload" />
        </ScButton>
      </template>
    </template>

    <ScPanel surface>
      <template #header>
        <!-- 搜索入口临时隐藏：待产品确认后移除 v-if 即可恢复，相关状态与逻辑保留 -->
        <form class="mr-search" v-if="false" @submit.prevent="onSubmitSearch">
          <ScInputGroup class="mr-search__group">
            <ScInput v-model="keyword" clearable size="large" type="search"
              :placeholder="$t('files.table.searchPlaceholder')" :aria-label="$t('files.table.searchPlaceholder')"
              @keyup.esc="resetSearch">
              <template #prefix><ScIcon name="search" /></template>
            </ScInput>
            <ScButton type="primary" size="large" native-type="submit" :disabled="loading">
              {{ $t("common.action.search") }}
            </ScButton>
          </ScInputGroup>
        </form>

        <div class="path-nav sc-margin">
          <ScBreadcrumb :items="crumbItems" :aria-label="$t('common.field.path')" @select="onCrumb" />
        </div>
      </template>

      <ScList :loading="loading && items.length === 0" :empty="!loading && items.length === 0" :divided="false">
        <template #empty>
          <p>{{ key ? $t("files.table.emptyFiltered") : $t("files.list.empty") }}</p>
        </template>
        <ScSwipeRow v-for="row in items" :key="row.id" :actions="swipeActions(row)" :width="SWIPE_WIDTH"
          @action="onSwipeAction(row, $event)"
          @click="onRowClick(row)">
          <ScListItem class="mr-row" :icon-tone="row.type === FILE_TYPE.DIR ? 'folder' : 'default'">
            <template #icon>
              <ScIcon :name="fileIconName(row)" />
            </template>
            <span class="mr-name" :title="row.label || row.name">{{ row.label || row.name }}</span>
            <span class="mr-desc">{{ formatTime(row) }}</span>
          </ScListItem>
        </ScSwipeRow>
      </ScList>

      <ScLoadMore :loading="loading" :has-more="canLoadMore" :count="items.length" @load="loadMore" />

      <template #footer>
        <!-- 底部左右分布：左侧条目计数，右侧「返回上层」（根目录禁用），与本地同步文件页一致 -->
        <div class="mobile-footer">
          <span class="mr-summary">{{ countText }}</span>
          <ScButton type="primary" :disabled="!canGoUp || loading" @click="onGoUp">
            <ScIcon name="arrow_upward" />
            <span>{{ $t("common.action.up") }}</span>
          </ScButton>
        </div>
      </template>
    </ScPanel>

    <ScDialog :open="!!dialog" :title="dialog?.title || ''" @close="closeDialog">
      <p v-if="dialog.mode === 'delete'" class="dialog-text">
        {{ $t("files.remote.deleteConfirm", { count: selectedIds.length }) }}
      </p>
      <input v-else v-model="dialogValue" class="dialog-input" :placeholder="dialog.mode === 'create'
        ? $t('files.field.folderNamePlaceholder')
        : $t('files.field.newNamePlaceholder')" @keyup.enter="confirmDialog" />
      <template #actions>
        <ScButton :disabled="busy" @click="closeDialog">
          {{ $t("common.action.cancel") }}
        </ScButton>
        <ScButton type="danger" :disabled="busy" :loading="busy" :aria-busy="busy" @click="confirmDialog">
          {{ dialog.confirmText }}
        </ScButton>
      </template>
    </ScDialog>

    <ScDialog :open="!!infoRow" :title='$t("common.action.details")' @close="infoRow = null">
      <dl class="mr-info">
        <dt>{{ $t("common.field.name") }}</dt>
        <dd>{{ infoRow.name }}</dd>
        <dt>{{ $t("common.field.type") }}</dt>
        <dd>{{ infoRow.type === FILE_TYPE.DIR ? $t("common.resource.folder") : $t("common.resource.file") }}</dd>
        <dt>{{ $t("common.field.size") }}</dt>
        <dd>{{ infoRow.type === FILE_TYPE.DIR ? "—" : formatSize(infoRow.size) }}</dd>
        <dt>{{ $t("common.field.modified") }}</dt>
        <dd>{{ formatTime(infoRow) }}</dd>
        <dt>{{ $t("common.field.path") }}</dt>
        <dd>{{ infoPath }}</dd>
      </dl>
      <template #actions>
        <ScButton v-if="fileMetaCaps.tags && infoRow?.type !== FILE_TYPE.DIR"
          @click="openMeta(infoRow, 'tags')">
          {{ $t("files.meta.tagsTitle") }}
        </ScButton>
        <ScButton v-if="fileMetaCaps.remark && infoRow?.type !== FILE_TYPE.DIR"
          @click="openMeta(infoRow, 'remark')">
          {{ $t("files.meta.remarkTitle") }}
        </ScButton>
        <ScButton @click="infoRow = null">
          {{ $t("common.action.close") }}
        </ScButton>
      </template>
    </ScDialog>

    <ScDialog :open="!!unknownRow" :title='$t("files.remote.unknownTitle")' @close="unknownRow = null">
      <p class="dialog-text mr-dialog-name">{{ unknownRow.name }}</p>
      <p class="dialog-text">{{ $t("files.remote.unsupported") }}</p>
      <template #actions>
        <ScButton type="primary" @click="unknownRow = null">
          {{ $t("common.action.confirm") }}
        </ScButton>
      </template>
    </ScDialog>

    <ScActionSheet
      v-model:open="shareOpen"
      :title="$t('share.title')"
      :subtitle="shareTarget?.name || ''"
      :items="SHARE_SHEET_ITEMS"
      :busy="shareBusy"
      :busy-text="$t('share.hint.preparing')"
      @select="onShareChoice"
    />

    <MoveTargetDialog v-model:target-id="moveTargetId" :open="moveOpen" :busy="moveBusy"
      :loading="moveLoadingDirs" :dirs="moveDirs" :dir-label="moveDirLabel"
      @confirm="confirmMove" @close="closeMove" />
    <SecretPasscodeDialog v-model:open="passcodeOpen" @unlocked="onSecretUnlocked" />
    <FileMetaDialog v-model:open="tagsOpen" mode="tags" :res-ids="metaIds" :file-name="metaName" @changed="load" />
    <FileMetaDialog v-model:open="remarkOpen" mode="remark" :res-ids="metaIds" :file-name="metaName" @changed="load" />
  </ScPage>
</template>

<style scoped>
/* 底部栏：左侧计数 / 右侧返回上层，左右分布 */
.mr-summary {
  color: var(--sc-on-surface-variant);
  font-size: 12px;
}

.mr-search {
  padding: 10px 14px;
}

.mr-search__group {
  display: flex;
  width: 100%;
}

.mr-search__group :deep(.sc-input) {
  flex: 1;
}

.mr-name {
  overflow: hidden;
  color: var(--sc-on-surface);
  font-size: var(--sc-font-lg);
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.mr-desc {
  overflow: hidden;
  color: var(--sc-on-surface-variant);
  font-size: var(--sc-font-xs);
  font-variant-numeric: tabular-nums;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.mr-info {
  display: grid;
  grid-template-columns: 72px 1fr;
  gap: 8px 12px;
  margin: 0;
  font-size: 13px;
}

.mr-info dt {
  color: var(--sc-on-surface-hint);
}

.mr-info dd {
  margin: 0;
  word-break: break-all;
}

.mr-dialog-name {
  color: var(--sc-on-surface);
  font-weight: 600;
  word-break: break-all;
}
</style>
