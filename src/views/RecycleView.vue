/**
 * 回收站视图
 */
<script setup>
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { save } from "@tauri-apps/plugin-dialog";
import PageShell from "@/components/PageShell.vue";
import {
  getSetting,
  remoteList,
  setSetting,
  textWrite,
  trashClear,
  trashRestore,
} from "@/api";
import { useTable } from "@/composables/useTable";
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
} = useTable({
  fetcher: ({ page: current, limit }) => remoteList("trash", "", current, limit),
  pageSize: PAGE.SIZE,
});

// 本页筛选：后端列表接口不支持关键字，这里只过滤当前页
const keyword = ref("");
const notice = ref("");
const exporting = ref(false);

// 列配置：顺序、显隐、宽度，持久化到本机 settings
const COLUMN_SETTING_KEY = "recycle.columns";
const COLUMN_DEFAULTS = [
  { key: "name", label: "common.name", width: 0 },
  { key: "type", label: "common.type", width: 110 },
  { key: "size", label: "common.size", width: 110 },
  { key: "deletedAt", label: "files.recycle.deletedAt", width: 180 },
];

function defaultColumns() {
  return COLUMN_DEFAULTS.map((column) => ({ ...column, visible: true }));
}

const columns = ref(defaultColumns());
const columnPanelOpen = ref(false);
const exportMenuOpen = ref(false);
const visibleColumns = computed(() =>
  columns.value.filter((column) => column.visible),
);

async function loadColumns() {
  try {
    const raw = await getSetting(COLUMN_SETTING_KEY);
    if (!raw) {
      return;
    }

    const saved = JSON.parse(raw);
    if (!Array.isArray(saved)) {
      return;
    }

    const merged = saved
      .map((item) => {
        const base = COLUMN_DEFAULTS.find((column) => column.key === item?.key);
        if (!base) {
          return null;
        }

        return {
          ...base,
          visible: item.visible !== false,
          width: Number(item.width) >= 60 ? Number(item.width) : 0,
        };
      })
      .filter(Boolean);

    COLUMN_DEFAULTS.forEach((base) => {
      if (!merged.some((column) => column.key === base.key)) {
        merged.push({ ...base, visible: true });
      }
    });

    if (merged.length > 0) {
      columns.value = merged;
    }
  } catch {
    // 配置损坏时保留默认列
  }
}

function saveColumns() {
  const payload = columns.value.map(({ key, visible, width }) => ({
    key,
    visible,
    width,
  }));
  setSetting(COLUMN_SETTING_KEY, JSON.stringify(payload)).catch(() => {});
}

function toggleColumn(column) {
  if (column.visible && visibleColumns.value.length <= 1) {
    return;
  }

  column.visible = !column.visible;
  saveColumns();
}

function moveColumn(index, offset) {
  const next = index + offset;
  if (next < 0 || next >= columns.value.length) {
    return;
  }

  const list = [...columns.value];
  [list[index], list[next]] = [list[next], list[index]];
  columns.value = list;
  saveColumns();
}

function onWidthChange(column, event) {
  const value = Number(event.target.value);
  column.width = Number.isFinite(value) && value >= 60 ? Math.round(value) : 0;
  saveColumns();
}

function resetColumns() {
  columns.value = defaultColumns();
  saveColumns();
}

function toggleExportMenu() {
  exportMenuOpen.value = !exportMenuOpen.value;
  columnPanelOpen.value = false;
}

