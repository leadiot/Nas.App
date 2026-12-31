<!-- 移动端相册：首页快捷入口进入，ScTabs + 3 列网格 + ScLoadMore + 长按动作表。 -->
<script setup>
import ScActionSheet from "@/components/ScActionSheet.vue";
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScInput from "@/components/ScInput.vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
import ScLoadMore from "@/components/ScLoadMore.vue";
import ScPage from "@/components/ScPage.vue";
import ScPanel from "@/components/ScPanel.vue";
import ScPopupMenu from "@/components/ScPopupMenu.vue";
import ScTabs from "@/components/ScTabs.vue";
import ScThumbnail from "@/components/ScThumbnail.vue";
import { computed, onActivated, onDeactivated, onMounted, reactive, ref, watch } from "vue";
import { photoGroups } from "@/api";
import {
  fileMetaCaps,
  createTag,
  deleteTag,
  loadFileRemark,
  loadFileTags,
  renameTag,
} from "@/composables/useFileMeta";
import { useFileMetaWindow } from "@/composables/useFileMetaWindow";
import {
  PHOTO_TABS,
  photoIntent,
  requestLocationFilter,
  requestPersonGroup,
  usePhotoLibrary,
} from "@/composables/usePhotoLibrary";
import {
  photoName,
  photoParseStatus,
  usePhotoActions,
} from "@/composables/usePhotoActions";
import { shareFileViaSystem, shareLinkViaSystem } from "@/composables/useFileShare";
import { useBackHandler } from "@/composables/useBackHandler";
import { toastError, toastSuccess } from "@/composables/useToast";
import { t } from "@/i18n";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { openFilePreview } from "@/views/common/filePreview";
import FileMetaDialog from "@/views/mobile/file/FileMetaDialog.vue";
import { errorText } from "@/utils/format";
import PhotoFilterDialog from "./PhotoFilterDialog.vue";
import PhotoGrid from "./PhotoGrid.vue";
import PhotoInfoDialog from "@/views/common/PhotoInfoDialog.vue";

const lib = usePhotoLibrary();
const actions = usePhotoActions();
const state = lib.state;

// 返回协同：分组上移只归系统返回键（navigation），选择模式归顶栏返回与系统返回（overlay）。
// 选择模式后注册位于栈顶，先退选择再退分组；各弹层打开时自动排在最上层先关闭。
useBackHandler(() => lib.inGroup.value, () => lib.backToGroups(), "navigation");
useBackHandler(() => state.selectMode, () => lib.toggleSelectMode(false), "overlay");

const keyword = ref("");
const badges = reactive({});
const albums = ref([]);
const dialog = ref(null);
const form = reactive({ id: "", namec: "" });
const sheet = ref(null);
const sheetItem = ref(null);
const { metaIds: metaTarget, tagsOpen, remarkOpen, openMetaWindow } = useFileMetaWindow();
const infoItem = ref(null);
const infoOpen = ref(false);
const filterOpen = ref(false);
const shareBusy = ref(false);
const active = ref(false);
const pickerReturn = ref(false);
/** 「更多」暂隐藏，直接显示「备注」；后续扩展批量动作时置 true 即可恢复。 */
const SHOW_BATCH_MORE = false;
let searchTimer = null;
let handledIntent = photoIntent.token;

