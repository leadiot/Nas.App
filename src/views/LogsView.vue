<script setup>
import { computed, onMounted, reactive, ref } from "vue";
import PageShell from "@/components/PageShell.vue";
import {
  syncFolderList,
  syncLogClear,
  syncLogDelete,
  syncLogList,
  syncLogRetry,
} from "@/api";
import { t } from "@/i18n";
import { DIRECTION, FILE_TYPE, HANDLE, OPT, PAGE, RESULT } from "@/enums";

const PAGE_SIZE = PAGE.SIZE;

const folders = ref([]);
const items = ref([]);
const total = ref(0);
const page = ref(1);
const loading = ref(false);
const busy = ref(false);
const error = ref("");
const notice = ref("");
const selectedIds = ref([]);
const detail = ref(null);
const dialog = ref(null);
const clearDays = ref("30");

const filters = reactive({
  folderId: "",
  dir: "",
  opt: "",
  handle: "",
  result: "",
  keyword: "",
});

const totalPages = computed(() => Math.max(1, Math.ceil(total.value / PAGE_SIZE)));
const canPrev = computed(() => page.value > 1);
const canNext = computed(() => page.value < totalPages.value);
const allSelected = computed(
  () => items.value.length > 0 && selectedIds.value.length === items.value.length,
);

const dirOptions = [
  { value: DIRECTION.UPLOAD, label: "common.upload" },
  { value: DIRECTION.DOWNLOAD, label: "common.download" },
];

const optOptions = [
  { value: OPT.DELETE, label: "common.delete" },
  { value: OPT.RESTORE, label: "sync.logs.opt.restore" },
  { value: OPT.CREATE, label: "sync.logs.opt.create" },
  { value: OPT.CHANGE, label: "sync.logs.opt.modify" },
  { value: OPT.RENAME, label: "sync.logs.opt.rename" },
  { value: OPT.MOVE, label: "sync.logs.opt.move" },
  { value: OPT.COPY, label: "sync.logs.opt.copy" },
  { value: OPT.COMPRESS, label: "sync.logs.opt.compress" },
  { value: OPT.EXTRACT, label: "sync.logs.opt.extract" },
  { value: OPT.SHARE, label: "sync.logs.opt.share" },
  { value: OPT.UNSHARE, label: "sync.logs.opt.unshare" },
  { value: OPT.PRIVATE, label: "sync.logs.opt.private" },
  { value: OPT.UNPRIVATE, label: "sync.logs.opt.unprivate" },
];

const handleOptions = [
  { value: HANDLE.PENDING, label: "sync.logs.handle.pending" },
  { value: HANDLE.PAUSED, label: "sync.logs.handle.paused" },
  { value: HANDLE.RUNNING, label: "sync.logs.handle.running" },
  { value: HANDLE.DONE, label: "sync.logs.handle.done" },
];

const resultOptions = [
  { value: RESULT.FAILURE, label: "sync.logs.result.failed" },
  { value: RESULT.SUCCESS, label: "sync.logs.result.success" },
];

const DIR_TEXT = {
  [DIRECTION.UPLOAD]: "common.upload",
  [DIRECTION.DOWNLOAD]: "common.download",
};
const OPT_TEXT = Object.fromEntries(optOptions.map((item) => [item.value, item.label]));
const HANDLE_TEXT = Object.fromEntries(handleOptions.map((item) => [item.value, item.label]));
const RESULT_TEXT = {
  [RESULT.NONE]: "sync.logs.result.default",
  [RESULT.FAILURE]: "sync.logs.result.failed",
  [RESULT.SUCCESS]: "sync.logs.result.success",
};

function errorText(e) {
  return e instanceof Error ? e.message : String(e);
}

function filterValue(value) {
  const number = Number(value || 0);
  return number > 0 ? number : undefined;
}

function buildParams() {
  return {
    folderId: filters.folderId || undefined,
    dir: filterValue(filters.dir),
    opt: filterValue(filters.opt),
    handle: filterValue(filters.handle),
    result: filterValue(filters.result),
    keyword: filters.keyword.trim() || undefined,
    page: page.value,
    limit: PAGE_SIZE,
  };
}

