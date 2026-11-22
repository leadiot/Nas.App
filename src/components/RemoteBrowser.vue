<script setup>
import { computed, onMounted, ref, watch } from "vue";
import {
  remoteCreateFolder,
  remoteDelete,
  remoteDownload,
  remoteList,
  remoteRename,
} from "@/api";
import { t } from "@/i18n";
import { FILE_TYPE, PAGE } from "@/enums";

const props = defineProps({
  space: {
    type: String,
    required: true,
  },
  secret: {
    type: String,
    default: "",
  },
});

const emit = defineEmits(["unauthorized"]);

const PAGE_SIZE = PAGE.SIZE;

const stack = ref([{ id: "", name: "" }]);
const items = ref([]);
const page = ref(1);
const totalItems = ref(0);
const totalPages = ref(0);
const selectedIds = ref([]);
const loading = ref(false);
const busy = ref(false);
const error = ref("");
const notice = ref("");
const dialog = ref(null);
const dialogValue = ref("");

const current = computed(() => stack.value[stack.value.length - 1]);
const canPrev = computed(() => page.value > 1);
const canNext = computed(() => page.value < totalPages.value);
const canOperate = computed(() => props.space !== "trash");
const selectedItems = computed(() =>
  items.value.filter((item) => selectedIds.value.includes(item.id)),
);
const allSelected = computed(
  () => items.value.length > 0 && selectedIds.value.length === items.value.length,
);

function errorText(e) {
  return e instanceof Error ? e.message : String(e);
}

async function load() {
  loading.value = true;
  error.value = "";

  try {
    const result = await remoteList(
      props.space,
      current.value.id,
      page.value,
      PAGE_SIZE,
      props.secret,
    );
    items.value = result.items ?? [];
    totalItems.value = Number(result.totalItems ?? 0);
    totalPages.value = Number(result.totalPages ?? 0);
  } catch (e) {
    const message = errorText(e);
    error.value = message;
    items.value = [];

    if (message.includes("401")) {
      emit("unauthorized");
    }
  } finally {
    loading.value = false;
  }
}

function reset() {
  stack.value = [{ id: "", name: "" }];
  page.value = 1;
  selectedIds.value = [];
  dialog.value = null;
  notice.value = "";
  load();
}

function enter(item) {
  if (item.type !== 10) {
    return;
  }

  stack.value.push({ id: item.id, name: item.name });
  page.value = 1;
  selectedIds.value = [];
  notice.value = "";
  load();
}

function goTo(index) {
  if (index >= stack.value.length - 1) {
    return;
  }

  stack.value = stack.value.slice(0, index + 1);
  page.value = 1;
  selectedIds.value = [];
  notice.value = "";
  load();
}