const tabItems = computed(() => PHOTO_TABS.map((item) => ({ key: item.key, labelKey: item.labelKey })));
const selectedCount = computed(() => state.selected.size);
const inAlbum = computed(() => state.tab === "album" && lib.inGroup.value);
const activeGroupLabel = computed(() => (lib.inGroup.value ? lib.groupFallback(state.activeGroup) : ""));
const canShowFilter = computed(() => state.tab === "all" && !lib.inGroup.value);
const showingGroups = computed(() => lib.showingGroups.value);
const canSelect = computed(() => lib.canSelect.value);
const isAllSelected = computed(() => selectedCount.value > 0 && selectedCount.value >= state.photos.length);
const pageTitle = computed(() =>
  lib.inGroup.value ? `${t("photo.library.title")} / ${activeGroupLabel.value}` : t("photo.library.title"),
);
const searchPlaceholder = computed(() =>
  showingGroups.value ? t("photo.action.searchGroup") : t("photo.action.search"),
);
/** 选择态「更多」只收纳低频与条件项，保证动作行固定 4 格不跳动。 */
const batchMoreItems = computed(() => {
  const items = [];
  if (fileMetaCaps.remark && selectedCount.value === 1) {
    items.push({ key: "remark", labelKey: "photo.action.remark" });
  }
  if (inAlbum.value) {
    items.push({ key: "removeAlbum", labelKey: "photo.action.removeAlbum" });
  }
  if (lib.inGroup.value) {
    items.push({ key: "backGroup", labelKey: "photo.group.back" });
  }
  return items;
});
const canManageGroups = computed(() =>
  state.tab === "album" || state.tab === "tag" || (state.tab === "faceGroup" && !lib.inGroup.value),
);

const moreItems = computed(() => {
  const items = [
    { key: "refresh", labelKey: "photo.action.refresh" },
  ];
  if (canSelect.value) {
    items.push({ key: "select", labelKey: "photo.action.select" });
  }
  if (canShowFilter.value) {
    items.push({ key: "filter", labelKey: "photo.action.filter" });
  }
  if (state.tab === "album" && !lib.inGroup.value) {
    items.push({ key: "createAlbum", labelKey: "photo.group.newAlbum" });
  }
  if (state.tab === "tag" && !lib.inGroup.value && fileMetaCaps.tags) {
    items.push({ key: "createTag", labelKey: "photo.group.newTag" });
  }
  return items;
});

const photoActions = computed(() => {
  const items = [
    { key: "info", labelKey: "photo.action.info" },
    { key: "addAlbum", labelKey: "photo.action.addAlbum" },
  ];
  if (inAlbum.value) {
    items.push({ key: "removeAlbum", labelKey: "photo.action.removeAlbum" });
  }
  if (fileMetaCaps.tags) {
    items.push({ key: "tags", labelKey: "photo.action.tags" });
  }
  if (fileMetaCaps.remark) {
    items.push({ key: "remark", labelKey: "photo.action.remark" });
  }
  items.push(
    { key: "share", labelKey: "photo.action.share" },
    { key: "wallpaper", labelKey: "photo.action.wallpaper" },
    { key: "delete", labelKey: "photo.action.delete" },
  );
  return items;
});

const shareItems = [
  { key: "link", labelKey: "share.action.shareLink", hintKey: "share.hint.shareLinkDesc", icon: "link" },
  { key: "file", labelKey: "share.action.shareFile", hintKey: "share.hint.shareFileDesc", icon: "download" },
];
const albumPickerItems = computed(() => [
  ...albums.value.map((album) => ({ key: String(album.id), label: album.namec || album.name || "" })),
  { key: "__new__", labelKey: "photo.group.newAlbum" },
]);

function groupIcon() {
  return (
    { date: "calendar_month", location: "location_on", tag: "label", album: "image", faceGroup: "group" }[state.tab] ?? "image"
  );
}

function groupDisplay(row) {
  return lib.groupLabel(row) || t("photo.group.unnamedFace", { id: row.id });
}

function applyKeyword(value) {
  if (showingGroups.value) {
    lib.setGroupKeyword(value);
  } else {
    lib.setKeyword(value);
  }
}

function onKeywordInput() {
  clearTimeout(searchTimer);
  searchTimer = setTimeout(() => applyKeyword(keyword.value), 300);
}

function submitSearch(event) {
  clearTimeout(searchTimer);
  // 提交时收起软键盘，便于立即查看结果
  event?.currentTarget?.querySelector?.("input")?.blur?.();
  document.activeElement?.blur?.();
  applyKeyword(keyword.value);
}

function onClearSearch() {
  clearTimeout(searchTimer);
  applyKeyword("");
}

function onSelectTab(key) {
  lib.setTab(key);
}

