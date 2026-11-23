/**
 * 设备空间视图
 */
<script setup>
import { onMounted, ref } from "vue";
import ColumnSettings from "@/components/ColumnSettings.vue";
import DataTable from "@/components/DataTable.vue";
import PageShell from "@/components/PageShell.vue";
import { useRemoteExplorer } from "@/composables/useRemoteExplorer";
import { FILE_TYPE } from "@/enums";

const {
  crumbs,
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
  selectedItems,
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
  download,
  formatSize,
  formatTime,
} = useRemoteExplorer({ space: "devices" });

const columnPanelOpen = ref(false);

function rowClass(row) {
  return row.type === FILE_TYPE.DIR ? "clickable" : "";
}

onMounted(async () => {
  await loadColumns();
  await load();
});
</script>

<template>
  <PageShell fill :title="$t('files.remote.devices')" :description="$t('files.remote.description')">
    <div class="crumbs">
      <template v-for="(node, index) in crumbs" :key="node.gap ? 'gap' : node.id || 'root'">
        <span v-if="index > 0" class="crumb-sep">/</span>
        <span v-if="node.gap" class="crumb-sep">…</span>
        <button v-else type="button" class="crumb" :class="{ current: node.current }" @click="goTo(node.index)">
          {{ node.index === 0 ? $t("files.rootDir") : node.name }}
        </button>
      </template>
    </div>

    <div class="toolbar">
      <div class="toolbar-group">
        <button type="button" class="btn" :disabled="!canGoUp || loading" @click="goUp">
          {{ $t("common.up") }}
        </button>
        <button type="button" class="btn" :disabled="busy" @click="openCreate">
          {{ $t("files.newFolder") }}
        </button>
        <button type="button" class="btn" :disabled="busy || selectedIds.length !== 1" @click="openRename">
          {{ $t("common.rename") }}
        </button>
        <button type="button" class="btn" :disabled="busy || selectedIds.length === 0" @click="openDelete">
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

    <div v-if="error" class="notice">{{ error }}</div>
    <div v-else-if="notice" class="notice">{{ notice }}</div>

    <DataTable v-model="selectedIds" class="table-body" :columns="visibleColumns" :rows="items" :loading="loading"
      :row-class="rowClass"
      :empty-text="key ? $t('files.table.emptyFiltered') : $t('files.currentEmpty')"
      @row-click="toggle" @row-dblclick="enter">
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
        <button type="button" class="icon-btn" :title="$t('common.download')" :aria-label="$t('common.download')"
          :disabled="busy || selectedIds.length !== 1 || selectedItems[0]?.type === FILE_TYPE.DIR" @click="download">
          <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"
            stroke-linejoin="round" aria-hidden="true">
            <path d="M8 2v8" />
            <path d="M4.5 6.5 8 10l3.5-3.5" />
            <path d="M3 13h10" />
          </svg>
        </button>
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
</style>
