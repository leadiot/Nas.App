/**
 * 私密空间（桌面端）：口令解锁后以表格浏览。
 */
<script setup>
import ScBreadcrumb from "@/components/ScBreadcrumb.vue";
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import ColumnSettings from "@/components/ColumnSettings.vue";
import ScTable from "@/components/ScTable.vue";
import ScIcon from "@/components/ScIcon.vue";
import FilePreviewOverlay from "@/components/FilePreviewOverlay.vue";
import ScPage from "@/components/ScPage.vue";
import ScPopupMenu from "@/components/ScPopupMenu.vue";
import SecretLockCard from "@/views/desktop/remote/SecretLockCard.vue";
import FileMetaDialog from "@/views/desktop/file/FileMetaDialog.vue";
import { fileMetaCaps } from "@/composables/useFileMeta";
import { useFileMetaWindow } from "@/composables/useFileMetaWindow";
import { remoteMediaUrl, remoteOpen, remoteText, secretClearOpenCache, secretTicket } from "@/api";
import { SPACE_LABEL_KEY, useRemoteExplorer } from "@/composables/useRemoteExplorer";
import { useRemoteUpload } from "@/composables/useRemoteUpload";
import { useRemoteMove } from "@/composables/useRemoteMove";
import MoveTargetDialog from "@/views/common/MoveTargetDialog.vue";
import { useFilePreview } from "@/composables/useFilePreview";
import { t } from "@/i18n";
import { FILE_TYPE } from "@/enums";
import { errorText } from "@/utils/format";
import { fileIconName } from "@/utils/fileIcon";
import { mediaKind } from "@/utils/media";
import { usePageToast } from "@/composables/useToast";

const locked = ref(true);
const token = ref("");
const tickets = ref(new Map());
let expireTimer = null;
const space = "secret";

// 按需签发短票，仅保存在内存；锁屏或到期即清空。
async function ensureTicket(id) {
  const key = String(id);
  const cached = tickets.value.get(key);
  if (cached) return cached;
  if (!token.value) throw new Error("私密空间未解锁");
  const reply = await secretTicket([key], token.value);
  const ticket = reply?.tickets?.[key];
  if (!ticket) throw new Error("无法获取私密文件访问凭据");
  tickets.value = new Map(tickets.value).set(key, ticket);
  return ticket;
}

const {
  stack,
  current,
  canGoUp,
  canCreate,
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
  space,
  secret: () => token.value,
  onUnauthorized: () => lock(),
  allowRootCreate: true,
  extraColumns: [
    { key: "actions", label: "common.field.actions", width: 96, class: "col-actions" },
  ],
});

const { uploading, uploadStatus, clearStatus, onUpload } = useRemoteUpload(
  space,
  () => token.value,
  {
    canUpload: () => !locked.value,
    onError: (message) => { error.value = message; },
    onSuccess: load,
  },
);

const {
  busy: moveBusy,
  moveOpen,
  dirs: moveDirs,
  targetId: moveTargetId,
  loadingDirs: moveLoadingDirs,
  requestMove,
  confirmMove,
  closeMove,
  dirLabel: moveDirLabel,
} = useRemoteMove(space, () => token.value, {
  getSelectedIds: () => [...selectedIds.value],
  onError: (message) => { error.value = message; },
  onSuccess: async () => {
    notice.value = t("files.remote.moveSuccess");
    await load();
  },
  onUnauthorized: () => lock(),
});

usePageToast({ error, notice });

const columnPanelOpen = ref(false);

// 文件级标签与备注（私密空间按解锁状态同样可用）
const { metaIds, metaName, tagsOpen, remarkOpen, openMetaWindow } = useFileMetaWindow();

function openMeta(row, mode) {
  openMetaWindow([row.id], row.name, mode);
}

function openBatchMeta() {
  const ids = items.value
    .filter((row) => selectedIds.value.includes(row.id) && row.type !== FILE_TYPE.DIR)
    .map((row) => String(row.id));
  openMetaWindow(ids, "", "tags");
}

// 桌面宽屏保留完整层级、不折叠（任意一级均可点击回跳）；首级显示空间名
const crumbItems = computed(() => stack.value.map((node, index) => ({
  label: index === 0 ? t(SPACE_LABEL_KEY[space] ?? "common.space.root") : node.name,
  index,
  current: index === stack.value.length - 1,
})));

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
  resolveUrl: async (row) => remoteMediaUrl(row.id, await ensureTicket(row.id)),
  loadTextContent: async (row) => remoteText(row.id, await ensureTicket(row.id)),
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
    await remoteOpen(unknown.value.row.id, unknown.value.row.name, await ensureTicket(unknown.value.row.id));
    unknown.value = null;
  } catch (e) {
    error.value = errorText(e);
    unknown.value = null;
  } finally {
    unknownBusy.value = false;
  }
}

