<script setup>
import { computed, onMounted, ref } from "vue";
import PageShell from "@/components/PageShell.vue";
import { remoteList, trashClear, trashRestore } from "@/api";
import { t } from "@/i18n";
import { FILE_TYPE, PAGE } from "@/enums";

const PAGE_SIZE = PAGE.SIZE;

const items = ref([]);
const page = ref(1);
const totalItems = ref(0);
const totalPages = ref(0);
const selected = ref([]);
const loading = ref(false);
const error = ref("");

const allSelected = computed(
  () => items.value.length > 0 && selected.value.length === items.value.length,
);

function errorText(e) {
  return e instanceof Error ? e.message : String(e);
}

async function load() {
  loading.value = true;
  error.value = "";

  try {
    const result = await remoteList("trash", "", page.value, PAGE_SIZE);
    items.value = result.items ?? [];
    totalItems.value = Number(result.totalItems ?? 0);
    totalPages.value = Number(result.totalPages ?? 0);
    selected.value = [];
  } catch (e) {
    error.value = errorText(e);
    items.value = [];
  } finally {
    loading.value = false;
  }
}

function toggleAll() {
  selected.value = allSelected.value ? [] : items.value.map((item) => item.id);
}

function changePage(offset) {
  const next = page.value + offset;
  if (next < 1 || next > Math.max(totalPages.value, 1)) {
    return;
  }

  page.value = next;
  load();
}

async function restore() {
  if (selected.value.length === 0) {
    error.value = t("files.recycle.selectRestore");
    return;
  }

  try {
    await trashRestore(selected.value);
    await load();
  } catch (e) {
    error.value = errorText(e);
  }
}

async function clear() {
  const tip =
    selected.value.length === 0
      ? t("files.recycle.confirmClearAll")
      : t("files.recycle.confirmClearSelected");
  if (!window.confirm(tip)) {
    return;
  }

  try {
    await trashClear(selected.value);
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

onMounted(load);
</script>

<template>
  <PageShell
    :title="$t('files.recycle.title')"
    :description="$t('files.recycle.description')"
  >
    <template #actions>
      <button type="button" class="btn" :disabled="loading" @click="restore">
        {{ $t("files.recycle.restoreSelected") }}
      </button>
      <button type="button" class="btn" :disabled="loading" @click="clear">
        {{ $t("files.recycle.clear") }}
      </button>
    </template>

    <div class="toolbar">
      <span class="toolbar-text">
        {{
          $t("files.recycle.summary", {
            total: totalItems,
            selected: selected.length,
          })
        }}
      </span>
      <div class="pager">
        <button type="button" class="btn" :disabled="page <= 1 || loading" @click="changePage(-1)">
          {{ $t("files.prevPage") }}
        </button>
        <span class="pager-text">{{ page }} / {{ Math.max(totalPages, 1) }}</span>
        <button
          type="button"
          class="btn"
          :disabled="page >= totalPages || loading"
          @click="changePage(1)"
        >
          {{ $t("files.nextPage") }}
        </button>
      </div>
    </div>

    <div v-if="error" class="notice">{{ error }}</div>

    <div class="table-wrap">
      <table class="data-table">
        <thead>
          <tr>
            <th class="col-check">
              <input type="checkbox" :checked="allSelected" @change="toggleAll" />
            </th>
            <th>{{ $t("common.name") }}</th>
            <th class="col-type">{{ $t("common.type") }}</th>
            <th class="col-size">{{ $t("common.size") }}</th>
            <th class="col-time">{{ $t("files.recycle.deletedAt") }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-if="loading">
            <td colspan="5" class="empty-row">{{ $t("common.loading") }}</td>
          </tr>
          <tr v-else-if="items.length === 0">
            <td colspan="5" class="empty-row">{{ $t("files.recycle.empty") }}</td>
          </tr>
          <template v-else>
            <tr v-for="item in items" :key="item.id">
              <td class="col-check">
                <input v-model="selected" type="checkbox" :value="item.id" />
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
  </PageShell>
</template>
