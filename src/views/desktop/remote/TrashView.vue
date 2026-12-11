/**
 * 回收站（桌面端）：表格浏览、恢复选中、清空与导出。
 */
<script setup>
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import ColumnSettings from "@/components/ColumnSettings.vue";
import DataTable from "@/components/DataTable.vue";
import DialogShell from "@/components/DialogShell.vue";
import FilePreviewOverlay from "@/components/FilePreviewOverlay.vue";
import PageShell from "@/components/PageShell.vue";
import { remoteList, remoteMediaUrl, remoteOpen, remoteText, trashClear, trashRestore } from "@/api";
import { useColumnSettings } from "@/composables/useColumnSettings";
import { useFilePreview } from "@/composables/useFilePreview";
import { useTable } from "@/composables/useTable";
import { useTableExport } from "@/composables/useTableExport";
import { t } from "@/i18n";
import { FILE_TYPE, PAGE } from "@/enums";
import { errorText, formatSize } from "@/utils/format";
import { fileIconName } from "@/utils/fileIcon";
import { mediaKind } from "@/utils/media";

const {
  items,
  total,
  totalPages,
  page,
  canPrev,
  canNext,
  loading,
  error,
  selectedIds,
  load,
  changePage,
  search: reloadFirstPage,
} = useTable({
  fetcher: ({ page: current, limit }) =>
    remoteList("trash", "", current, limit, "", key.value),
  pageSize: PAGE.SIZE,
});

// 关键字由后端检索，切换分页时沿用当前条件
const keyword = ref("");
const key = ref("");
const notice = ref("");

// 文件预览弹层（与公共空间 PublicView 一致）：回收站为远端文件，行标识用 id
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

// 行内「详情」弹层：展示回收站记录的名称、路径、类型、大小与删除时间
const detail = ref(null);

// 清空确认弹层：未选中时清空全部，选中后只清空选中项
const clearOpen = ref(false);
const clearing = ref(false);
const clearTip = computed(() =>
  selectedIds.value.length === 0
    ? t("files.trash.confirmClearAll")
    : t("files.trash.confirmClearSelected"),
);