function openViewer(item, index) {
  // 查看器始终使用 Df 原图，网格才走 Vt 缩略图
  const entries = state.photos.map((photo) => ({
    ...photo,
    kind: "image",
    path: lib.fallbackUrl(String(photo.resId)),
    photoPath: photo.path,
    name: photoName(photo),
    resId: String(photo.resId),
    local: false,
  }));
  openFilePreview(entries[index] ?? { ...item, kind: "image", photoPath: item.path, resId: String(item.resId), local: false }, entries);
  goTo(PAGE_KEYS.imageViewer);
}

/** 对当前页限量拉取标签/备注角标，服务端未就绪时自动跳过。 */
async function loadBadges() {
  const ids = state.photos.map((item) => String(item.resId)).filter(Boolean);
  if (!ids.length || (!fileMetaCaps.tags && !fileMetaCaps.remark)) {
    Object.keys(badges).forEach((key) => delete badges[key]);
    return;
  }
  const result = {};
  let cursor = 0;
  await Promise.all(
    Array.from({ length: Math.min(6, ids.length) }, async () => {
      while (cursor < ids.length) {
        const id = ids[cursor++];
        const entry = (result[id] ??= {});
        if (fileMetaCaps.tags) {
          const list = await loadFileTags(id).catch(() => []);
          entry.tagged = Array.isArray(list) && list.length > 0;
        }
        if (fileMetaCaps.remark) {
          const remark = await loadFileRemark(id).catch(() => "");
          entry.remark = Boolean(remark);
        }
      }
    }),
  );
  Object.keys(badges).forEach((key) => delete badges[key]);
  Object.assign(badges, result);
}

watch(() => state.photos, loadBadges, { deep: false });

async function loadAlbums() {
  try {
    const result = await photoGroups("album", 1, 100);
    albums.value = result.items ?? [];
  } catch (e) {
    toastError(errorText(e));
  }
}

function openNameDialog(mode, row = null) {
  pickerReturn.value = mode === "createAlbum" && sheet.value === "pickAlbum";
  form.id = row ? String(row.id) : "";
  form.namec = row ? groupDisplay(row) : "";
  sheet.value = null;
  dialog.value = mode;
}

function openDeleteDialog(mode, row) {
  form.id = String(row.id);
  form.namec = groupDisplay(row);
  dialog.value = mode;
}

async function saveName() {
  const name = form.namec.trim();
  if (!name) {
    toastError(t("photo.group.albumName"));
    return;
  }
  let ok = false;
  if (dialog.value === "createAlbum") {
    ok = await actions.createAlbum(name);
  } else if (dialog.value === "createTag") {
    ok = await createTag(name).then(() => true).catch((e) => { toastError(errorText(e)); return false; });
    if (ok) toastSuccess(t("photo.notice.tagCreated"));
  } else if (dialog.value === "renameAlbum") {
    ok = await actions.renameAlbum(form.id, name);
  } else if (dialog.value === "renameTag") {
    ok = await renameTag(form.id, name).then(() => true).catch((e) => { toastError(errorText(e)); return false; });
    if (ok) toastSuccess(t("photo.notice.tagRenamed"));
  } else if (dialog.value === "renameFace") {
    ok = await actions.renameFaceGroup(form.id, name);
  }
  if (ok) {
    dialog.value = null;
    if (pickerReturn.value) {
      pickerReturn.value = false;
      await openAlbumPicker(metaTarget.value);
    } else {
      lib.refresh();
    }
  }
}

async function confirmDelete() {
  let ok = false;
  if (dialog.value === "deleteAlbum") {
    ok = await actions.deleteAlbum(form.id);
  } else if (dialog.value === "deleteTag") {
    ok = await deleteTag([form.id]).then(() => true).catch((e) => { toastError(errorText(e)); return false; });
    if (ok) toastSuccess(t("photo.notice.tagDeleted"));
  }
  if (ok) {
    dialog.value = null;
    lib.backToGroups();
  }
}

async function confirmRemoveAlbum() {
  const ok = await actions.removeFromAlbum(String(state.activeGroup?.id ?? ""), metaTarget.value);
  if (ok) {
    dialog.value = null;
    lib.hideLocal(metaTarget.value);
  }
}

