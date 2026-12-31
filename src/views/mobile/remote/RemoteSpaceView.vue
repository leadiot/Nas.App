<!--
 * 远端空间移动端列表：顶栏「更多」弹出菜单承载创建目录 / 上传 / 移动到 / 移入私密 / 移出私密 / 更名 / 删除 / 锁定，
 * 以及选择 / 全选 / 反选 / 退出选择（刷新常驻）；长按行进入多选态，勾选后可移动、更名（单选）或删除；
 * 左滑露出「详情 / 分享 / 改名 / 删除」（按空间能力与层级过滤）；
 * 点目录进入、点文件预览；目录内底部固定「返回上层」。
 -->
<script setup>
import ScBreadcrumb from "@/components/ScBreadcrumb.vue";
import ScActionSheet from "@/components/ScActionSheet.vue";
import ScButton from "@/components/ScButton.vue";
import ScCheckbox from "@/components/ScCheckbox.vue";
import ScDialog from "@/components/ScDialog.vue";
import { computed, onActivated, onBeforeUnmount, onDeactivated, onMounted, reactive, ref, watch } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import ScInput from "@/components/ScInput.vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import ScLoadMore from "@/components/ScLoadMore.vue";
import ScPage from "@/components/ScPage.vue";
import ScPanel from "@/components/ScPanel.vue";
import ScPopupMenu from "@/components/ScPopupMenu.vue";
import ScSwipeRow from "@/components/ScSwipeRow.vue";
import { closeOpenSwipe } from "@/composables/useSwipe";
import { remoteDownloadUrl, secretTicket } from "@/api";
import { t } from "@/i18n";
import { goTo as goPage } from "@/navigate";
import { setMobileTitle } from "@/mobileNav";
import { openFilePreview, VIEWER_PAGE_KEYS } from "@/views/common/filePreview";
import { SPACE_LABEL_KEY, useRemoteExplorer } from "@/composables/useRemoteExplorer";
import { REMOTE_SPACES, remoteCapabilities } from "@/composables/useRemoteCapabilities";
import { useRemoteUpload } from "@/composables/useRemoteUpload";
import { useRemoteMove } from "@/composables/useRemoteMove";
import RemoteMoveDialogs from "@/views/common/RemoteMoveDialogs.vue";
import RemoteUploadDialog from "@/views/common/RemoteUploadDialog.vue";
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
  allSelected,
  toggleAll,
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
  canModifyEntry,
  canModifySelection,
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

const { uploading, canUploadHere, onUpload, queue } = useRemoteUpload(props.space, () => props.secret, {
  canUpload: () => !busy.value,
  depth: () => stack.value.length,
  onError: (message) => { error.value = message; },
  onUnauthorized: () => emit("unauthorized"),
  onSuccess: load,
});

const {
  dialogs: moveDialogs,
  busy: moveBusy,
  requestMoveInSecret,
  requestMove,
  requestMoveWithinSecret,
} = useRemoteMove(props.space, () => props.secret, {
  getSelectedIds: () => [...selectedIds.value],
  onError: (message) => { error.value = message; },
  onSuccess: async (mode) => {
    notice.value = t(mode === "moveInSecret"
      ? "files.remote.moveToSecretSuccess"
      : "files.remote.moveSuccess");
    exitSelectMode();
    await load();
  },
  onUnauthorized: () => emit("unauthorized"),
});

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
  onRowTouchEnd();
  closeOpenSwipe();
  exitSelectMode();
});

onBeforeUnmount(onRowTouchEnd);

// 左滑操作：详情（含标签 / 备注入口）、分享（设备 / 公共文件）、改名、删除。
// 移动 / 移入私密统一收进顶栏「更多」菜单，由长按多选驱动，避免两套入口。
const SWIPE_ACTION = Object.freeze({
  DETAIL: "detail",
  SHARE: "share",
  RENAME: "rename",
  DELETE: "delete",
});
const SWIPE_NARROW_WIDTH = 56;
const SWIPE_WIDE_WIDTH = 68;
const SWIPE_NARROW_THRESHOLD = 4;

