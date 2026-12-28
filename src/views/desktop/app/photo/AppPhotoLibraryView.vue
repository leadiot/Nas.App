<!-- 桌面端相册：首页快捷入口进入，分组卡片 + 缩略图网格 + 智能筛选 + 详情抽屉。 -->
<script setup>
import FilePreviewOverlay from "@/components/FilePreviewOverlay.vue";
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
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
import { useFilePreview } from "@/composables/useFilePreview";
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
import { toastError, toastSuccess } from "@/composables/useToast";
import { t } from "@/i18n";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import FileShareDialog from "@/views/common/FileShareDialog.vue";
import FileMetaDialog from "@/views/desktop/file/FileMetaDialog.vue";
import { errorText } from "@/utils/format";
import PhotoFilterPanel from "./PhotoFilterPanel.vue";
import PhotoGrid from "./PhotoGrid.vue";
import PhotoInfoDialog from "@/views/common/PhotoInfoDialog.vue";

const lib = usePhotoLibrary();
const actions = usePhotoActions();
const state = lib.state;

// 图片预览弹层：与首页/搜索/远端等桌面界面一致，复用全局 useFilePreview + FilePreviewOverlay。
// 查看器始终取 Vf 原图（网格才走 Vt 缩略图）；透传后台解析字段供信息侧栏展示。
const {
  viewer,
  viewerImages,
  viewerAudios,
  viewerSrc,
  textContent,
  textName,
  textLoading,
  openMedia,
  closeViewer,
} = useFilePreview({
  getSiblings: () =>
    state.photos.map((photo) => ({
      ...photo,
      name: photoName(photo),
      resId: String(photo.resId),
      local: false,
    })),
  kindOf: () => "image",
  rowKey: (row) => String(row.resId),
  resolveUrl: (row) => lib.fallbackUrl(String(row.resId)),
  isRemote: () => true,
  onError: (message) => toastError(message),
});

// viewerImages 仅保留 name/url/id/resId，合并回原始照片条目以保留 EXIF、地点、人像等解析字段。
// path 给播放器显示原图，photoPath 保留服务器目录供侧栏定位；id 保留分析记录 id 供自动标签查询。
const viewerPhotos = computed(() => {
  const rows = viewer.value?.rows ?? [];
  return viewerImages.value.map((image, index) => {
    const row = rows[index];
    return row
      ? { ...row, url: image.url, path: image.url, photoPath: row.path, id: row.id ?? image.id }
      : image;
  });
});

const keyword = ref("");
const showFilter = ref(false);
const badges = reactive({});
const albums = ref([]);
const dialog = ref(null);
const form = reactive({ id: "", namec: "" });
const { metaIds: metaTarget, tagsOpen, remarkOpen, openMetaWindow } = useFileMetaWindow();
const infoItem = ref(null);
const infoOpen = ref(false);
const shareTarget = ref(null);
const shareOpen = ref(false);
const active = ref(false);
const pickerReturn = ref(false);
/** 「更多」暂隐藏，显示「备注」；后续扩展批量动作时置 true 即可恢复。 */
const SHOW_BATCH_MORE = false;
let searchTimer = null;
let handledIntent = photoIntent.token;