async function confirmDeletePhotos() {
  const ok = await actions.deletePhotos(metaTarget.value);
  if (ok) {
    dialog.value = null;
    lib.hideLocal(metaTarget.value);
  }
}

async function openAlbumPicker(ids) {
  await loadAlbums();
  metaTarget.value = [...new Set(ids.map(String).filter(Boolean))];
  sheet.value = "pickAlbum";
}

function onMore(key) {
  if (key === "refresh") {
    lib.refresh();
  } else if (key === "select") {
    lib.toggleSelectMode(true);
  } else if (key === "filter") {
    filterOpen.value = true;
  } else if (key === "createAlbum") {
    openNameDialog("createAlbum");
  } else if (key === "createTag") {
    openNameDialog("createTag");
  }
}

function onLongPress(item) {
  sheetItem.value = item;
  sheet.value = "photo";
}

function openMeta(ids, mode) {
  openMetaWindow(ids, "", mode);
}

function openInfo(item) {
  infoItem.value = item;
  infoOpen.value = true;
}

async function onPhotoAction(key) {
  const item = sheetItem.value;
  if (!item) return;
  sheet.value = null;
  const ids = [String(item.resId)];
  if (key === "info") {
    openInfo(item);
  } else if (key === "tags" || key === "remark") {
    openMeta(ids, key);
  } else if (key === "addAlbum") {
    await openAlbumPicker(ids);
  } else if (key === "removeAlbum") {
    metaTarget.value = ids;
    dialog.value = "removeAlbum";
  } else if (key === "share") {
    metaTarget.value = ids;
    sheet.value = "share";
  } else if (key === "wallpaper") {
    actions.applyWallpaper(item.resId, photoName(item));
  } else if (key === "delete") {
    metaTarget.value = ids;
    dialog.value = "deletePhotos";
  }
}

async function onShareChoice(key) {
  if (shareBusy.value || !metaTarget.value.length) return;
  shareBusy.value = true;
  try {
    const target = { id: metaTarget.value[0], name: photoName(sheetItem.value) };
    if (key === "link") {
      await shareLinkViaSystem(target);
    } else {
      await shareFileViaSystem(target);
    }
    sheet.value = null;
  } catch (e) {
    toastError(errorText(e));
  } finally {
    shareBusy.value = false;
  }
}

async function chooseAlbum(key) {
  if (key === "__new__") {
    openNameDialog("createAlbum");
    return;
  }
  const album = albums.value.find((item) => String(item.id) === String(key));
  if (!album) return;
  const ok = await actions.addToAlbum(album.id, metaTarget.value, album.namec || album.name || "");
  if (ok) {
    sheet.value = null;
    lib.toggleSelectMode(false);
  }
}

function toggleSelectAll() {
  if (isAllSelected.value) {
    lib.clearSelect();
  } else {
    lib.selectAll();
  }
}

function onBatchAction(type) {
  const ids = lib.selectedIds.value;
  if (!ids.length) return;
  if (type === "addAlbum") {
    openAlbumPicker(ids);
  } else if (type === "tags" || type === "remark") {
    openMeta(ids, type);
  } else if (type === "removeAlbum") {
    metaTarget.value = ids;
    dialog.value = "removeAlbum";
  } else if (type === "delete") {
    metaTarget.value = ids;
    dialog.value = "deletePhotos";
  } else if (type === "more") {
    sheet.value = "batchMore";
  }
}

function onBatchMore(key) {
  sheet.value = null;
  if (key === "backGroup") {
    lib.backToGroups();
  } else if (key === "remark") {
    openMeta(lib.selectedIds.value, "remark");
  } else if (key === "removeAlbum") {
    metaTarget.value = lib.selectedIds.value;
    dialog.value = "removeAlbum";
  }
}

function viewLocation(payload) {
  infoOpen.value = false;
  requestLocationFilter(payload?.location, payload?.locationId);
  applyIntent();
}

function viewPerson() {
  infoOpen.value = false;
  requestPersonGroup();
  applyIntent();
}