const SWIPE_ACTIONS = computed(() => [
  { key: SWIPE_ACTION.DETAIL, label: t("common.action.details"), variant: "muted" },
  ...(caps.share ? [{ key: SWIPE_ACTION.SHARE, label: t("share.action.create") }] : []),
  ...(caps.rename ? [{ key: SWIPE_ACTION.RENAME, label: t("common.action.rename") }] : []),
  ...(caps.delete ? [{ key: SWIPE_ACTION.DELETE, label: t("common.action.delete") }] : []),
]);
const SWIPE_WIDTH = computed(() =>
  SWIPE_ACTIONS.value.length >= SWIPE_NARROW_THRESHOLD ? SWIPE_NARROW_WIDTH : SWIPE_WIDE_WIDTH);

function swipeActions(row) {
  let actions = SWIPE_ACTIONS.value;
  if (row.type === FILE_TYPE.DIR) {
    actions = actions.filter((action) => action.key !== SWIPE_ACTION.SHARE);
  }
  // 条目级权限：层级只读目录自身不可改名 / 删除，同层文件不受限
  if (!canModifyEntry(row)) {
    actions = actions.filter((action) => action.key !== SWIPE_ACTION.RENAME
      && action.key !== SWIPE_ACTION.DELETE);
  }
  return actions;
}

function onSwipeAction(row, key) {
  if (key === SWIPE_ACTION.DETAIL) {
    openDetail(row);
  } else if (key === SWIPE_ACTION.SHARE) {
    openShareFor(row);
  } else if (key === SWIPE_ACTION.RENAME) {
    openRenameFor(row);
  } else if (key === SWIPE_ACTION.DELETE) {
    openDeleteFor(row);
  }
}

const selectMode = ref(false);

// 顶栏「更多」菜单：创建目录 / 上传 / 移动到 → 移入私密（设备、公共）或 移动到 → 移出私密（私密）/
// 改名 / 删除 / 锁定（私密），分隔线后常驻选择 / 全选 / 反选 / 退出选择；刷新常驻顶栏。
// 选择集驱动的改名（单选）/ 删除复用 explorer 的确认框与条目级写权限，成功后自动退出选择态。
// 注意 ScPopupMenu 的 divider 项只渲染 <hr> 不发 select，需与菜单项分开定义。
const MENU_ACTION = Object.freeze({
  CREATE_FOLDER: "createFolder",
  UPLOAD: "upload",
  MOVE: "move",
  MOVE_IN_SECRET: "moveInSecret",
  MOVE_WITHIN_SECRET: "moveWithinSecret",
  RENAME: "rename",
  DELETE: "delete",
  LOCK: "lock",
  SELECT: "select",
  SELECT_ALL: "selectAll",
  INVERT_SELECTION: "invertSelection",
  EXIT_SELECT: "exitSelect",
});

