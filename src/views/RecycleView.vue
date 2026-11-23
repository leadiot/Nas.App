/**
* 回收站视图
*/
<script setup>
import { onBeforeUnmount, onMounted, ref } from "vue";
import ColumnSettings from "@/components/ColumnSettings.vue";
import DataTable from "@/components/DataTable.vue";
import PageShell from "@/components/PageShell.vue";
import { remoteList, trashClear, trashRestore } from "@/api";
import { useColumnSettings } from "@/composables/useColumnSettings";
import { useTable } from "@/composables/useTable";
import { useTableExport } from "@/composables/useTableExport";
import { t } from "@/i18n";
import { FILE_TYPE, PAGE } from "@/enums";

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
    label: "files.recycle.deletedAt",
    width: 180,
    value: (row) => formatTime(row),
  },
];

const {
  columns,
  visibleColumns,
  load: loadColumns,
  toggle: toggleColumn,
  move: moveColumn,
  setWidth: setColumnWidth,
  reset: resetColumns,
} = useColumnSettings("recycle.columns", COLUMN_DEFAULTS);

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

function errorText(e) {
  return e instanceof Error ? e.message : String(e);
}

async function restore() {
  if (selectedIds.value.length === 0) {
    error.value = t("files.recycle.selectRestore");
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
  const tip =
    selectedIds.value.length === 0
      ? t("files.recycle.confirmClearAll")
      : t("files.recycle.confirmClearSelected");
  if (!window.confirm(tip)) {
    return;
  }

  try {
    await trashClear(selectedIds.value);
    await load();
  } catch (e) {
    error.value = errorText(e);
  }
}

function formatSize(size) {
  const value = Number(size ?? 0);
  if (!value) {
    return "—";
  }

  const units = ["B", "KB", "MB", "GB", "TB"];
  let result = value;
  let index = 0;
  while (result >= 1024 && index < units.length - 1) {
    result /= 1024;
    index += 1;
  }

  return `${result.toFixed(index === 0 ? 0 : 1)} ${units[index]}`;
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
  prefix: "recycle",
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
      notice.value = t("files.recycle.exported", { path });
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
  <PageShell fill :title="$t('files.recycle.title')" :description="$t('files.recycle.description')">
    <div class="toolbar">
      <div class="toolbar-group">
        <button type="button" class="btn" :disabled="loading" @click="restore">
          {{ $t("files.recycle.restoreSelected") }}
        </button>
        <button type="button" class="btn" :disabled="loading" @click="clear">
          {{ $t("files.recycle.clear") }}
        </button>
      </div>
      <div class="toolbar-group">
        <div class="search-group">
          <input v-model="keyword" class="input search-input" type="search"
            :placeholder="$t('files.recycle.searchPlaceholder')" @keyup.enter="applySearch" @keyup.esc="clearSearch" />
          <button type="button" class="btn search-btn" @click="applySearch">
            {{ $t("common.search") }}
          </button>
        </div>
      </div>
    </div>

    <div v-if="error" class="notice">{{ error }}</div>
    <div v-else-if="notice" class="notice">{{ notice }}</div>

    <DataTable v-model="selectedIds" class="table-body" :columns="visibleColumns" :rows="items"
      :loading="loading" :empty-text="key ? $t('files.recycle.emptyFiltered') : $t('files.recycle.empty')
        ">
      <template #cell-name="{ row }">
        <span class="file-mark" :class="row.type === FILE_TYPE.DIR ? 'dir' : 'doc'">
          {{ row.type === FILE_TYPE.DIR ? "D" : "F" }}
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
    </DataTable>

    <div class="toolbar table-footer">
      <div class="toolbar-group">
        <span class="toolbar-text">
          {{
            $t("files.recycle.summary", {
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
            {{ $t("files.recycle.pageInfo", { page, pages: totalPages }) }}
          </span>
          <button type="button" class="btn" :disabled="!canNext || loading" @click="changePage(1)">
            {{ $t("files.nextPage") }}
          </button>
        </div>
      </div>
      <div class="footer-tools">
        <div class="tool-menu">
          <button type="button" class="icon-btn" :title="$t('files.recycle.export')"
            :aria-label="$t('files.recycle.export')" :disabled="items.length === 0 || exporting"
            @click="toggleExportMenu">
            <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"
              stroke-linejoin="round" aria-hidden="true">
              <path d="M8 2v8" />
              <path d="M4.5 6.5 8 10l3.5-3.5" />
              <path d="M3 13h10" />
            </svg>
          </button>
          <div v-if="exportMenuOpen" class="tool-popover export-menu">
            <button type="button" class="menu-item" @click="pickExport('csv')">
              {{ $t("files.recycle.exportCsv") }}
            </button>
            <button type="button" class="menu-item" @click="pickExport('json')">
              {{ $t("files.recycle.exportJson") }}
            </button>
          </div>
        </div>
        <ColumnSettings v-model:open="columnPanelOpen" :columns="columns" :visible-count="visibleColumns.length"
          :title="$t('files.recycle.columns')" :auto-label="$t('files.recycle.columnAuto')"
          :reset-label="$t('files.recycle.columnReset')" @toggle="toggleColumn" @move="moveColumn"
          @width="setColumnWidth" @reset="resetColumns" />
      </div>
    </div>
  </PageShell>
</template>

<style scoped>
.toolbar-group {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.search-group {
  gap: 0;
}

.search-input {
  width: 120px;
  border-top-right-radius: 0;
  border-bottom-right-radius: 0;
}

.search-input:focus {
  position: relative;
  z-index: 1;
}

.search-btn {
  margin-left: -1px;
  border-top-left-radius: 0;
  border-bottom-left-radius: 0;
}

.table-body {
  flex: 1;
  min-height: 200px;
}

.table-footer {
  padding-top: 2px;
}

.footer-tools {
  display: flex;
  align-items: center;
  gap: 8px;
}

.export-menu {
  min-width: 150px;
  padding: 4px;
}

.menu-item {
  display: block;
  width: 100%;
  padding: 6px 10px;
  border: 0;
  border-radius: 4px;
  background: none;
  color: var(--text-soft);
  font-size: 13px;
  text-align: left;
  cursor: pointer;
}

.menu-item:hover {
  background: var(--border);
  color: var(--text);
}
</style>