function applyIntent() {
  if (handledIntent === photoIntent.token) return;
  handledIntent = photoIntent.token;
  if (photoIntent.person) {
    lib.setTab("faceGroup");
  } else if (photoIntent.location) {
    lib.setTab("location");
    lib.openGroup({
      id: photoIntent.locationId || photoIntent.location,
      namec: photoIntent.location,
    });
  }
}

function locateDir() {
  infoOpen.value = false;
  goTo(PAGE_KEYS.devices);
}

onMounted(() => {
  active.value = true;
  lib.state.tab === "all" ? lib.loadPhotos(true) : lib.loadGroups(true);
  applyIntent();
});
onActivated(() => {
  if (!active.value) {
    active.value = true;
    lib.refresh();
  }
  applyIntent();
});
onDeactivated(() => {
  active.value = false;
});
</script>

<template>
  <ScPage :title="pageTitle" layout="fill" class="mp-page">
    <template #actions>
      <ScPopupMenu v-if="!state.selectMode" :items="moreItems" align="end" @select="onMore" />
    </template>

    <ScPanel class="mp-panel">
      <template #header>
        <div class="mp-head-fixed">
          <ScTabs
            :model-value="state.tab"
            :items="tabItems"
            :aria-label="$t('photo.library.title')"
            @change="onSelectTab"
          />

          <form
            v-if="canShowFilter || !lib.inGroup.value"
            class="mp-search"
            @submit.prevent="submitSearch"
          >
            <ScInputGroup class="mp-search__group">
              <ScInput
                v-model="keyword"
                clearable
                size="large"
                type="search"
                :placeholder="searchPlaceholder"
                :aria-label="searchPlaceholder"
                @input="onKeywordInput"
                @clear="onClearSearch"
              >
                <template #prefix><ScIcon name="search" /></template>
              </ScInput>
              <ScButton type="primary" size="large" native-type="submit">
                {{ $t("common.action.search") }}
              </ScButton>
            </ScInputGroup>
          </form>

          <div v-if="state.error" class="mp-error">{{ state.error }}</div>
        </div>
      </template>

      <div class="mp-list">
        <!-- 分组卡片 -->
      <div v-if="lib.showingGroups.value" class="mp-groups">
        <div v-if="state.groupLoading && !state.groups.length" class="mp-state">{{ $t("common.state.loading") }}</div>
        <div v-else-if="!state.groups.length" class="mp-state">{{ $t("photo.group.empty") }}</div>
        <div v-else class="mp-group-grid">
          <div
            v-for="row in state.groups"
            :key="String(row.id)"
            class="mp-group-card"
            @click="lib.openGroup(row)"
          >
            <ScThumbnail
              v-if="row.cover"
              class="mp-group-card__cover"
              :src="row.cover"
              alt=""
            />
            <span v-else class="mp-group-card__icon">
              <ScIcon :name="groupIcon()" :size="28" :filled="false" />
            </span>
            <span class="mp-group-card__footer">
              <span class="mp-group-card__text">
                <span class="mp-group-card__name">{{ groupDisplay(row) }}</span>
                <span class="mp-group-card__meta">{{ row.qty }} {{ $t("photo.group.photos") }}</span>
              </span>
              <span v-if="canManageGroups" class="mp-group-card__actions" @click.stop>
                <ScButton
                  variant="text"
                  icon
                  :aria-label="$t('photo.group.rename')"
                  @click="openNameDialog(state.tab === 'album' ? 'renameAlbum' : state.tab === 'tag' ? 'renameTag' : 'renameFace', row)"
                >
                  <ScIcon name="edit" />
                </ScButton>
                <ScButton
                  v-if="state.tab === 'album' || state.tab === 'tag'"
                  variant="text"
                  icon
                  :aria-label="$t('photo.group.delete')"
                  @click="openDeleteDialog(state.tab === 'album' ? 'deleteAlbum' : 'deleteTag', row)"
                >
                  <ScIcon name="delete" />
                </ScButton>
              </span>
            </span>
          </div>
        </div>
        <ScLoadMore :loading="state.groupLoading" :has-more="lib.hasMoreGroups.value" :count="state.groups.length" @load="lib.loadMoreGroups()" />
      </div>

      <!-- 照片网格 -->
      <div v-else class="mp-photos">
        <div v-if="state.photoLoading && !state.photos.length" class="mp-state">{{ $t("common.state.loading") }}</div>
        <div v-else-if="!state.photos.length" class="mp-state">
          <p>{{ $t("photo.empty.title") }}</p>
          <p class="mp-state__hint">{{ $t("photo.empty.hint") }}</p>
        </div>
        <PhotoGrid
          v-else
          :photos="state.photos"
          :selected="state.selected"
          :select-mode="state.selectMode"
          :thumb-url="lib.thumbUrl"
          :fallback-url="lib.fallbackUrl"
          :parse-status="photoParseStatus"
          :badges="badges"
          @open="({ item, index }) => openViewer(item, index)"
          @select="lib.toggleSelect"
          @longpress="onLongPress"
        />
        <ScLoadMore :loading="state.photoLoading" :has-more="lib.hasMorePhotos.value" :count="state.photos.length" @load="lib.loadMorePhotos()" />
      </div>
      </div>

      <!-- 底栏默认不显示；分组内保留「返回分组」，选择态显示固定双层栏；「选择」收进顶栏 ⋮ 菜单 -->
      <template v-if="canSelect && (state.selectMode || lib.inGroup.value)" #footer>
        <div v-if="state.selectMode" class="mp-selection-bar">
          <div class="mp-selection-bar__status">
            <ScButton variant="text" @click="lib.toggleSelectMode(false)">
              {{ $t("photo.action.cancelSelect") }}
            </ScButton>
            <span class="mp-selection-bar__count">{{ selectedCount }} {{ $t("photo.group.photos") }}</span>
            <ScButton variant="text" @click="toggleSelectAll">
              {{ isAllSelected ? $t("photo.action.cancelSelectAll") : $t("photo.action.selectAll") }}
            </ScButton>
          </div>
          <div class="mp-selection-bar__actions">
            <button type="button" class="mp-sel-action" :disabled="!selectedCount" @click="onBatchAction('addAlbum')">
              <ScIcon name="add" :size="22" :filled="false" />
              <span>{{ $t("photo.action.addAlbum") }}</span>
            </button>
            <button
              type="button"
              class="mp-sel-action"
              :disabled="!selectedCount || !fileMetaCaps.tags"
              @click="onBatchAction('tags')"
            >
              <ScIcon name="label" :size="22" :filled="false" />
              <span>{{ $t("photo.action.tags") }}</span>
            </button>
            <button
              v-if="SHOW_BATCH_MORE"
              type="button"
              class="mp-sel-action"
              :disabled="!selectedCount || !batchMoreItems.length"
              @click="onBatchAction('more')"
            >
              <ScIcon name="more_horiz" :size="22" :filled="false" />
              <span>{{ $t("common.action.more") }}</span>
            </button>
            <button
              v-else
              type="button"
              class="mp-sel-action"
              :disabled="selectedCount !== 1 || !fileMetaCaps.remark"
              @click="onBatchAction('remark')"
            >
              <ScIcon name="description" :size="22" :filled="false" />
              <span>{{ $t("photo.action.remark") }}</span>
            </button>
            <button type="button" class="mp-sel-action mp-sel-action--danger" :disabled="!selectedCount" @click="onBatchAction('delete')">
              <ScIcon name="delete" :size="22" :filled="false" />
              <span>{{ $t("photo.action.delete") }}</span>
            </button>
          </div>
        </div>
        <div v-else class="mp-action-bar">
          <span class="mp-action-bar__name">{{ activeGroupLabel }}</span>
          <ScButton variant="text" @click="lib.backToGroups()">
            <ScIcon name="arrow_back" :size="16" />
            {{ $t("photo.group.back") }}
          </ScButton>
        </div>
      </template>
    </ScPanel>

    <!-- 命名与确认 -->
    <ScDialog
      :open="['createAlbum', 'createTag', 'renameAlbum', 'renameTag', 'renameFace'].includes(dialog)"
      :title="
        dialog === 'createAlbum'
          ? $t('photo.group.newAlbum')
          : dialog === 'createTag'
            ? $t('photo.group.newTag')
            : $t('photo.group.rename')
      "
      @close="dialog = null"
    >
      <label class="mp-field">
        <span>{{ state.tab === 'tag' ? $t('photo.group.tagName') : state.tab === 'faceGroup' ? $t('photo.group.faceName') : $t('photo.group.albumName') }}</span>
        <input v-model="form.namec" @keyup.enter="saveName" />
      </label>
      <template #actions>
        <ScButton @click="dialog = null">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="primary" @click="saveName">{{ $t("common.action.save") }}</ScButton>
      </template>
    </ScDialog>

    <ScDialog
      :open="['deleteAlbum', 'deleteTag', 'removeAlbum', 'deletePhotos'].includes(dialog)"
      :title="
        dialog === 'deletePhotos'
          ? $t('photo.action.delete')
          : dialog === 'removeAlbum'
            ? $t('photo.action.removeAlbum')
            : $t('photo.group.delete')
      "
      @close="dialog = null"
    >
      <p class="mp-hint">
        {{ dialog === 'deletePhotos'
          ? $t('photo.action.deleteHint', { count: metaTarget.length })
          : dialog === 'removeAlbum'
            ? $t('photo.action.removeAlbumHint', { name: lib.groupLabel(state.activeGroup) })
            : dialog === 'deleteTag'
              ? $t('photo.group.deleteTagHint', { name: form.namec })
              : $t('photo.group.deleteHint', { name: form.namec }) }}
      </p>
      <template #actions>
        <ScButton @click="dialog = null">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="danger" @click="dialog === 'deletePhotos' ? confirmDeletePhotos() : dialog === 'removeAlbum' ? confirmRemoveAlbum() : confirmDelete()">
          {{ $t("common.action.confirm") }}
        </ScButton>
      </template>
    </ScDialog>

    <!-- 长按动作 / 分享方式 / 选择相册 -->
    <ScActionSheet
      :open="sheet === 'photo'"
      :items="photoActions"
      :title="photoName(sheetItem)"
      @select="onPhotoAction"
      @close="sheet = null"
    />
    <ScActionSheet
      :open="sheet === 'share'"
      :items="shareItems"
      :busy="shareBusy"
      @select="onShareChoice"
      @close="sheet = null"
    />
    <ScActionSheet
      :open="sheet === 'pickAlbum'"
      :title="$t('photo.album.picker')"
      :items="albumPickerItems"
      @select="chooseAlbum"
      @close="sheet = null"
    />
    <ScActionSheet
      v-if="SHOW_BATCH_MORE"
      :open="sheet === 'batchMore'"
      :title="$t('photo.action.moreActions')"
      :items="batchMoreItems"
      @select="onBatchMore"
      @close="sheet = null"
    />

    <FileMetaDialog v-model:open="tagsOpen" mode="tags" :res-ids="metaTarget" @changed="lib.refresh()" />
    <FileMetaDialog v-model:open="remarkOpen" mode="remark" :res-ids="metaTarget" @changed="lib.refresh()" />
    <PhotoInfoDialog
      v-model:open="infoOpen"
      :item="infoItem"
      @view-location="viewLocation"
      @view-person="viewPerson"
      @locate-dir="locateDir"
    />
    <PhotoFilterDialog v-model:open="filterOpen" :filter="state.filter" @apply="lib.applyFilter" @reset="lib.resetFilter" />
  </ScPage>