const menuItems = computed(() => {
  const selected = selectedIds.value.length;
  const hasItems = items.value.length > 0;
  const movable = caps.move && !busy.value && !moveBusy.value
    && selected > 0 && canModifySelection.value;
  const movableToSecret = caps.moveInSecret && props.space !== REMOTE_SPACES.SECRET
    && !busy.value && !moveBusy.value && selected > 0 && canModifySelection.value;
  const renameable = caps.rename && !busy.value && selected === 1 && canModifySelection.value;
  const deletable = caps.delete && !busy.value && selected > 0 && canModifySelection.value;
  return [
    {
      key: MENU_ACTION.CREATE_FOLDER,
      labelKey: "files.action.newFolder",
      disabled: busy.value || !canCreate.value || selectMode.value,
    },
    {
      key: MENU_ACTION.UPLOAD,
      labelKey: "common.action.upload",
      disabled: busy.value || uploading.value || !canUploadHere.value || selectMode.value,
    },
    ...(caps.move && props.space === REMOTE_SPACES.SECRET ? [{
      key: MENU_ACTION.MOVE_WITHIN_SECRET,
      labelKey: "files.remote.move",
      disabled: !movable,
    }] : []),
    ...(caps.move ? [{
      key: MENU_ACTION.MOVE,
      labelKey: props.space === REMOTE_SPACES.SECRET
        ? "files.private.moveOutSecret"
        : "files.remote.move",
      disabled: !movable,
    }] : []),
    ...(caps.moveInSecret && props.space !== REMOTE_SPACES.SECRET ? [{
      key: MENU_ACTION.MOVE_IN_SECRET,
      labelKey: "files.private.moveToSecret",
      disabled: !movableToSecret,
    }] : []),
    ...(caps.rename ? [{
      key: MENU_ACTION.RENAME,
      labelKey: "common.action.rename",
      disabled: !renameable,
    }] : []),
    ...(caps.delete ? [{
      key: MENU_ACTION.DELETE,
      labelKey: "common.action.delete",
      danger: true,
      disabled: !deletable,
    }] : []),
    ...(props.space === REMOTE_SPACES.SECRET ? [{
      key: MENU_ACTION.LOCK,
      labelKey: "files.private.lock",
      disabled: busy.value || selectMode.value,
    }] : []),
    { key: "divider-select", divider: true },
    {
      key: MENU_ACTION.SELECT,
      labelKey: "common.action.select",
      disabled: selectMode.value || busy.value || !hasItems,
    },
    {
      key: MENU_ACTION.SELECT_ALL,
      labelKey: "common.action.selectAll",
      disabled: !selectMode.value || busy.value || !hasItems || allSelected.value,
    },
    {
      key: MENU_ACTION.INVERT_SELECTION,
      labelKey: "common.action.invertSelection",
      disabled: !selectMode.value || busy.value || !hasItems,
    },
    {
      key: MENU_ACTION.EXIT_SELECT,
      labelKey: "common.action.exitSelect",
      disabled: !selectMode.value || busy.value,
    },
  ];
});

function invertSelection() {
  const chosen = new Set(selectedIds.value);
  selectedIds.value = items.value.map((row) => row.id).filter((id) => !chosen.has(id));
}

function onMenuSelect(key) {
  if (key === MENU_ACTION.CREATE_FOLDER) {
    onCreate();
  } else if (key === MENU_ACTION.UPLOAD) {
    // script 中 current 是 computed ref，须显式 .value；模板里才自动解包
    onUpload(current.value?.id);
  } else if (key === MENU_ACTION.MOVE) {
    requestMove();
  } else if (key === MENU_ACTION.MOVE_IN_SECRET) {
    requestMoveInSecret();
  } else if (key === MENU_ACTION.MOVE_WITHIN_SECRET) {
    requestMoveWithinSecret();
  } else if (key === MENU_ACTION.RENAME) {
    openRename();
  } else if (key === MENU_ACTION.DELETE) {
    openDelete();
  } else if (key === MENU_ACTION.LOCK) {
    emit("lock");
  } else if (key === MENU_ACTION.SELECT) {
    enterSelectMode();
  } else if (key === MENU_ACTION.SELECT_ALL) {
    if (selectMode.value && !allSelected.value) {
      toggleAll();
    }
  } else if (key === MENU_ACTION.INVERT_SELECTION) {
    if (selectMode.value) {
      invertSelection();
    }
  } else if (key === MENU_ACTION.EXIT_SELECT) {
    if (selectMode.value) {
      exitSelectMode();
    }
  }
}

// 长按行进入多选态：勾选多项后由顶栏「更多」菜单执行移动 / 移入私密。
const LONG_PRESS_MS = 450;
const LONG_PRESS_TOLERANCE = 8;
let longPressTimer = null;
let longPressStart = { x: 0, y: 0 };
let longPressedAt = 0;

function isSelected(row) {
  return selectedIds.value.includes(row.id);
}

function exitSelectMode() {
  selectMode.value = false;
  clearSelection();
}

function enterSelectMode(row) {
  closeOpenSwipe();
  selectMode.value = true;
  clearSelection();
  if (row) {
    toggle(row);
  }
}

function onRowTouchStart(row, event) {
  if (selectMode.value || busy.value) {
    return;
  }
  const touch = event.changedTouches?.[0];
  if (!touch) {
    return;
  }
  longPressStart = { x: touch.clientX, y: touch.clientY };
  clearTimeout(longPressTimer);
  longPressTimer = setTimeout(() => {
    longPressTimer = null;
    longPressedAt = Date.now();
    enterSelectMode(row);
  }, LONG_PRESS_MS);
}

