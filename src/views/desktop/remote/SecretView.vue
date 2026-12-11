/**
 * 私密空间（桌面端）：口令解锁后以表格浏览。
 */
<script setup>
import { onMounted, ref } from "vue";
import ColumnSettings from "@/components/ColumnSettings.vue";
import DataTable from "@/components/DataTable.vue";
import AppIcon from "@/components/AppIcon.vue";
import FilePreviewOverlay from "@/components/FilePreviewOverlay.vue";
import PageShell from "@/components/PageShell.vue";
import SecretLockCard from "@/views/desktop/remote/SecretLockCard.vue";
import { remoteMediaUrl, remoteOpen, remoteText } from "@/api";
import { useRemoteExplorer } from "@/composables/useRemoteExplorer";
import { useFilePreview } from "@/composables/useFilePreview";
import { FILE_TYPE } from "@/enums";
import { errorText } from "@/utils/format";
import { fileIconName } from "@/utils/fileIcon";
import { mediaKind } from "@/utils/media";

const locked = ref(true);
const token = ref("");

const {
  stack,
  canGoUp,
  items,
  total,
  totalPages,
  page,
  canPrev,
  canNext,
  loading,
  error,
  selectedIds,
  keyword,
  key,
  busy,
  notice,
  dialog,
  dialogValue,
  columns,
  visibleColumns,
  loadColumns,
  toggleColumn,
  moveColumn,
  setColumnWidth,
  resetColumns,
  reset,
  load,
  enter,
  goTo,
  goUp,
  changePage,
  toggle,
  applySearch,
  clearSearch,
  openCreate,
  openRename,
  openDelete,
  closeDialog,
  confirmDialog,
  formatSize,
  formatTime,
} = useRemoteExplorer({
  space: "secret",
  secret: () => token.value,
  onUnauthorized: () => lock(),
});

const columnPanelOpen = ref(false);

// 文件预览弹层（与公共空间 PublicView 一致）：私密空间为远端文件，行标识用 id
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
  rowKey: (row) => row.id,
  resolveUrl: async (row) => remoteMediaUrl(row.id),
  loadTextContent: async (row) => remoteText(row.id),
  kindOf: (row) => mediaKind(row.name),
  isRemote: () => true,
  getSiblings: (row, kind) =>
    items.value.filter((item) => item.type !== FILE_TYPE.DIR && mediaKind(item.name) === kind),
  onError: (message) => {
    error.value = message;
  },
});

// 未知类型文件：提示改用系统应用打开
const unknown = ref(null);
const unknownBusy = ref(false);

async function onRowDblclick(row) {
  if (row.type === FILE_TYPE.DIR) {
    enter(row);
    return;
  }

  // 可预览格式由弹层打开；不支持的类型提示改用系统应用打开
  const opened = await openMedia(row);
  if (!opened) {
    unknown.value = { row };
  }
}

function closeUnknown() {
  if (unknownBusy.value) {
    return;
  }
  unknown.value = null;
}

async function openWithSystem() {
  if (!unknown.value || unknownBusy.value) {
    return;
  }

  unknownBusy.value = true;
  error.value = "";

  try {
    await remoteOpen(unknown.value.row.id, unknown.value.row.name);
    unknown.value = null;
  } catch (e) {
    error.value = errorText(e);
    unknown.value = null;
  } finally {
    unknownBusy.value = false;
  }
}

function rowClass(row) {
  return row.type === FILE_TYPE.DIR ? "clickable" : "";
}

onMounted(async () => {
  await loadColumns();
});

function onUnlocked(value) {
  token.value = value;
  locked.value = false;
  reset();
}

function lock() {
  token.value = "";
  locked.value = true;
}
</script>