</template>

<style scoped>
/* ScPanel 建立固定头部 / 唯一滚动层 / 固定底栏，ScPage body 不再自行滚动 */
.mp-head-fixed {
  display: flex;
  flex-direction: column;
  gap: 10px;
  /* layout="fill" 无 body 内边距，头部沿用常规页 12px 顶部 + 16px 左右 */
  padding: var(--sc-space-3) var(--sc-space-4) 10px;
}

/* 仅列表区域滚动 */
.mp-list {
  padding: 0 var(--sc-space-4) var(--sc-space-4);
}

/* 搜索组撑满整行：拼合外观由 ScInputGroup 内聚，口径与 SearchView 一致 */
.mp-search__group {
  display: flex;
  width: 100%;
}

.mp-search__group :deep(.sc-input) {
  flex: 1;
}

.mp-error {
  padding: 8px 12px;
  border-radius: 6px;
  background: var(--sc-error-soft);
  color: var(--sc-error);
  font-size: 13px;
}

.mp-state {
  padding: 48px 0;
  color: var(--sc-on-surface-hint);
  text-align: center;
  font-size: 14px;
}

.mp-state__hint {
  font-size: 12px;
}

/* 与桌面端一致的 1 列横排卡片：48×48 缩略图 + 文字 + 右侧轻量操作 */
.mp-group-grid {
  display: grid;
  grid-template-columns: 1fr;
  gap: 10px;
}

