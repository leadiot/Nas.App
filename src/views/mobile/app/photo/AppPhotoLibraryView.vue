<!-- 移动端相册：首页快捷入口进入，ScTabs + 3 列网格 + ScLoadMore + 长按动作表。 -->
<script setup>
import ScActionSheet from "@/components/ScActionSheet.vue";
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScLoadMore from "@/components/ScLoadMore.vue";
import ScPage from "@/components/ScPage.vue";
import ScPopupMenu from "@/components/ScPopupMenu.vue";
import ScTabs from "@/components/ScTabs.vue";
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
import { toastError, toastSuccess } from "@/composables/useToast";
import { t } from "@/i18n";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { openFilePreview } from "@/views/common/filePreview";
import FileMetaDialog from "@/views/mobile/file/FileMetaDialog.vue";
import { errorText } from "@/utils/format";
import PhotoFilterDialog from "./PhotoFilterDialog.vue";
import PhotoGrid from "./PhotoGrid.vue";
import PhotoInfoDialog from "./PhotoInfoDialog.vue";

const lib = usePhotoLibrary();
const actions = usePhotoActions();
const state = lib.state;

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
let searchTimer = null;
let handledIntent = photoIntent.token;

const tabItems = computed(() => PHOTO_TABS.map((item) => ({ key: item.key, labelKey: item.labelKey })));
const selectedCount = computed(() => state.selected.size);
const inAlbum = computed(() => state.tab === "album" && lib.inGroup.value);
const canShowFilter = computed(() => state.tab === "all" && !lib.inGroup.value);
const canManageGroups = computed(() =>
  state.tab === "album" || state.tab === "tag" || (state.tab === "faceGroup" && !lib.inGroup.value),
);

const moreItems = computed(() => {
  const items = [
    { key: "select", labelKey: state.selectMode ? "photo.action.cancelSelect" : "photo.action.select" },
    { key: "refresh", labelKey: "photo.action.refresh" },
  ];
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

function onKeywordInput() {
  clearTimeout(searchTimer);
  searchTimer = setTimeout(() => lib.setKeyword(keyword.value), 300);
}

function onSelectTab(key) {
  lib.setTab(key);
}

function openViewer(item, index) {
  // 查看器始终使用 Vf 原图，网格才走 Vt 缩略图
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
  if (key === "select") {
    lib.toggleSelectMode();
  } else if (key === "refresh") {
    lib.refresh();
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
    lib.clearSelect();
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
  <ScPage :title="$t('photo.library.title')" layout="fill">
    <template #actions>
      <ScPopupMenu :items="moreItems" align="end" @select="onMore" />
    </template>

    <div class="mp-body">
      <div class="mp-head">
        <ScTabs
          :model-value="state.tab"
          :items="tabItems"
          :aria-label="$t('photo.library.title')"
          @change="onSelectTab"
        />
        <ScButton v-if="lib.inGroup.value" variant="text" @click="lib.backToGroups()">
          {{ $t("photo.group.back") }}
        </ScButton>
      </div>

      <input
        v-if="canShowFilter || !lib.inGroup.value"
        v-model="keyword"
        class="mp-search"
        type="search"
        :placeholder="$t('photo.action.search')"
        @input="onKeywordInput"
        @keyup.enter="lib.setKeyword(keyword)"
      />

      <div v-if="state.error" class="mp-error">{{ state.error }}</div>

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
            <img v-if="row.cover" class="mp-group-card__cover" :src="row.cover" loading="lazy" alt="" />
            <span v-else class="mp-group-card__icon"><ScIcon :name="groupIcon()" /></span>
            <span class="mp-group-card__name">{{ groupDisplay(row) }}</span>
            <span class="mp-group-card__meta">{{ row.qty }} {{ $t("photo.group.photos") }}</span>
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

    <!-- 批量选择条 -->
    <div v-if="state.selectMode" class="mp-selection-bar">
      <span class="mp-selection-bar__count">{{ selectedCount }} {{ $t("photo.group.photos") }}</span>
      <ScButton variant="text" @click="lib.selectAll()">{{ $t("photo.action.selectAll") }}</ScButton>
      <ScButton @click="onBatchAction('addAlbum')">{{ $t("photo.action.addAlbum") }}</ScButton>
      <ScButton v-if="inAlbum" @click="onBatchAction('removeAlbum')">{{ $t("photo.action.removeAlbum") }}</ScButton>
      <ScButton v-if="fileMetaCaps.tags" @click="onBatchAction('tags')">{{ $t("photo.action.tags") }}</ScButton>
      <ScButton v-if="fileMetaCaps.remark && selectedCount === 1" @click="onBatchAction('remark')">{{ $t("photo.action.remark") }}</ScButton>
      <ScButton type="danger" @click="onBatchAction('delete')">{{ $t("photo.action.delete") }}</ScButton>
      <ScButton variant="text" @click="lib.toggleSelectMode(false)">{{ $t("photo.action.cancelSelect") }}</ScButton>
    </div>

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
.mp-body {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding-bottom: 16px;
}

.mp-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
}

.mp-search {
  width: 100%;
  min-height: 38px;
  padding: 5px 12px;
  border: 1px solid var(--sc-outline);
  border-radius: 8px;
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  font-size: 14px;
}

.mp-error {
  padding: 8px 12px;
  border-radius: 6px;
  background: var(--sc-error-container);
  color: var(--sc-on-error-container);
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

.mp-group-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
  padding: 4px;
}

.mp-group-card {
  position: relative;
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 12px;
  border: 1px solid var(--sc-outline);
  border-radius: 10px;
  background: var(--sc-surface);
  cursor: pointer;
}

.mp-group-card__cover,
.mp-group-card__icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 100%;
  height: 72px;
  border-radius: 6px;
  background: var(--sc-primary-container);
  color: var(--sc-on-primary-container);
  object-fit: cover;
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

.mp-group-card__actions {
  position: absolute;
  top: 4px;
  right: 4px;
  display: inline-flex;
}

.mp-selection-bar {
  position: sticky;
  bottom: 0;
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
  padding: 10px 12px;
  border-top: 1px solid var(--sc-outline);
  background: var(--sc-surface);
}

.mp-selection-bar__count {
  font-size: 13px;
  font-weight: 600;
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