function rowClass(row) {
  return row.type === FILE_TYPE.DIR ? "is-clickable" : "";
}

onMounted(async () => {
  await loadColumns();
});

function onUnlocked(value, expireIn = 600) {
  token.value = value;
  tickets.value = new Map();
  locked.value = false;
  if (expireTimer) clearTimeout(expireTimer);
  expireTimer = setTimeout(() => lock(), Math.max(1, Number(expireIn) || 600) * 1000);
  reset();
}

const moreItems = [{ key: "lock", labelKey: "files.private.lock" }];
function onMore(key) {
  if (key === "lock") lock();
}
function lock() {
  if (expireTimer) {
    clearTimeout(expireTimer);
    expireTimer = null;
  }
  token.value = "";
  tickets.value = new Map();
  selectedIds.value = [];
  unknown.value = null;
  clearStatus();
  closeViewer();
  locked.value = true;
  secretClearOpenCache().catch(() => {});
}

onBeforeUnmount(() => {
  if (expireTimer) clearTimeout(expireTimer);
  secretClearOpenCache().catch(() => {});
});
</script>

<template>
  <ScPage fill :title="$t('common.space.secret')" :description="$t('files.private.description')">
    <template #actions>
      <template v-if="!locked">
        <ScInputGroup>
          <input v-model="keyword" class="input" type="search"
            :placeholder="$t('files.table.searchPlaceholder')" @keyup.enter="applySearch" @keyup.esc="clearSearch" />
          <ScButton @click="applySearch">
            {{ $t("common.action.search") }}
          </ScButton>
        </ScInputGroup>
        <ScButton icon :title="$t('common.action.refresh')" :aria-label="$t('common.action.refresh')" :disabled="loading" @click="load">
          <ScIcon name="refresh" />
        </ScButton>
        <ScPopupMenu :items="moreItems" align="end" @select="onMore" />
      </template>
    </template>

    <SecretLockCard v-if="locked" @unlocked="onUnlocked" />

    <template v-else>
      <div class="toolbar">
        <div class="toolbar-group">
          <ScButton :disabled="!canGoUp || loading" @click="goUp">
            {{ $t("common.action.up") }}
          </ScButton>
          <ScButton type="primary" :disabled="busy || !canCreate" @click="openCreate">
            {{ $t("files.action.newFolder") }}
          </ScButton>
          <ScButton :disabled="busy || uploading" @click="onUpload(current.value.id)">
            {{ $t("common.action.upload") }}
          </ScButton>
          <ScButton :disabled="busy || moveBusy || selectedIds.length === 0" @click="requestMove">
            {{ $t("files.remote.move") }}
          </ScButton>
          <span v-if="uploadStatus" class="toolbar-text">{{ uploadStatus }}</span>
          <ScButton v-if="fileMetaCaps.tags && selectedIds.length" :disabled="busy" @click="openBatchMeta">
            {{ $t("files.meta.addTag") }}
          </ScButton>
          <!-- 重命名/删除入口临时隐藏：待产品确认后移除 v-if 即可恢复，对话框逻辑保留 -->
          <ScButton :disabled="busy || selectedIds.length !== 1" @click="openRename" v-if="false">
            {{ $t("common.action.rename") }}
          </ScButton>
          <ScButton type="danger" :disabled="busy || selectedIds.length === 0" @click="openDelete" v-if="false">
            {{ $t("common.action.delete") }}
          </ScButton>
        </div>
      </div>

      <div class="path-nav">
        <ScBreadcrumb :items="crumbItems" :max-items="0" @select="goTo" />
      </div>

      <ScTable v-model="selectedIds" class="table-body" :columns="visibleColumns" :rows="items" :loading="loading"
        :row-class="rowClass" :empty-text="key ? $t('files.table.emptyFiltered') : $t('files.list.empty')"
        @row-click="toggle" @row-dblclick="onRowDblclick">
        <template #cell-name="{ row }">
          <span class="file-mark" :class="row.type === FILE_TYPE.DIR ? 'dir' : 'doc'">
            <ScIcon :name="fileIconName(row)" />
          </span>
          <span class="file-name">{{ row.label || row.name }}</span>
        </template>
        <template #cell-type="{ row }">
          {{ row.type === FILE_TYPE.DIR ? $t("common.resource.folder") : $t("common.resource.file") }}
        </template>
        <template #cell-size="{ row }">
          {{ row.type === FILE_TYPE.DIR ? "—" : formatSize(row.size) }}
        </template>
        <template #cell-modified="{ row }">{{ formatTime(row) }}</template>
        <template #cell-actions="{ row }">
          <div v-if="row.type !== FILE_TYPE.DIR" class="row-actions">
            <ScButton v-if="fileMetaCaps.tags" icon :title="$t('files.meta.tagsTitle')"
              :aria-label="$t('files.meta.tagsTitle')" @click.stop="openMeta(row, 'tags')">
              <ScIcon name="label" />
            </ScButton>
            <ScButton v-if="fileMetaCaps.remark" icon :title="$t('files.meta.remarkTitle')"
              :aria-label="$t('files.meta.remarkTitle')" @click.stop="openMeta(row, 'remark')">
              <ScIcon name="description" />
            </ScButton>
          </div>
        </template>
      </ScTable>

      <div class="toolbar table-footer">
        <div class="toolbar-group">
          <span class="toolbar-text">
            {{ $t("files.table.summary", { total, selected: selectedIds.length }) }}
          </span>
          <div class="pager">
            <ScButton :disabled="!canPrev || loading" @click="changePage(-1)">
              {{ $t("files.list.prevPage") }}
            </ScButton>
            <span class="pager-text">
              {{ $t("files.table.pageInfo", { page, pages: totalPages }) }}
            </span>
            <ScButton :disabled="!canNext || loading" @click="changePage(1)">
              {{ $t("files.list.nextPage") }}
            </ScButton>
          </div>
        </div>
        <div class="footer-tools">
          <ColumnSettings v-model:open="columnPanelOpen" :columns="columns" :visible-count="visibleColumns.length"
            :title="$t('files.table.columns')" :auto-label="$t('files.table.columnAuto')"
            :reset-label="$t('files.table.columnReset')" @toggle="toggleColumn" @move="moveColumn"
            @width="setColumnWidth" @reset="resetColumns" />
        </div>
      </div>

      <ScDialog :open="!!dialog" :title="dialog?.title || ''" @close="closeDialog">
        <p v-if="dialog.mode === 'delete'" class="dialog-text">
          {{ $t("files.remote.deleteConfirm", { count: selectedIds.length }) }}
        </p>
        <input v-else v-model="dialogValue" class="dialog-input" :placeholder="dialog.mode === 'create'
          ? $t('files.field.folderNamePlaceholder')
          : $t('files.field.newNamePlaceholder')
          " @keyup.enter="confirmDialog" />
        <template #actions>
          <ScButton :disabled="busy" @click="closeDialog">
            {{ $t("common.action.cancel") }}
          </ScButton>
          <ScButton type="danger" :disabled="busy" @click="confirmDialog">
            {{ dialog.confirmText }}
          </ScButton>
        </template>
      </ScDialog>

      <ScDialog :open="!!unknown" :title='$t("files.remote.unknownTitle")' @close="closeUnknown">
        <p class="dialog-text">{{ $t("files.remote.unknownMessage", { name: unknown.row.name }) }}</p>
        <template #actions>
          <ScButton :disabled="unknownBusy" @click="closeUnknown">
            {{ $t("common.action.cancel") }}
          </ScButton>
          <ScButton type="primary" :disabled="unknownBusy" @click="openWithSystem">
            {{ unknownBusy ? $t("files.remote.opening") : $t("files.remote.openWithSystem") }}
          </ScButton>
        </template>
      </ScDialog>

      <FilePreviewOverlay :viewer="viewer" :viewer-images="viewerImages" :viewer-audios="viewerAudios" :viewer-src="viewerSrc"
        :text-content="textContent" :text-name="textName" :text-loading="textLoading" @close="closeViewer" @delete="load" />
      <MoveTargetDialog v-model:target-id="moveTargetId" :open="moveOpen" :busy="moveBusy"
        :loading="moveLoadingDirs" :dirs="moveDirs" :dir-label="moveDirLabel"
        @confirm="confirmMove" @close="closeMove" />
      <FileMetaDialog v-model:open="tagsOpen" mode="tags" :res-ids="metaIds" :file-name="metaName" @changed="load" />
      <FileMetaDialog v-model:open="remarkOpen" mode="remark" :res-ids="metaIds" :file-name="metaName" @changed="load" />
    </template>
  </ScPage>
</template>