.mp-group-card {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
  padding: 12px;
  border: 1px solid var(--sc-outline);
  border-radius: 10px;
  background: var(--sc-surface);
  cursor: pointer;
}

.mp-group-card__cover,
.mp-group-card__icon {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 48px;
  height: 48px;
  border-radius: 8px;
  background: var(--sc-primary-soft);
  color: var(--sc-primary-strong);
  object-fit: cover;
}

.mp-group-card__icon :deep(svg) {
  width: 28px;
  height: 28px;
}

.mp-group-card__footer {
  display: flex;
  flex: 1;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.mp-group-card__text {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}

.mp-group-card__name {
  overflow: hidden;
  font-size: 14px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.mp-group-card__meta {
  color: var(--sc-on-surface-hint);
  font-size: 12px;
}

/* 轻量 ghost 操作：与文字同排、低对比度，不叠在封面上抢焦点 */
.mp-group-card__actions {
  display: inline-flex;
  flex: none;
  gap: 2px;
  margin-left: auto;
  color: var(--sc-on-surface-hint);
}

.mp-group-card__actions :deep(.sc-button) {
  width: 28px;
  min-width: 28px;
  height: 28px;
  min-height: 28px;
  color: var(--sc-on-surface-hint);
}

/* 分组内常态底栏：左侧分组名、右侧「返回分组」，不承载选择入口 */
.mp-action-bar {
  display: flex;
  width: 100%;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  min-height: 48px;
  padding: 6px var(--sc-space-4);
  border-top: 1px solid var(--sc-outline);
  background: var(--sc-surface);
}

.mp-action-bar__name {
  overflow: hidden;
  flex: 1;
  color: var(--sc-on-surface-variant);
  font-size: 13px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* 选择态固定双层：状态行 + 4 等分动作行，不换行、不随条件项跳动 */
.mp-selection-bar {
  display: flex;
  width: 100%;
  flex-direction: column;
  border-top: 1px solid var(--sc-outline);
  background: var(--sc-surface);
}

.mp-selection-bar__status {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 6px var(--sc-space-4);
}

.mp-selection-bar__count {
  font-size: 13px;
  font-weight: 600;
}

.mp-selection-bar__actions {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 2px;
  padding: 6px 4px;
  border-top: 1px solid var(--sc-outline);
}

.mp-sel-action {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 3px;
  min-width: 0;
  min-height: 52px;
  padding: 4px 2px;
  border: none;
  border-radius: 6px;
  background: transparent;
  color: var(--sc-on-surface);
  font-size: 11px;
  line-height: 1.3;
  cursor: pointer;
}

.mp-sel-action span {
  overflow: hidden;
  max-width: 100%;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.mp-sel-action--danger {
  color: var(--sc-error);
}

.mp-sel-action:disabled {
  color: var(--sc-on-surface-hint);
  opacity: 0.45;
  cursor: default;
}

.mp-field {
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 13px;
}

.mp-field input {
  min-height: 40px;
  padding: 6px 10px;
  border: 1px solid var(--sc-outline);
  border-radius: 6px;
  background: var(--sc-surface);
  color: var(--sc-on-surface);
}

.mp-hint {
  margin: 0;
  padding: 0 16px 12px;
  font-size: 13px;
  line-height: 1.6;
}
</style>