function toggleColumnPanel() {
  columnPanelOpen.value = !columnPanelOpen.value;
  exportMenuOpen.value = false;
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

function columnStyle(column) {
  return column.width ? { width: `${column.width}px` } : null;
}

function cellClass(column) {
  return column.key === "name" ? "cell-name" : "";
}
const visibleItems = computed(() => {
  const text = keyword.value.trim().toLowerCase();
  if (!text) {
    return items.value;
  }

  return items.value.filter((item) =>
    String(item.name ?? "").toLowerCase().includes(text),
  );
});
const visibleAllSelected = computed(
  () =>
    visibleItems.value.length > 0 &&
    visibleItems.value.every((item) => selectedIds.value.includes(item.id)),
);

function toggleAllVisible() {
  const visibleIds = visibleItems.value.map((item) => item.id);

  if (visibleAllSelected.value) {
    selectedIds.value = selectedIds.value.filter(
      (id) => !visibleIds.includes(id),
    );
    return;
  }

  selectedIds.value = [...new Set([...selectedIds.value, ...visibleIds])];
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

function csvCell(value) {
  return `"${String(value ?? "").replace(/"/g, '""')}"`;
}

function exportStamp() {
  const now = new Date();
  const pad = (value) => String(value).padStart(2, "0");

  return [
    now.getFullYear(),
    pad(now.getMonth() + 1),
    pad(now.getDate()),
    "-",
    pad(now.getHours()),
    pad(now.getMinutes()),
    pad(now.getSeconds()),
  ].join("");
}

function cellValue(item, key) {
  if (key === "name") {
    return item.name;
  }
  if (key === "type") {
    return item.type === FILE_TYPE.DIR ? t("files.folder") : t("files.file");
  }
  if (key === "size") {
    return item.type === FILE_TYPE.DIR ? "" : formatSize(item.size);
  }

  return formatTime(item);
}

function buildCsv() {
  const header = visibleColumns.value.map((column) => t(column.label));
  const rows = visibleItems.value.map((item) =>
    visibleColumns.value.map((column) => cellValue(item, column.key)),
  );

  return [header, ...rows]
    .map((cells) => cells.map(csvCell).join(","))
    .join("\r\n");
}

async function exportList(format) {
  if (exporting.value || visibleItems.value.length === 0) {
    return;
  }

  exporting.value = true;
  error.value = "";
  notice.value = "";

  try {
    const name = `recycle-${exportStamp()}.${format}`;
    const content =
      format === "csv"
        ? `\uFEFF${buildCsv()}`
        : JSON.stringify(visibleItems.value, null, 2);
    const path = await save({
      defaultPath: name,
      filters: [{ name: format.toUpperCase(), extensions: [format] }],
    });
    if (!path) {
      return;
    }

    await textWrite(path, content);
    notice.value = t("files.recycle.exported", { path });
  } catch (e) {
    error.value = errorText(e);
  } finally {
    exporting.value = false;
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
  <PageShell
    :title="$t('files.recycle.title')"
    :description="$t('files.recycle.description')"
  >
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
        <input
          v-model="keyword"
          class="input search-input"
          type="search"
          :placeholder="$t('files.recycle.searchPlaceholder')"
          @keyup.esc="keyword = ''"
        />
      </div>
    </div>

    <div v-if="error" class="notice">{{ error }}</div>
    <div v-else-if="notice" class="notice">{{ notice }}</div>

    <div class="table-wrap">
      <table class="data-table">
        <thead>
          <tr>
            <th class="col-check">
              <input
                type="checkbox"
                :checked="visibleAllSelected"
                :disabled="visibleItems.length === 0 || loading"
                @change="toggleAllVisible"
              />
            </th>
            <th
              v-for="column in visibleColumns"
              :key="column.key"
              :style="columnStyle(column)"
            >
              {{ $t(column.label) }}
            </th>
          </tr>
        </thead>
        <tbody>
          <tr v-if="loading">
            <td :colspan="visibleColumns.length + 1" class="empty-row">
              {{ $t("common.loading") }}
            </td>
          </tr>
          <tr v-else-if="visibleItems.length === 0">
            <td :colspan="visibleColumns.length + 1" class="empty-row">
              {{ keyword ? $t("files.recycle.emptyFiltered") : $t("files.recycle.empty") }}
            </td>
          </tr>
          <template v-else>
            <tr v-for="item in visibleItems" :key="item.id">
              <td class="col-check">
                <input v-model="selectedIds" type="checkbox" :value="item.id" />
              </td>
              <td
                v-for="column in visibleColumns"
                :key="column.key"
                :class="cellClass(column)"
              >
                <template v-if="column.key === 'name'">
                  <span
                    class="file-mark"
                    :class="item.type === FILE_TYPE.DIR ? 'dir' : 'doc'"
                  >
                    {{ item.type === FILE_TYPE.DIR ? "D" : "F" }}
                  </span>
                  <span class="file-name">{{ item.name }}</span>
                </template>
                <template v-else-if="column.key === 'type'">
                  {{ item.type === FILE_TYPE.DIR ? $t("files.folder") : $t("files.file") }}
                </template>
                <template v-else-if="column.key === 'size'">
                  {{ item.type === FILE_TYPE.DIR ? "—" : formatSize(item.size) }}
                </template>
                <template v-else>{{ formatTime(item) }}</template>
              </td>
            </tr>
          </template>
        </tbody>
      </table>
    </div>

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
          <button
            type="button"
            class="btn"
            :disabled="!canPrev || loading"
            @click="changePage(-1)"
          >
            {{ $t("files.prevPage") }}
          </button>
          <span class="pager-text">
            {{ $t("files.recycle.pageInfo", { page, pages: totalPages }) }}
          </span>
          <button
            type="button"
            class="btn"
            :disabled="!canNext || loading"
            @click="changePage(1)"
          >
            {{ $t("files.nextPage") }}
          </button>
        </div>
      </div>
      <div class="footer-tools">
        <div class="tool-menu">
          <button
            type="button"
            class="icon-btn"
            :title="$t('files.recycle.export')"
            :aria-label="$t('files.recycle.export')"
            :disabled="visibleItems.length === 0 || exporting"
            @click="toggleExportMenu"
          >
            <svg
              viewBox="0 0 16 16"
              fill="none"
              stroke="currentColor"
              stroke-width="1.5"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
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
        <div class="tool-menu">
          <button
            type="button"
            class="icon-btn"
            :title="$t('files.recycle.columns')"
            :aria-label="$t('files.recycle.columns')"
            @click="toggleColumnPanel"
          >
            <svg
              viewBox="0 0 16 16"
              fill="none"
              stroke="currentColor"
              stroke-width="1.5"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <rect x="2" y="3" width="12" height="10" rx="1.5" />
              <path d="M6.5 3v10" />
              <path d="M10 3v10" />
            </svg>
          </button>
          <div v-if="columnPanelOpen" class="tool-popover column-panel">
            <div class="column-panel-head">
              <span>{{ $t("files.recycle.columns") }}</span>
              <button
                type="button"
                class="panel-close"
                @click="columnPanelOpen = false"
              >
                ×
              </button>
            </div>
            <div
              v-for="(column, index) in columns"
              :key="column.key"
              class="column-row"
            >
              <label class="column-label">
                <input
                  type="checkbox"
                  :checked="column.visible"
                  :disabled="column.visible && visibleColumns.length <= 1"
                  @change="toggleColumn(column)"
                />
                <span>{{ $t(column.label) }}</span>
              </label>
              <div class="column-actions">
                <button
                  type="button"
                  class="panel-btn"
                  :disabled="index === 0"
                  @click="moveColumn(index, -1)"
                >
                  ↑
                </button>
                <button
                  type="button"
                  class="panel-btn"
                  :disabled="index === columns.length - 1"
                  @click="moveColumn(index, 1)"
                >
                  ↓
                </button>
                <input
                  class="input width-input"
                  type="number"
                  min="60"
                  step="10"
                  :value="column.width || ''"
                  :placeholder="$t('files.recycle.columnAuto')"
                  @change="onWidthChange(column, $event)"
                />
              </div>
            </div>
            <div class="column-panel-foot">
              <button type="button" class="panel-btn" @click="resetColumns">
                {{ $t("files.recycle.columnReset") }}
              </button>
            </div>
          </div>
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

.search-input {
  width: 220px;
}

.table-footer {
  padding-top: 2px;
}

.footer-tools {
  display: flex;
  align-items: center;
  gap: 8px;
}

.tool-menu {
  position: relative;
}

.icon-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 30px;
  height: 30px;
  padding: 0;
  border: 1px solid var(--border);
  border-radius: 6px;
  background: var(--panel);
  color: var(--text-soft);
  cursor: pointer;
}

.icon-btn:hover:not(:disabled) {
  border-color: var(--accent);
  color: var(--text);
}

.icon-btn:disabled {
  opacity: 0.4;
  cursor: default;
}

.icon-btn svg {
  width: 16px;
  height: 16px;
}

.tool-popover {
  position: absolute;
  right: 0;
  bottom: calc(100% + 8px);
  z-index: 20;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--panel);
  box-shadow: 0 10px 28px rgb(0 0 0 / 18%);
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

.column-panel {
  width: 290px;
  padding: 10px 12px;
}

.column-panel-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 6px;
  font-weight: 600;
}

.panel-close {
  border: 0;
  background: none;
  color: var(--muted);
  font-size: 16px;
  line-height: 1;
  cursor: pointer;
}

.column-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 4px 0;
}

.column-label {
  display: flex;
  align-items: center;
  gap: 6px;
  color: var(--text-soft);
}

.column-actions {
  display: flex;
  align-items: center;
  gap: 4px;
}

.panel-btn {
  padding: 2px 8px;
  border: 1px solid var(--border);
  border-radius: 4px;
  background: var(--panel);
  color: var(--text);
  font-size: 12px;
  line-height: 1.4;
  cursor: pointer;
}

.panel-btn:disabled {
  opacity: 0.4;
  cursor: default;
}

.width-input {
  width: 64px;
  padding: 2px 6px;
}

.column-panel-foot {
  margin-top: 8px;
  padding-top: 8px;
  border-top: 1px solid var(--border);
  text-align: right;
}
</style>