async function load() {
  loading.value = true;
  error.value = "";

  try {
    const result = await syncLogList(buildParams());
    items.value = result.items ?? [];
    total.value = Number(result.total ?? 0);
    const ids = new Set(items.value.map((item) => item.id));
    selectedIds.value = selectedIds.value.filter((id) => ids.has(id));
  } catch (e) {
    error.value = errorText(e);
    items.value = [];
    total.value = 0;
    selectedIds.value = [];
  } finally {
    loading.value = false;
  }
}

async function loadFolders() {
  try {
    folders.value = await syncFolderList();
  } catch {
    folders.value = [];
  }
}

function search() {
  page.value = 1;
  selectedIds.value = [];
  notice.value = "";
  load();
}

function resetFilters() {
  filters.folderId = "";
  filters.dir = "";
  filters.opt = "";
  filters.handle = "";
  filters.result = "";
  filters.keyword = "";
  search();
}

function changePage(offset) {
  const next = page.value + offset;
  if (next < 1 || next > totalPages.value) {
    return;
  }

  page.value = next;
  selectedIds.value = [];
  load();
}

function isSelected(item) {
  return selectedIds.value.includes(item.id);
}

function toggle(item) {
  const index = selectedIds.value.indexOf(item.id);
  if (index >= 0) {
    selectedIds.value.splice(index, 1);
  } else {
    selectedIds.value.push(item.id);
  }
}

function toggleAll() {
  selectedIds.value = allSelected.value
    ? []
    : items.value.map((item) => item.id);
}

function typeText(item) {
  return item.type === FILE_TYPE.DIR ? "D" : "F";
}

function typeColor(item) {
  if (item.type === FILE_TYPE.DIR) {
    return "#ffb300";
  }
  if (item.type === FILE_TYPE.DOC) {
    return "#66bb6a";
  }
  return "#e0e0e0";
}

function dirMark(item) {
  if (item.dir === DIRECTION.UPLOAD) {
    return "↑";
  }
  if (item.dir === DIRECTION.DOWNLOAD) {
    return "↓";
  }
  return "↕";
}

function dirColor(item) {
  if (item.dir === DIRECTION.UPLOAD) {
    return "#f4511e";
  }
  if (item.dir === DIRECTION.DOWNLOAD) {
    return "#1e88e5";
  }
  return "#e0e0e0";
}

function dirText(value) {
  const key = DIR_TEXT[value];
  return key ? t(key) : "—";
}

function optText(value) {
  const key = OPT_TEXT[value];
  return key ? t(key) : "—";
}

function handleText(value) {
  const key = HANDLE_TEXT[value];
  return key ? t(key) : "—";
}

