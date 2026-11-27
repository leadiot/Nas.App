/**
 * 私密空间视图：桌面端为表格，移动端渲染原生列表（RemoteSpaceView）。
 * 口令卡片两端共用 SecretLockCard。
 */
<script setup>
import { onMounted, ref } from "vue";
import ColumnSettings from "@/components/ColumnSettings.vue";
import DataTable from "@/components/DataTable.vue";
import PageShell from "@/components/PageShell.vue";
import RemoteSpaceView from "@/views/remote/RemoteSpaceView.vue";
import SecretLockCard from "@/views/remote/SecretLockCard.vue";
import { useRemoteExplorer } from "@/composables/useRemoteExplorer";
import { isMobile } from "@/platform";
import { FILE_TYPE } from "@/enums";

const mobile = isMobile();
const locked = ref(true);
const token = ref("");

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

function rowClass(row) {
  return row.type === FILE_TYPE.DIR ? "clickable" : "";
}

onMounted(async () => {
  if (!mobile) {
    await loadColumns();
  }
});

function onUnlocked(value) {
  token.value = value;
  locked.value = false;
  if (!mobile) {
    reset();
  }
}

function lock() {
  token.value = "";
  locked.value = true;
}
</script>

<template>
  <template v-if="mobile">
    <SecretLockCard v-if="locked" @unlocked="onUnlocked" />
    <RemoteSpaceView v-else space="secret" :secret="token" @unauthorized="lock" @lock="lock" />
  </template>

  <PageShell v-else fill :title="$t('files.private.title')" :description="$t('files.private.description')">
    <SecretLockCard v-if="locked" @unlocked="onUnlocked" />

    <template v-else>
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
          <button type="button" class="btn" @click="lock">
            {{ $t("files.private.lock") }}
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
        :row-class="rowClass" :empty-text="key ? $t('files.table.emptyFiltered') : $t('files.currentEmpty')"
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
    </template>
  </PageShell>
</template>