function onRowTouchMove(event) {
  if (!longPressTimer) {
    return;
  }
  const touch = event.changedTouches?.[0];
  if (!touch) {
    return;
  }
  if (Math.abs(touch.clientX - longPressStart.x) > LONG_PRESS_TOLERANCE
    || Math.abs(touch.clientY - longPressStart.y) > LONG_PRESS_TOLERANCE) {
    clearTimeout(longPressTimer);
    longPressTimer = null;
  }
}

function onRowTouchEnd() {
  clearTimeout(longPressTimer);
  longPressTimer = null;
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

// 重命名 / 删除复用 explorer 的选择集与确认框；条目级权限由 canModifyEntry 过滤入口。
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

// 改名 / 删除确认成功后清空选择集并退出选择态；失败保留选择态便于重试
async function onConfirmDialog() {
  const mode = dialog.value?.mode;
  await confirmDialog();
  if ((mode === "rename" || mode === "delete") && !dialog.value && selectMode.value) {
    exitSelectMode();
  }
}

function onCreate() {
  closeOpenSwipe();
  openCreate();
}

function onGoUp() {
  closeOpenSwipe();
  exitSelectMode();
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
  exitSelectMode();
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

// 选择态优先于目录导航：系统返回键与顶栏返回按钮都先退出多选
useBackHandler(selectMode, exitSelectMode, "overlay");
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
  const kind = mediaKind(row.kind, row.name);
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
        (item) => item.type !== FILE_TYPE.DIR && mediaKind(item.kind, item.name) === kind,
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
  // 长按触发多选后浏览器可能补发 click，忽略一次以免立刻撤销刚勾选的行
  if (Date.now() - longPressedAt < 400) {
    return;
  }
  if (selectMode.value) {
    toggle(row);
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
  <ScPage ref="root" layout="flush" fill>
    <template #actions>
      <template v-if="active">
        <ScButton variant="on-primary" icon :disabled="loading" :title="$t('common.action.refresh')"
          :aria-label="$t('common.action.refresh')" @click="load">
          <ScIcon name="refresh" />
        </ScButton>
        <ScPopupMenu :items="menuItems" align="end" :disabled="busy"
          :aria-label="$t('common.action.more')" @select="onMenuSelect" />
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
        <ScSwipeRow v-for="row in items" :key="row.id" :actions="selectMode ? [] : swipeActions(row)"
          :width="SWIPE_WIDTH"
          @touchstart.passive="onRowTouchStart(row, $event)"
          @touchmove="onRowTouchMove"
          @touchend="onRowTouchEnd"
          @touchcancel="onRowTouchEnd"
          @action="onSwipeAction(row, $event)"
          @click="onRowClick(row)">
          <ScListItem class="mr-row" :active="selectMode && isSelected(row)"
            :icon-tone="row.type === FILE_TYPE.DIR ? 'folder' : 'default'">
            <template v-if="selectMode" #leading>
              <ScCheckbox :checked="isSelected(row)" :aria-label="row.label || row.name"
                @click.stop="toggle(row)" />
            </template>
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
          <span class="mr-summary">
            {{ selectMode ? $t("common.state.selected", { count: selectedIds.length }) : countText }}
          </span>
          <ScButton v-if="!selectMode" type="primary" :disabled="!canGoUp || loading" @click="onGoUp">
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
        : $t('files.field.newNamePlaceholder')" @keyup.enter="onConfirmDialog" />
      <template #actions>
        <ScButton :disabled="busy" @click="closeDialog">
          {{ $t("common.action.cancel") }}
        </ScButton>
        <ScButton type="danger" :disabled="busy" :loading="busy" :aria-busy="busy" @click="onConfirmDialog">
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
        <ScButton v-if="fileMetaCaps.tags && infoRow?.type !== FILE_TYPE.DIR && canModifyEntry(infoRow)"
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

    <RemoteMoveDialogs :state="moveDialogs" />
    <RemoteUploadDialog :state="queue" />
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