function changePage(offset) {
  const next = page.value + offset;
  if (next < 1 || next > Math.max(totalPages.value, 1)) {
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
  if (allSelected.value) {
    selectedIds.value = [];
  } else {
    selectedIds.value = items.value.map((item) => item.id);
  }
}

function openCreate() {
  dialog.value = {
    mode: "create",
    title: t("files.newFolder"),
    confirmText: t("files.create"),
  };
  dialogValue.value = "";
}

function openRename() {
  const item = selectedItems.value[0];
  if (selectedItems.value.length !== 1 || !item) {
    return;
  }

  dialog.value = {
    mode: "rename",
    title: t("common.rename"),
    confirmText: t("common.save"),
  };
  dialogValue.value = item.name;
}

function openDelete() {
  if (selectedItems.value.length === 0) {
    return;
  }

  dialog.value = {
    mode: "delete",
    title: t("common.delete"),
    confirmText: t("common.delete"),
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
    if (mode === "create") {
      await remoteCreateFolder(
        props.space,
        current.value.id || "0",
        dialogValue.value,
      );
      notice.value = t("files.remote.folderCreated");
    } else if (mode === "rename") {
      const item = selectedItems.value[0];
      await remoteRename(props.space, item.id, dialogValue.value);
      notice.value = t("files.remote.renameSuccess");
    } else {
      await remoteDelete(props.space, [...selectedIds.value]);
      notice.value = t("files.remote.deleteSuccess");
    }

    dialog.value = null;
    selectedIds.value = [];
    await load();
  } catch (e) {
    const message = errorText(e);
    error.value = message;
    if (message.includes("401")) {
      emit("unauthorized");
    }
  } finally {
    busy.value = false;
  }
}

async function download() {
  const item = selectedItems.value[0];
  if (selectedItems.value.length !== 1 || !item || item.type === FILE_TYPE.DIR) {
    return;
  }

  busy.value = true;
  error.value = "";
  notice.value = "";

  try {
    const path = await remoteDownload(item.id, item.name, Number(item.size ?? 0));
    notice.value = t("files.remote.savedTo", { path });
    selectedIds.value = [];
  } catch (e) {
    const message = errorText(e);
    error.value = message;
    if (message.includes("401")) {
      emit("unauthorized");
    }
  } finally {
    busy.value = false;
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

watch(() => [props.space, props.secret], reset);
onMounted(load);

defineExpose({ reload: load });
</script>

<template>
  <div class="browser">
    <div class="toolbar">
      <div class="crumbs">
        <template v-for="(node, index) in stack" :key="node.id || 'root'">
          <button
            type="button"
            class="crumb"
            :class="{ current: index === stack.length - 1 }"
            @click="goTo(index)"
          >
            {{ index === 0 ? $t("files.rootDir") : node.name }}
          </button>
          <span v-if="index < stack.length - 1" class="crumb-sep">/</span>
        </template>
      </div>

      <div class="pager">
        <button type="button" class="btn" :disabled="!canPrev || loading" @click="changePage(-1)">
          {{ $t("files.prevPage") }}
        </button>
        <span class="pager-text">
          {{ page }} / {{ Math.max(totalPages, 1) }} ·
          {{ $t("files.itemCount", { count: totalItems }) }}
        </span>
        <button type="button" class="btn" :disabled="!canNext || loading" @click="changePage(1)">
          {{ $t("files.nextPage") }}
        </button>
      </div>
    </div>

    <div v-if="canOperate" class="actions">
      <button type="button" class="btn" :disabled="busy" @click="openCreate">
        {{ $t("files.newFolder") }}
      </button>
      <button
        type="button"
        class="btn"
        :disabled="busy || selectedItems.length !== 1"
        @click="openRename"
      >
        {{ $t("common.rename") }}
      </button>
      <button
        type="button"
        class="btn"
        :disabled="busy || selectedItems.length === 0"
        @click="openDelete"
      >
        {{ $t("common.delete") }}
      </button>
      <button
        type="button"
        class="btn"
        :disabled="busy || selectedItems.length !== 1 || selectedItems[0].type === 10"
        @click="download"
      >
        {{ $t("common.download") }}
      </button>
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
            <th>{{ $t("common.name") }}</th>
            <th class="col-type">{{ $t("common.type") }}</th>
            <th class="col-size">{{ $t("common.size") }}</th>
            <th class="col-time">{{ $t("common.modified") }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-if="loading">
            <td colspan="5" class="empty-row">{{ $t("common.loading") }}</td>
          </tr>
          <tr v-else-if="items.length === 0">
            <td colspan="5" class="empty-row">{{ $t("files.currentEmpty") }}</td>
          </tr>
          <template v-else>
            <tr
              v-for="item in items"
              :key="item.id"
              :class="{ clickable: item.type === FILE_TYPE.DIR, selected: isSelected(item) }"
              @click="toggle(item)"
              @dblclick="enter(item)"
            >
              <td class="col-check">
                <input
                  type="checkbox"
                  :checked="isSelected(item)"
                  @click.stop
                  @change="toggle(item)"
                />
              </td>
              <td class="cell-name">
                <span class="file-mark" :class="item.type === FILE_TYPE.DIR ? 'dir' : 'doc'">
                  {{ item.type === FILE_TYPE.DIR ? "D" : "F" }}
                </span>
                <span class="file-name">{{ item.name }}</span>
              </td>
              <td class="col-type">
                {{ item.type === FILE_TYPE.DIR ? $t("files.folder") : $t("files.file") }}
              </td>
              <td class="col-size">{{ item.type === FILE_TYPE.DIR ? "—" : formatSize(item.size) }}</td>
              <td class="col-time">{{ formatTime(item) }}</td>
            </tr>
          </template>
        </tbody>
      </table>
    </div>
    <p class="table-hint">{{ $t("files.remote.hint") }}</p>

    <div v-if="dialog" class="dialog-mask" @click.self="closeDialog">
      <div class="dialog">
        <h3 class="dialog-title">{{ dialog.title }}</h3>
        <p v-if="dialog.mode === 'delete'" class="dialog-text">
          {{ $t("files.remote.deleteConfirm", { count: selectedIds.length }) }}
        </p>
        <input
          v-else
          v-model="dialogValue"
          class="dialog-input"
          :placeholder="
            dialog.mode === 'create'
              ? $t('files.folderNamePlaceholder')
              : $t('files.newNamePlaceholder')
          "
          @keyup.enter="confirmDialog"
        />
        <div class="dialog-actions">
          <button type="button" class="btn" :disabled="busy" @click="closeDialog">
            {{ $t("common.cancel") }}
          </button>
          <button
            type="button"
            class="btn btn-danger"
            :disabled="busy"
            @click="confirmDialog"
          >
            {{ dialog.confirmText }}
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.browser {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.table-hint {
  font-size: 12px;
  color: var(--muted);
}

.col-check {
  width: 36px;
  text-align: center;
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
  width: 360px;
  max-width: calc(100vw - 32px);
  padding: 20px;
  border-radius: 10px;
  background: var(--panel, #fff);
  box-shadow: 0 12px 32px rgba(0, 0, 0, 0.18);
}

.dialog-title {
  margin: 0 0 12px;
  font-size: 16px;
}

.dialog-text {
  margin: 0 0 16px;
  font-size: 13px;
  color: var(--muted);
}

.dialog-input {
  width: 100%;
  padding: 8px 10px;
  border: 1px solid var(--line, #d0d5dd);
  border-radius: 6px;
  font-size: 14px;
  box-sizing: border-box;
}

.dialog-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 16px;
}

.btn-danger {
  color: #fff;
  background: #d92d20;
  border-color: #d92d20;
}
</style>