const tabItems = computed(() => PHOTO_TABS.map((item) => ({ key: item.key, labelKey: item.labelKey })));
const currentTab = computed(() => PHOTO_TABS.find((item) => item.key === state.tab) ?? PHOTO_TABS[0]);
const selectedCount = computed(() => state.selected.size);
const inAlbum = computed(() => state.tab === "album" && lib.inGroup.value);
const activeGroupLabel = computed(() => (lib.inGroup.value ? lib.groupFallback(state.activeGroup) : ""));
const canManageGroups = computed(() => state.tab === "album" || state.tab === "tag" || (state.tab === "faceGroup" && !lib.inGroup.value));
const canShowFilter = computed(() => state.tab === "all" && !lib.inGroup.value);
const canSelect = computed(() => lib.canSelect.value);
const isAllSelected = computed(() => selectedCount.value > 0 && selectedCount.value >= state.photos.length);
/** 顶栏 ⋮ 菜单：收敛选择、筛选与新建入口，工具栏宽度保持恒定。 */
const moreItems = computed(() => {
  const items = [];
  if (canSelect.value) {
    items.push({
      key: "select",
      labelKey: state.selectMode ? "photo.action.cancelSelect" : "photo.action.select",
    });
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
/** 选择条「更多」只收纳低频与条件项，动作行固定 4 格不跳动。 */
const batchMoreItems = computed(() => {
  const items = [];
  if (fileMetaCaps.remark && selectedCount.value === 1) {
    items.push({ key: "remark", labelKey: "photo.action.remark" });
  }
  if (inAlbum.value) {
    items.push({ key: "removeAlbum", labelKey: "photo.action.removeAlbum" });
  }
  return items;
});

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

function submitSearch() {
  clearTimeout(searchTimer);
  lib.setKeyword(keyword.value);
}

function clearSearch() {
  clearTimeout(searchTimer);
  keyword.value = "";
  lib.setKeyword("");
}

function onSelectTab(key) {
  showFilter.value = false;
  lib.setTab(key);
}

function onMore(key) {
  if (key === "select") {
    lib.toggleSelectMode();
  } else if (key === "filter") {
    showFilter.value = !showFilter.value;
  } else if (key === "createAlbum") {
    openNameDialog("createAlbum");
  } else if (key === "createTag") {
    openNameDialog("createTag");
  }
}

/** 对当前页限量加载标签/备注角标，避免一次拉取过多请求。 */
async function loadBadges() {
  const ids = state.photos.map((item) => String(item.resId)).filter(Boolean);
  if (!ids.length || (!fileMetaCaps.tags && !fileMetaCaps.remark)) {
    Object.keys(badges).forEach((key) => delete badges[key]);
    return;
  }
  const result = {};
  const runLimited = async (list, worker) => {
    let cursor = 0;
    await Promise.all(
      Array.from({ length: Math.min(6, list.length) }, async () => {
        while (cursor < list.length) {
          await worker(list[cursor++]);
        }
      }),
    );
  };
  await runLimited(ids, async (id) => {
    const entry = (result[id] ??= {});
    if (fileMetaCaps.tags) {
      const list = await loadFileTags(id).catch(() => []);
      entry.tagged = Array.isArray(list) && list.length > 0;
    }
    if (fileMetaCaps.remark) {
      const remark = await loadFileRemark(id).catch(() => "");
      entry.remark = Boolean(remark);
    }
  });
  Object.keys(badges).forEach((key) => delete badges[key]);
  Object.assign(badges, result);
}

watch(() => state.photos, loadBadges, { deep: false });

function openViewer(item) {
  openMedia(item);
}

function openMeta(ids, mode) {
  openMetaWindow(ids, "", mode);
}

function openInfo(item) {
  infoItem.value = item;
  infoOpen.value = true;
}

function openShare(item) {
  shareTarget.value = { id: String(item.resId), name: photoName(item) };
  shareOpen.value = true;
}

async function loadAlbums() {
  try {
    const result = await photoGroups("album", 1, 100);
    albums.value = result.items ?? [];
  } catch (e) {
    toastError(errorText(e));
  }
}

function openNameDialog(mode, row = null) {
  pickerReturn.value = mode === "createAlbum" && dialog.value === "pickAlbum";
  form.id = row ? String(row.id) : "";
  form.namec = row ? groupDisplay(row) : "";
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

async function openAlbumPicker(ids) {
  await loadAlbums();
  metaTarget.value = [...new Set(ids.map(String).filter(Boolean))];
  dialog.value = "pickAlbum";
}

async function chooseAlbum(album) {
  const ok = await actions.addToAlbum(album.id, metaTarget.value, album.namec || album.name || "");
  if (ok) {
    dialog.value = null;
    lib.toggleSelectMode(false);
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

function onGridAction({ key, item }) {
  const ids = [String(item.resId)];
  if (key === "open") {
    openViewer(item);
  } else if (key === "info") {
    openInfo(item);
  } else if (key === "tags" || key === "remark") {
    openMeta(ids, key);
  } else if (key === "addAlbum") {
    openAlbumPicker(ids);
  } else if (key === "removeAlbum") {
    metaTarget.value = ids;
    dialog.value = "removeAlbum";
  } else if (key === "share") {
    openShare(item);
  } else if (key === "wallpaper") {
    actions.applyWallpaper(item.resId, photoName(item));
  } else if (key === "delete") {
    metaTarget.value = ids;
    dialog.value = "deletePhotos";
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
  if (!ids.length) {
    return;
  }
  if (type === "addAlbum") {
    openAlbumPicker(ids);
  } else if (type === "tags" || type === "remark") {
    openMeta(ids, type);
  } else if (type === "delete") {
    metaTarget.value = ids;
    dialog.value = "deletePhotos";
  } else if (type === "removeAlbum") {
    metaTarget.value = ids;
    dialog.value = "removeAlbum";
  }
}

function onBatchMore(key) {
  const ids = lib.selectedIds.value;
  if (key === "remark") {
    openMeta(ids, "remark");
  } else if (key === "removeAlbum") {
    metaTarget.value = ids;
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
  if (handledIntent === photoIntent.token) {
    return;
  }
  handledIntent = photoIntent.token;
  if (photoIntent.person) {
    lib.setTab("faceGroup");
  } else if (photoIntent.location) {
    showFilter.value = false;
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
    <template #title>
      {{ $t("photo.library.title") }}
      <template v-if="lib.inGroup.value">
        <span class="pl-crumb__sep">/</span>
        <button type="button" class="pl-crumb__link" @click="lib.backToGroups()">{{ activeGroupLabel }}</button>
      </template>
    </template>

    <template #actions>
      <div class="pl-toolbar">
        <ScInputGroup>
          <input
            v-model="keyword"
            class="input"
            type="search"
            :placeholder="$t('photo.action.search')"
            @input="onKeywordInput"
            @keyup.enter="submitSearch"
            @keyup.esc="clearSearch"
          />
          <ScButton @click="submitSearch">{{ $t("common.action.search") }}</ScButton>
        </ScInputGroup>
        <ScButton
          variant="text"
          icon
          :title="$t('photo.action.refresh')"
          :aria-label="$t('photo.action.refresh')"
          @click="lib.refresh()"
        >
          <ScIcon name="refresh" />
        </ScButton>
        <ScPopupMenu :items="moreItems" align="end" @select="onMore" />
      </div>
    </template>

    <div class="pl-body">
      <ScTabs
        :model-value="state.tab"
        :items="tabItems"
        :aria-label="$t('photo.library.title')"
        @change="onSelectTab"
      />

      <div v-if="state.error" class="pl-error">{{ state.error }}</div>

      <PhotoFilterPanel
        v-if="showFilter && canShowFilter"
        :filter="state.filter"
        @apply="lib.applyFilter"
        @reset="lib.resetFilter"
      />

      <!-- 分组卡片列表 -->
      <div v-if="lib.showingGroups.value" class="pl-groups">
        <div v-if="state.groupLoading && !state.groups.length" class="pl-state">{{ $t("common.state.loading") }}</div>
        <div v-else-if="!state.groups.length" class="pl-state">{{ $t("photo.group.empty") }}</div>
        <div v-else class="pl-group-grid">
          <div
            v-for="row in state.groups"
            :key="String(row.id)"
            class="pl-group-card"
            @click="lib.openGroup(row)"
          >
            <img v-if="row.cover" class="pl-group-card__cover" :src="row.cover" loading="lazy" alt="" />
            <span v-else class="pl-group-card__icon"><ScIcon :name="groupIcon()" :size="28" :filled="false" /></span>
            <span class="pl-group-card__body">
              <span class="pl-group-card__name">{{ groupDisplay(row) }}</span>
              <span class="pl-group-card__meta">{{ row.qty }} {{ $t("photo.group.photos") }}</span>
            </span>
            <span v-if="canManageGroups" class="pl-group-card__actions" @click.stop>
              <ScButton
                v-if="state.tab === 'album' || state.tab === 'tag' || state.tab === 'faceGroup'"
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
        <div v-if="lib.hasMoreGroups.value" class="pl-more">
          <ScButton :disabled="state.groupLoading" @click="lib.loadMoreGroups()">
            {{ $t("common.action.more") }}
          </ScButton>
        </div>
      </div>

      <!-- 照片网格 -->
      <div v-else class="pl-photos">
        <div v-if="state.photoLoading && !state.photos.length" class="pl-state">{{ $t("common.state.loading") }}</div>
        <div v-else-if="!state.photos.length" class="pl-state">
          <p>{{ $t("photo.empty.title") }}</p>
          <p class="pl-state__hint">{{ $t("photo.empty.hint") }}</p>
        </div>
        <PhotoGrid
          v-else
          :photos="state.photos"
          :selected="state.selected"
          :select-mode="state.selectMode"
          :thumb-url="lib.thumbUrl"
          :fallback-url="lib.fallbackUrl"
          :parse-status="photoParseStatus"
          :in-album="inAlbum"
          :badges="badges"
          @open="({ item }) => openViewer(item)"
          @select="lib.toggleSelect"
          @action="onGridAction"
        />
        <div v-if="lib.hasMorePhotos.value" class="pl-more">
          <ScButton :disabled="state.photoLoading" @click="lib.loadMorePhotos()">
            {{ $t("common.action.more") }}
          </ScButton>
        </div>
      </div>

      <!-- 批量选择操作条：桌面宽屏单行，常驻「备注」，「更多」预留后续扩展 -->
      <div v-if="state.selectMode" class="pl-selection-bar">
        <div class="pl-selection-bar__status">
          <span class="pl-selection-bar__count">{{ selectedCount }} {{ $t("photo.group.photos") }}</span>
          <ScButton variant="text" @click="toggleSelectAll">
            {{ isAllSelected ? $t("photo.action.cancelSelectAll") : $t("photo.action.selectAll") }}
          </ScButton>
          <ScButton variant="text" @click="lib.toggleSelectMode(false)">{{ $t("photo.action.cancelSelect") }}</ScButton>
        </div>
        <div class="pl-selection-bar__actions">
          <ScButton :disabled="!selectedCount" @click="onBatchAction('addAlbum')">{{ $t("photo.action.addAlbum") }}</ScButton>
          <ScButton :disabled="!selectedCount || !fileMetaCaps.tags" @click="onBatchAction('tags')">
            {{ $t("photo.action.tags") }}
          </ScButton>
          <ScPopupMenu
            v-if="SHOW_BATCH_MORE"
            :items="batchMoreItems"
            align="end"
            placement="top"
            :disabled="!selectedCount || !batchMoreItems.length"
            @select="onBatchMore"
          >
            <template #trigger="{ bind }">
              <ScButton v-bind="bind">{{ $t("common.action.more") }}</ScButton>
            </template>
          </ScPopupMenu>
          <ScButton v-else :disabled="selectedCount !== 1 || !fileMetaCaps.remark" @click="onBatchAction('remark')">
            {{ $t("photo.action.remark") }}
          </ScButton>
          <ScButton type="danger" :disabled="!selectedCount" @click="onBatchAction('delete')">
            {{ $t("photo.action.delete") }}
          </ScButton>
        </div>
      </div>
    </div>

    <!-- 命名 / 删除 / 加入相册 / 移出相册 / 删除照片弹层 -->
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
      <label class="pl-field">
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
      <p class="pl-hint">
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

    <ScDialog :open="dialog === 'pickAlbum'" :title="$t('photo.album.picker')" @close="dialog = null">
      <div v-if="!albums.length" class="pl-state">{{ $t("photo.album.empty") }}</div>
      <div v-else class="pl-album-list">
        <button
          v-for="album in albums"
          :key="String(album.id)"
          type="button"
          class="pl-album-item"
          @click="chooseAlbum(album)"
        >
          {{ album.namec || album.name }}
        </button>
      </div>
      <template #actions>
        <ScButton @click="dialog = null">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="primary" @click="openNameDialog('createAlbum')">{{ $t("photo.group.newAlbum") }}</ScButton>
      </template>
    </ScDialog>

    <FileMetaDialog v-model:open="tagsOpen" mode="tags" :res-ids="metaTarget" @changed="lib.refresh()" />
    <FileMetaDialog v-model:open="remarkOpen" mode="remark" :res-ids="metaTarget" @changed="lib.refresh()" />
    <PhotoInfoDialog
      v-model:open="infoOpen"
      :item="infoItem"
      @view-location="viewLocation"
      @view-person="viewPerson"
      @locate-dir="locateDir"
    />
    <FileShareDialog v-model:open="shareOpen" :file="shareTarget" />
    <FilePreviewOverlay
      :viewer="viewer"
      :viewer-images="viewerPhotos"
      :viewer-audios="viewerAudios"
      :viewer-src="viewerSrc"
      :text-content="textContent"
      :text-name="textName"
      :text-loading="textLoading"
      @close="closeViewer"
      @delete="lib.refresh()"
      @meta-changed="loadBadges"
    />
  </ScPage>
</template>

<style scoped>
.pl-toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.pl-crumb__sep {
  margin: 0 6px;
  color: var(--sc-on-surface-hint);
  font-weight: 400;
}

.pl-crumb__link {
  padding: 0;
  border: none;
  background: transparent;
  color: var(--sc-primary-strong);
  font: inherit;
  cursor: pointer;
}

.pl-crumb__link:hover {
  text-decoration: underline;
}

.pl-body {
  display: flex;
  flex-direction: column;
  gap: 14px;
  padding-bottom: 24px;
}

.pl-error {
  padding: 10px 12px;
  border-radius: 6px;
  background: var(--sc-error-soft);
  color: var(--sc-error);
  font-size: 13px;
}

.pl-state {
  padding: 48px 0;
  color: var(--sc-on-surface-hint);
  text-align: center;
}

.pl-state__hint {
  font-size: 12px;
}

.pl-group-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
  gap: 12px;
}

.pl-group-card {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
  padding: 12px;
  border: 1px solid var(--sc-outline);
  border-radius: 10px;
  background: var(--sc-surface);
  cursor: pointer;
  transition: border-color 150ms ease, background 150ms ease;
}

.pl-group-card:hover {
  border-color: var(--sc-primary-border);
  background: var(--hover);
}

.pl-group-card__cover,
.pl-group-card__icon {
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

.pl-group-card__icon :deep(svg) {
  width: 28px;
  height: 28px;
}

.pl-group-card__body {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}

.pl-group-card__name {
  overflow: hidden;
  font-size: 14px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.pl-group-card__meta {
  color: var(--sc-on-surface-hint);
  font-size: 12px;
}

.pl-group-card__actions {
  display: inline-flex;
  flex: none;
  gap: 2px;
  opacity: 0;
  transition: opacity 150ms ease;
}

.pl-group-card:hover .pl-group-card__actions,
.pl-group-card:focus-within .pl-group-card__actions {
  opacity: 1;
}

.pl-more {
  display: flex;
  justify-content: center;
  padding: 8px 0;
}

.pl-selection-bar {
  position: sticky;
  bottom: 0;
  /* 高于照片卡片 hover(20) / 展开菜单(30)，避免鼠标经过照片时卡片盖住选择栏 */
  z-index: 35;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
  margin-top: 8px;
  padding: 8px 14px;
  border: 1px solid var(--sc-outline);
  border-radius: 10px;
  background: var(--sc-surface);
  box-shadow: 0 -4px 16px rgba(0, 0, 0, 0.08);
}

.pl-selection-bar__status,
.pl-selection-bar__actions {
  display: flex;
  align-items: center;
  gap: 8px;
}

.pl-selection-bar__count {
  font-size: 13px;
  font-weight: 600;
}

.pl-field {
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 13px;
}

.pl-field input {
  min-height: 36px;
  padding: 6px 10px;
  border: 1px solid var(--sc-outline);
  border-radius: 6px;
  background: var(--sc-surface);
  color: var(--sc-on-surface);
}

.pl-hint {
  margin: 0;
  font-size: 13px;
  line-height: 1.6;
}

.pl-album-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
  max-height: 40vh;
  overflow-y: auto;
}

.pl-album-item {
  padding: 10px 12px;
  border: 1px solid var(--sc-outline);
  border-radius: 6px;
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  text-align: left;
  cursor: pointer;
}

.pl-album-item:hover {
  border-color: var(--sc-primary-border);
  background: var(--hover);
}
</style>
