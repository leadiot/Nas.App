<script setup>
import { onMounted, ref } from "vue";
import PageShell from "@/components/PageShell.vue";
import { localHome, localList, localRoots } from "@/api";

const roots = ref([]);
const current = ref({ path: "", parent: "", entries: [] });
const loading = ref(false);
const error = ref("");

function errorText(e) {
  return e instanceof Error ? e.message : String(e);
}

async function open(path) {
  loading.value = true;
  error.value = "";

  try {
    current.value = await localList(path);
  } catch (e) {
    error.value = errorText(e);
  } finally {
    loading.value = false;
  }
}

async function openHome() {
  try {
    const home = await localHome();
    await open(home);
  } catch (e) {
    error.value = errorText(e);
  }
}

function enter(item) {
  if (item.isDir) {
    open(item.path);
  }
}

function formatSize(entry) {
  if (entry.isDir) {
    return "—";
  }

  const value = Number(entry.size ?? 0);
  if (!value) {
    return "0 B";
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

function formatTime(entry) {
  if (!entry.modified) {
    return "—";
  }

  return new Date(Number(entry.modified) * 1000).toLocaleString();
}

onMounted(async () => {
  try {
    roots.value = await localRoots();
  } catch (e) {
    error.value = errorText(e);
  }

  await openHome();
});
</script>

<template>
  <PageShell
    :title="$t('files.local.title')"
    :description="$t('files.local.description')"
  >
    <div class="toolbar">
      <div class="drive-list">
        <button
          v-for="root in roots"
          :key="root"
          type="button"
          class="chip"
          :class="{ active: current.path.toLowerCase() === root.toLowerCase() }"
          @click="open(root)"
        >
          {{ root }}
        </button>
        <button type="button" class="chip" @click="openHome">
          {{ $t("files.local.userDir") }}
        </button>
      </div>
      <div class="pager">
        <button
          type="button"
          class="btn"
          :disabled="!current.parent || loading"
          @click="open(current.parent)"
        >
          {{ $t("common.up") }}
        </button>
      </div>
    </div>

    <p class="path" :title="current.path">{{ current.path || "—" }}</p>

    <div v-if="error" class="notice">{{ error }}</div>

    <div class="table-wrap">
      <table class="data-table">
        <thead>
          <tr>
            <th>{{ $t("common.name") }}</th>
            <th class="col-type">{{ $t("common.type") }}</th>
            <th class="col-size">{{ $t("common.size") }}</th>
            <th class="col-time">{{ $t("common.modified") }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-if="loading">
            <td colspan="4" class="empty-row">{{ $t("common.loading") }}</td>
          </tr>
          <tr v-else-if="current.entries.length === 0">
            <td colspan="4" class="empty-row">{{ $t("files.currentEmpty") }}</td>
          </tr>
          <template v-else>
            <tr
              v-for="entry in current.entries"
              :key="entry.path"
              :class="{ clickable: entry.isDir }"
              @dblclick="enter(entry)"
            >
              <td class="cell-name">
                <span class="file-mark" :class="entry.isDir ? 'dir' : 'doc'">
                  {{ entry.isDir ? "D" : "F" }}
                </span>
                <span class="file-name">{{ entry.name }}</span>
              </td>
              <td class="col-type">
                {{ entry.isDir ? $t("files.folder") : $t("files.file") }}
              </td>
              <td class="col-size">{{ formatSize(entry) }}</td>
              <td class="col-time">{{ formatTime(entry) }}</td>
            </tr>
          </template>
        </tbody>
      </table>
    </div>
    <p class="table-hint">{{ $t("files.local.hint") }}</p>
  </PageShell>
</template>

<style scoped>
.path {
  font-size: 12px;
  color: var(--text-soft);
  word-break: break-all;
}

.drive-list {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
}

.table-hint {
  font-size: 12px;
  color: var(--muted);
}
</style>