async function onRowDblclick(row) {
  if (row.type === FILE_TYPE.DIR) {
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

// 列配置：顺序、显隐、宽度由 useColumnSettings 管理并持久化
const COLUMN_DEFAULTS = [
  {
    key: "name",
    label: "common.name",
    width: 0,
    class: "cell-name",
    value: (row) => row.name,
  },
  {
    key: "type",
    label: "common.type",
    width: 110,
    value: (row) =>
      row.type === FILE_TYPE.DIR ? t("files.folder") : t("files.file"),
  },
  {
    key: "size",
    label: "common.size",
    width: 110,
    value: (row) => (row.type === FILE_TYPE.DIR ? "" : formatSize(row.size)),
  },
  {
    key: "deletedAt",
    label: "files.trash.deletedAt",
    width: 180,
    value: (row) => formatTime(row),
  },
  { key: "actions", label: "common.actions", width: 100, class: "col-actions" },
];

const {
  columns,
  visibleColumns,
  load: loadColumns,
  toggle: toggleColumn,
  move: moveColumn,
  setWidth: setColumnWidth,
  reset: resetColumns,
} = useColumnSettings("trash.columns", COLUMN_DEFAULTS);

const columnPanelOpen = ref(false);
const exportMenuOpen = ref(false);

function toggleExportMenu() {
  exportMenuOpen.value = !exportMenuOpen.value;
  columnPanelOpen.value = false;
}

function pickExport(format) {
  exportMenuOpen.value = false;
  exportList(format);
}

function closeMenusOnOutsideClick(event) {
  if (!event.target.closest(".footer-tools")) {
    exportMenuOpen.value = false;
    columnPanelOpen.value = false;
  }
}

function applySearch() {
  key.value = keyword.value.trim();
  reloadFirstPage();
}

function clearSearch() {
  if (!keyword.value && !key.value) {
    return;
  }

  keyword.value = "";
  key.value = "";
  reloadFirstPage();
}

async function restore() {
  if (selectedIds.value.length === 0) {
    error.value = t("files.trash.selectRestore");
    return;
  }

  try {
    await trashRestore(selectedIds.value);
    await load();
  } catch (e) {
    error.value = errorText(e);
  }
}

async function clear() {
  if (clearing.value) {
    return;
  }

  clearing.value = true;
  try {
    await trashClear(selectedIds.value);
    clearOpen.value = false;
    await load();
  } catch (e) {
    error.value = errorText(e);
    clearOpen.value = false;
  } finally {
    clearing.value = false;
  }
}

function formatTime(item) {
  if (item.updateTimes) {
    return item.updateTimes;
  }
  if (!item.updateTime) {
    return "—";
  }

  return new Date(Number(item.updateTime) * 1000).toLocaleString();
}

const { exporting, exportList: runExport } = useTableExport({
  rows: items,
  columns: visibleColumns,
  prefix: "trash",
});

async function exportList(format) {
  if (exporting.value || items.value.length === 0) {
    return;
  }

  error.value = "";
  notice.value = "";

  try {
    const path = await runExport(format);
    if (path) {
      notice.value = t("files.trash.exported", { path });
    }
  } catch (e) {
    error.value = errorText(e);
  }
}

onMounted(async () => {
  document.addEventListener("click", closeMenusOnOutsideClick);
  await loadColumns();
  await load();
});

onBeforeUnmount(() => {
  document.removeEventListener("click", closeMenusOnOutsideClick);
});
</script>

<template>
  <PageShell fill :title="$t('files.trash.title')" :description="$t('files.trash.description')">
    <div class="toolbar">
      <div class="toolbar-group">
        <button type="button" class="btn" :disabled="loading" @click="load">
          {{ $t("common.refresh") }}
        </button>
        <button type="button" class="btn btn-primary" :disabled="loading" @click="restore">
          {{ $t("files.trash.restoreSelected") }}
        </button>
        <button type="button" class="btn btn-danger" :disabled="loading" @click="clearOpen = true">
          {{ $t("files.trash.clear") }}
        </button>
      </div>
      <div class="toolbar-group">
        <div class="search-group">
          <input v-model="keyword" class="input search-input" type="search"
            :placeholder="$t('files.trash.searchPlaceholder')" @keyup.enter="applySearch" @keyup.esc="clearSearch" />
          <button type="button" class="btn search-btn" @click="applySearch">
            {{ $t("common.search") }}
          </button>
        </div>
      </div>
    </div>

    <div v-if="error" class="notice">{{ error }}</div>
    <div v-else-if="notice" class="notice">{{ notice }}</div>

    <DataTable v-model="selectedIds" class="table-body" :columns="visibleColumns" :rows="items"
      :loading="loading" :empty-text="key ? $t('files.trash.emptyFiltered') : $t('files.trash.empty')
        " @row-dblclick="onRowDblclick">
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
      <template #cell-deletedAt="{ row }">{{ formatTime(row) }}</template>
      <template #cell-actions="{ row }">
        <div class="row-actions">
          <button type="button" class="btn" @click.stop="detail = row">
            {{ $t("files.remote.detail") }}
          </button>
        </div>
      </template>
    </DataTable>

    <div class="toolbar table-footer">
      <div class="toolbar-group">
        <span class="toolbar-text">
          {{
            $t("files.trash.summary", {
              total,
              selected: selectedIds.length,
            })
          }}
        </span>
        <div class="pager">
          <button type="button" class="btn" :disabled="!canPrev || loading" @click="changePage(-1)">
            {{ $t("files.prevPage") }}
          </button>
          <span class="pager-text">
            {{ $t("files.trash.pageInfo", { page, pages: totalPages }) }}
          </span>
          <button type="button" class="btn" :disabled="!canNext || loading" @click="changePage(1)">
            {{ $t("files.nextPage") }}
          </button>
        </div>
      </div>
      <div class="footer-tools">
        <div class="tool-menu">
          <button type="button" class="icon-btn" :title="$t('files.trash.export')"
            :aria-label="$t('files.trash.export')" :disabled="items.length === 0 || exporting"
            @click="toggleExportMenu">
            <AppIcon name="download" />
          </button>
          <div v-if="exportMenuOpen" class="tool-popover export-menu">
            <button type="button" class="menu-item" @click="pickExport('csv')">
              {{ $t("files.trash.exportCsv") }}
            </button>
            <button type="button" class="menu-item" @click="pickExport('json')">
              {{ $t("files.trash.exportJson") }}
            </button>
          </div>
        </div>
        <ColumnSettings v-model:open="columnPanelOpen" :columns="columns" :visible-count="visibleColumns.length"
          :title="$t('files.trash.columns')" :auto-label="$t('files.trash.columnAuto')"
          :reset-label="$t('files.trash.columnReset')" @toggle="toggleColumn" @move="moveColumn"
          @width="setColumnWidth" @reset="resetColumns" />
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

    <DialogShell :open="clearOpen" :title="$t('files.trash.clear')" @close="clearOpen = false">
      <p class="dialog-text">{{ clearTip }}</p>
      <template #actions>
        <button type="button" class="btn" :disabled="clearing" @click="clearOpen = false">
          {{ $t("common.cancel") }}
        </button>
        <button type="button" class="btn btn-danger" :disabled="clearing" @click="clear">
          {{ $t("files.trash.clear") }}
        </button>
      </template>
    </DialogShell>

    <DialogShell :open="!!detail" :title="$t('files.remote.detail')" @close="detail = null">
      <dl class="detail-list">
        <dt>{{ $t("common.name") }}</dt>
        <dd>{{ detail?.name || "—" }}</dd>
        <dt>{{ $t("common.path") }}</dt>
        <dd>{{ detail?.path || "—" }}</dd>
        <dt>{{ $t("common.type") }}</dt>
        <dd>{{ detail?.type === FILE_TYPE.DIR ? $t("files.folder") : $t("files.file") }}</dd>
        <dt>{{ $t("common.size") }}</dt>
        <dd>{{ detail?.type === FILE_TYPE.DIR ? "—" : formatSize(detail?.size) }}</dd>
        <dt>{{ $t("files.trash.deletedAt") }}</dt>
        <dd>{{ detail ? formatTime(detail) : "—" }}</dd>
      </dl>
      <template #actions>
        <button type="button" class="btn" @click="detail = null">
          {{ $t("common.close") }}
        </button>
      </template>
    </DialogShell>

    <FilePreviewOverlay :viewer="viewer" :viewer-images="viewerImages" :viewer-audios="viewerAudios" :viewer-src="viewerSrc"
      :text-content="textContent" :text-name="textName" :text-loading="textLoading" @close="closeViewer" />
  </PageShell>
</template>

<style scoped>
/* 详情弹层沿用日志详情的两列键值排版 */
.detail-list {
  display: grid;
  grid-template-columns: 88px 1fr;
  gap: 8px 12px;
  min-height: 0;
  margin: 0;
  overflow-y: auto;
  font-size: 13px;
}

.detail-list dt {
  color: var(--muted);
}

.detail-list dd {
  margin: 0;
  color: var(--text-soft);
  word-break: break-all;
}
</style>