<template>
  <PageShell fill :title="$t('files.private.title')" :description="$t('files.private.description')">
    <template #actions>
      <button v-if="!locked" type="button" class="btn" @click="lock">
        {{ $t("files.private.lock") }}
      </button>
    </template>

    <SecretLockCard v-if="locked" @unlocked="onUnlocked" />

    <template v-else>
      <div class="toolbar">
        <div class="toolbar-group">
          <button type="button" class="btn" :disabled="!canGoUp || loading" @click="goUp">
            {{ $t("common.up") }}
          </button>
          <button type="button" class="btn" :disabled="loading" @click="load">
            {{ $t("common.refresh") }}
          </button>
          <button type="button" class="btn btn-primary" :disabled="busy" @click="openCreate">
            {{ $t("files.newFolder") }}
          </button>
          <button type="button" class="btn" :disabled="busy || selectedIds.length !== 1" @click="openRename" style="display: none;">
            {{ $t("common.rename") }}
          </button>
          <button type="button" class="btn btn-danger" :disabled="busy || selectedIds.length === 0" @click="openDelete" style="display: none;">
            {{ $t("common.delete") }}
          </button>
        </div>
        <div class="toolbar-group">
          <div class="search-group">
            <input v-model="keyword" class="input search-input" type="search"
              :placeholder="$t('files.table.searchPlaceholder')" @keyup.enter="applySearch" @keyup.esc="clearSearch" />
            <button type="button" class="btn search-btn" @click="applySearch">
              {{ $t("common.search") }}
            </button>
          </div>
        </div>
      </div>

      <div class="browser-location">
        <div class="crumbs">
          <template v-for="(node, index) in stack" :key="node.id || 'root'">
            <button v-if="index < stack.length - 1" type="button" class="crumb" @click="goTo(index)">
              {{ index === 0 ? $t("files.rootDir") : node.name }}
            </button>
            <span v-else class="crumb current">{{ index === 0 ? $t("files.rootDir") : node.name }}</span>
            <span v-if="index < stack.length - 1" class="separator">/</span>
          </template>
        </div>
      </div>

      <div v-if="error" class="notice">{{ error }}</div>
      <div v-else-if="notice" class="notice">{{ notice }}</div>

      <DataTable v-model="selectedIds" class="table-body" :columns="visibleColumns" :rows="items" :loading="loading"
        :row-class="rowClass" :empty-text="key ? $t('files.table.emptyFiltered') : $t('files.currentEmpty')"
        @row-click="toggle" @row-dblclick="onRowDblclick">
        <template #cell-name="{ row }">
          <span class="file-mark" :class="row.type === FILE_TYPE.DIR ? 'dir' : 'doc'">
            <AppIcon :name="fileIconName(row)" />
          </span>
          <span class="file-name">{{ row.name }}</span>
        </template>
        <template #cell-type="{ row }">
          {{ row.type === FILE_TYPE.DIR ? $t("files.folder") : $t("files.file") }}
        </template>
        <template #cell-size="{ row }">
          {{ row.type === FILE_TYPE.DIR ? "—" : formatSize(row.size) }}
        </template>
        <template #cell-modified="{ row }">{{ formatTime(row) }}</template>
      </DataTable>

      <div class="toolbar table-footer">
        <div class="toolbar-group">
          <span class="toolbar-text">
            {{ $t("files.table.summary", { total, selected: selectedIds.length }) }}
          </span>
          <div class="pager">
            <button type="button" class="btn" :disabled="!canPrev || loading" @click="changePage(-1)">
              {{ $t("files.prevPage") }}
            </button>
            <span class="pager-text">
              {{ $t("files.table.pageInfo", { page, pages: totalPages }) }}
            </span>
            <button type="button" class="btn" :disabled="!canNext || loading" @click="changePage(1)">
              {{ $t("files.nextPage") }}
            </button>
          </div>
        </div>
        <div class="footer-tools">
          <ColumnSettings v-model:open="columnPanelOpen" :columns="columns" :visible-count="visibleColumns.length"
            :title="$t('files.table.columns')" :auto-label="$t('files.table.columnAuto')"
            :reset-label="$t('files.table.columnReset')" @toggle="toggleColumn" @move="moveColumn"
            @width="setColumnWidth" @reset="resetColumns" />
        </div>
      </div>

      <div v-if="dialog" class="dialog-mask" @click.self="closeDialog">
        <div class="dialog">
          <h3 class="dialog-title">{{ dialog.title }}</h3>
          <p v-if="dialog.mode === 'delete'" class="dialog-text">
            {{ $t("files.remote.deleteConfirm", { count: selectedIds.length }) }}
          </p>
          <input v-else v-model="dialogValue" class="dialog-input" :placeholder="dialog.mode === 'create'
            ? $t('files.folderNamePlaceholder')
            : $t('files.newNamePlaceholder')
            " @keyup.enter="confirmDialog" />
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

      <div v-if="unknown" class="dialog-mask" @click.self="closeUnknown">
        <div class="dialog">
          <h3 class="dialog-title">{{ $t("files.remote.unknownTitle") }}</h3>
          <p class="dialog-text">{{ $t("files.remote.unknownMessage", { name: unknown.row.name }) }}</p>
          <div class="dialog-actions">
            <button type="button" class="btn" :disabled="unknownBusy" @click="closeUnknown">
              {{ $t("common.cancel") }}
            </button>
            <button type="button" class="btn btn-primary" :disabled="unknownBusy" @click="openWithSystem">
              {{ unknownBusy ? $t("files.remote.opening") : $t("files.remote.openWithSystem") }}
            </button>
          </div>
        </div>
      </div>

      <FilePreviewOverlay :viewer="viewer" :viewer-images="viewerImages" :viewer-audios="viewerAudios" :viewer-src="viewerSrc"
        :text-content="textContent" :text-name="textName" :text-loading="textLoading" @close="closeViewer" />
    </template>
  </PageShell>
</template>