function resultText(value) {
  const key = RESULT_TEXT[value];
  return key ? t(key) : "—";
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

function formatTime(value) {
  if (!value) {
    return "—";
  }

  return new Date(Number(value) * 1000).toLocaleString();
}

async function retrySelected() {
  if (selectedIds.value.length === 0) {
    return;
  }

  busy.value = true;
  error.value = "";
  notice.value = "";

  try {
    const count = await syncLogRetry([...selectedIds.value]);
    notice.value = t("sync.logs.retryNotice", { count });
    selectedIds.value = [];
    await load();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

function openDelete() {
  if (selectedIds.value.length === 0) {
    return;
  }

  dialog.value = {
    mode: "delete",
    titleKey: "sync.logs.deleteTitle",
    confirmKey: "common.delete",
  };
}

function openClear() {
  clearDays.value = "30";
  dialog.value = {
    mode: "clear",
    titleKey: "sync.logs.clearTitle",
    confirmKey: "sync.logs.clear",
  };
}

function closeDialog() {
  if (!busy.value) {
    dialog.value = null;
  }
}

async function confirmDialog() {
  const mode = dialog.value?.mode;
  if (!mode) {
    return;
  }

  busy.value = true;
  error.value = "";
  notice.value = "";

  try {
    if (mode === "delete") {
      const count = await syncLogDelete([...selectedIds.value]);
      notice.value = t("sync.logs.deleteNotice", { count });
      selectedIds.value = [];
    } else {
      const days = Number(clearDays.value);
      const count = await syncLogClear(days > 0 ? days : null);
      notice.value =
        days > 0
          ? t("sync.logs.clearNotice", { count, days })
          : t("sync.logs.clearAllNotice", { count });
      selectedIds.value = [];
      page.value = 1;
    }

    dialog.value = null;
    await load();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

onMounted(async () => {
  await loadFolders();
  await load();
});
</script>

<template>
  <PageShell :title="$t('menu.logs')" :description="$t('sync.logs.description')">
    <template #actions>
      <button type="button" class="btn" :disabled="loading" @click="load">
        {{ $t("common.refresh") }}
      </button>
      <button type="button" class="btn" :disabled="busy" @click="openClear">
        {{ $t("sync.logs.clear") }}
      </button>
    </template>

    <div class="filters">
      <label class="field">
        <span>{{ $t("sync.logs.folder") }}</span>
        <select v-model="filters.folderId" class="select" @change="search">
          <option value="">{{ $t("common.all") }}</option>
          <option v-for="folder in folders" :key="folder.id" :value="folder.id">
            {{ folder.name }}
          </option>
        </select>
      </label>
      <label class="field">
        <span>{{ $t("sync.folders.syncDirection") }}</span>
        <select v-model="filters.dir" class="select" @change="search">
          <option value="">{{ $t("common.all") }}</option>
          <option v-for="item in dirOptions" :key="item.value" :value="item.value">
            {{ $t(item.label) }}
          </option>
        </select>
      </label>
      <label class="field">
        <span>{{ $t("sync.logs.syncOperation") }}</span>
        <select v-model="filters.opt" class="select" @change="search">
          <option value="">{{ $t("common.all") }}</option>
          <option v-for="item in optOptions" :key="item.value" :value="item.value">
            {{ $t(item.label) }}
          </option>
        </select>
      </label>
      <label class="field">
        <span>{{ $t("sync.logs.syncStatus") }}</span>
        <select v-model="filters.handle" class="select" @change="search">
          <option value="">{{ $t("common.all") }}</option>
          <option v-for="item in handleOptions" :key="item.value" :value="item.value">
            {{ $t(item.label) }}
          </option>
        </select>
      </label>
      <label class="field">
        <span>{{ $t("sync.logs.syncResult") }}</span>
        <select v-model="filters.result" class="select" @change="search">
          <option value="">{{ $t("common.all") }}</option>
          <option v-for="item in resultOptions" :key="item.value" :value="item.value">
            {{ $t(item.label) }}
          </option>
        </select>
      </label>
      <label class="field field-keyword">
        <span>{{ $t("sync.logs.keyword") }}</span>
        <input
          v-model="filters.keyword"
          class="input"
          :placeholder="$t('sync.logs.keywordPlaceholder')"
          @keyup.enter="search"
        />
      </label>
      <div class="filter-actions">
        <button type="button" class="btn primary" :disabled="loading" @click="search">
          {{ $t("sync.logs.search") }}
        </button>
        <button type="button" class="btn" :disabled="loading" @click="resetFilters">
          {{ $t("sync.logs.reset") }}
        </button>
      </div>
    </div>

    <div class="actions">
      <button
        type="button"
        class="btn"
        :disabled="busy || selectedIds.length === 0"
        @click="retrySelected"
      >
        {{ $t("sync.logs.retry") }}
      </button>
      <button
        type="button"
        class="btn btn-danger"
        :disabled="busy || selectedIds.length === 0"
        @click="openDelete"
      >
        {{ $t("common.delete") }}
      </button>
      <span class="toolbar-text">
        {{ $t("common.selected", { count: selectedIds.length }) }}
      </span>
    </div>

    <div v-if="error" class="notice">{{ error }}</div>
    <div v-if="notice" class="notice success">{{ notice }}</div>

    <div class="table-wrap">
      <table class="data-table">
        <thead>
          <tr>
            <th class="col-check">
              <input
                type="checkbox"
                :checked="allSelected"
                :disabled="items.length === 0 || loading"
                @change="toggleAll"
              />
            </th>
            <th class="col-mark">{{ $t("common.type") }}</th>
            <th class="col-mark">{{ $t("sync.col.direction") }}</th>
            <th class="col-opt">{{ $t("common.actions") }}</th>
            <th>{{ $t("sync.logs.fileName") }}</th>
            <th>{{ $t("sync.logs.syncMessage") }}</th>
            <th class="col-state">{{ $t("sync.logs.syncStatus") }}</th>
            <th class="col-state">{{ $t("sync.logs.syncResult") }}</th>
            <th class="col-time">{{ $t("sync.logs.updatedAt") }}</th>
            <th class="col-time">{{ $t("sync.logs.createdAt") }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-if="loading">
            <td colspan="10" class="empty-row">{{ $t("common.loading") }}</td>
          </tr>
          <tr v-else-if="items.length === 0">
            <td colspan="10" class="empty-row">{{ $t("sync.logs.empty") }}</td>
          </tr>
          <template v-else>
            <tr
              v-for="item in items"
              :key="item.id"
              :class="{ clickable: true, selected: isSelected(item) }"
              @click="toggle(item)"
              @dblclick="detail = item"
            >
              <td class="col-check">
                <input
                  type="checkbox"
                  :checked="isSelected(item)"
                  @click.stop
                  @change="toggle(item)"
                />
              </td>
              <td class="col-mark">
                <span class="mark" :style="{ color: typeColor(item) }">{{ typeText(item) }}</span>
              </td>
              <td class="col-mark">
                <span class="mark" :style="{ color: dirColor(item) }">{{ dirMark(item) }}</span>
              </td>
              <td class="col-opt">{{ optText(item.opt) }}</td>
              <td class="cell-name">
                <span class="file-name">{{ item.name }}</span>
                <span v-if="item.folderName" class="file-sub">{{ item.folderName }}</span>
              </td>
              <td class="cell-message">{{ item.message || "—" }}</td>
              <td class="col-state">{{ handleText(item.handle) }}</td>
              <td class="col-state" :class="{ failed: item.result === RESULT.FAILURE }">
                {{ resultText(item.result) }}
              </td>
              <td class="col-time">{{ formatTime(item.updateTime) }}</td>
              <td class="col-time">{{ formatTime(item.createTime) }}</td>
            </tr>
          </template>
        </tbody>
      </table>
    </div>
    <p class="table-hint">{{ $t("sync.logs.tableHint") }}</p>

    <div class="pager">
      <button type="button" class="btn" :disabled="!canPrev || loading" @click="changePage(-1)">
        {{ $t("sync.logs.prevPage") }}
      </button>
      <span class="pager-text">
        {{ $t("sync.logs.pageInfo", { page, totalPages, total }) }}
      </span>
      <button type="button" class="btn" :disabled="!canNext || loading" @click="changePage(1)">
        {{ $t("sync.logs.nextPage") }}
      </button>
    </div>

    <div v-if="dialog" class="dialog-mask" @click.self="closeDialog">
      <div class="dialog">
        <h3 class="dialog-title">{{ $t(dialog.titleKey) }}</h3>
        <p v-if="dialog.mode === 'delete'" class="dialog-text">
          {{ $t("sync.logs.deleteConfirm", { count: selectedIds.length }) }}
        </p>
        <label v-else class="dialog-field">
          <span>{{ $t("sync.logs.clearScope") }}</span>
          <select v-model="clearDays" class="select">
            <option value="30">{{ $t("sync.logs.clear30") }}</option>
            <option value="90">{{ $t("sync.logs.clear90") }}</option>
            <option value="0">{{ $t("sync.logs.clearAll") }}</option>
          </select>
        </label>
        <div class="dialog-actions">
          <button type="button" class="btn" :disabled="busy" @click="closeDialog">
            {{ $t("common.cancel") }}
          </button>
          <button type="button" class="btn btn-danger" :disabled="busy" @click="confirmDialog">
            {{ $t(dialog.confirmKey) }}
          </button>
        </div>
      </div>
    </div>

    <div v-if="detail" class="dialog-mask" @click.self="detail = null">
      <div class="dialog dialog-wide">
        <h3 class="dialog-title">{{ detail.name }}</h3>
        <dl class="detail-list">
          <dt>{{ $t("sync.logs.detail.folder") }}</dt>
          <dd>{{ detail.folderName || detail.folderId || "—" }}</dd>
          <dt>{{ $t("common.path") }}</dt>
          <dd>{{ detail.path || "—" }}</dd>
          <dt>{{ $t("sync.logs.detail.source") }}</dt>
          <dd>{{ detail.src || "—" }}</dd>
          <dt>{{ $t("common.size") }}</dt>
          <dd>{{ formatSize(detail.size) }}</dd>
          <dt>{{ $t("sync.logs.detail.digest") }}</dt>
          <dd>{{ detail.hash || "—" }}</dd>
          <dt>{{ $t("sync.logs.detail.operationDirection") }}</dt>
          <dd>{{ dirText(detail.dir) }} · {{ optText(detail.opt) }}</dd>
          <dt>{{ $t("sync.logs.detail.statusResult") }}</dt>
          <dd>{{ handleText(detail.handle) }} · {{ resultText(detail.result) }}</dd>
          <dt>{{ $t("sync.logs.detail.retryCount") }}</dt>
          <dd>{{ detail.retryQty }}</dd>
          <dt>{{ $t("sync.logs.detail.message") }}</dt>
          <dd>{{ detail.message || "—" }}</dd>
          <dt>{{ $t("sync.logs.updatedAt") }}</dt>
          <dd>{{ formatTime(detail.updateTime) }}</dd>
          <dt>{{ $t("sync.logs.createdAt") }}</dt>
          <dd>{{ formatTime(detail.createTime) }}</dd>
        </dl>
        <div class="dialog-actions">
          <button type="button" class="btn" @click="detail = null">
            {{ $t("common.close") }}
          </button>
        </div>
      </div>
    </div>
  </PageShell>
</template>

<style scoped>
.filters {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(160px, 1fr));
  gap: 12px;
  padding: 14px;
  border: 1px solid var(--line, #e3e7ee);
  border-radius: 8px;
  background: var(--panel);
}

.field {
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 12px;
  color: var(--muted);
}

.field-keyword {
  grid-column: span 2;
}

.filter-actions {
  display: flex;
  align-items: flex-end;
  gap: 8px;
}

.actions {
  display: flex;
  align-items: center;
  gap: 8px;
}

.col-check {
  width: 36px;
  text-align: center;
}

.col-mark {
  width: 52px;
  text-align: center;
}

.col-opt {
  width: 76px;
}

.col-state {
  width: 84px;
}

.col-time {
  width: 160px;
  white-space: nowrap;
}

.mark {
  font-weight: 700;
}

.cell-name {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.file-sub {
  font-size: 12px;
  color: var(--muted);
}

.cell-message {
  max-width: 260px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.failed {
  color: var(--danger, #d92d20);
}

.table-hint {
  font-size: 12px;
  color: var(--muted);
}

.notice.success {
  color: var(--success, #2e7d32);
}

.dialog-mask {
  position: fixed;
  inset: 0;
  z-index: 50;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(0, 0, 0, 0.35);
}

.dialog {
  width: 380px;
  max-width: calc(100vw - 32px);
  padding: 20px;
  border-radius: 10px;
  background: var(--panel, #fff);
  box-shadow: 0 12px 32px rgba(0, 0, 0, 0.18);
}

.dialog-wide {
  width: 520px;
}

.dialog-title {
  margin: 0 0 12px;
  font-size: 16px;
  word-break: break-all;
}

.dialog-text {
  margin: 0 0 16px;
  font-size: 13px;
  color: var(--muted);
}

.dialog-field {
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 12px;
  color: var(--muted);
}

.dialog-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 16px;
}

.detail-list {
  display: grid;
  grid-template-columns: 88px 1fr;
  gap: 8px 12px;
  margin: 0;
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

.btn-danger {
  color: #fff;
  background: #d92d20;
  border-color: #d92d20;
}
</style>
