<script setup>
import { onMounted, onUnmounted, ref } from "vue";
import PageShell from "@/components/PageShell.vue";
import { syncScan, syncStart, syncStatus, syncStop } from "@/api";
import { t } from "@/i18n";
import { PAGE, SYNC_MODE, WATCH } from "@/enums";

const POLL_INTERVAL = PAGE.TASK_POLL_MS;

const SYNC_TEXT = {
  [SYNC_MODE.UPLOAD]: "sync.direction.uploadOnly",
  [SYNC_MODE.DOWNLOAD]: "sync.direction.downloadOnly",
  [SYNC_MODE.BOTH]: "sync.direction.bidirectional",
};

const WATCH_TEXT = {
  [WATCH.PAUSED]: "sync.tasks.state.paused",
  [WATCH.STOPPED]: "sync.tasks.state.stopped",
};

const ACTIONS = {
  start: { run: syncStart, messageKey: "sync.tasks.notice.started" },
  stop: { run: syncStop, messageKey: "sync.tasks.notice.stopped" },
  scan: { run: syncScan, messageKey: "sync.tasks.notice.scan" },
};

const items = ref([]);
const loading = ref(false);
const busyIds = ref(new Set());
const error = ref("");
const notice = ref("");

let timer = null;

function errorText(e) {
  return e instanceof Error ? e.message : String(e);
}

function syncLabel(value) {
  const key = SYNC_TEXT[value];
  return key ? t(key) : "-";
}

function statusText(item) {
  if (item.running) {
    return t("sync.tasks.state.running");
  }
  const key = WATCH_TEXT[item.watch];
  return key ? t(key) : t("sync.tasks.state.pending");
}

function formatTime(value) {
  const seconds = Number(value ?? 0);
  if (!seconds) {
    return "-";
  }
  return new Date(seconds * 1000).toLocaleString();
}

function isBusy(item) {
  return busyIds.value.has(item.folderId);
}

async function load(silent = false) {
  if (!silent) {
    loading.value = true;
  }
  error.value = "";

  try {
    items.value = (await syncStatus()) ?? [];
  } catch (e) {
    error.value = errorText(e);
    items.value = [];
  } finally {
    loading.value = false;
  }
}

function refresh() {
  notice.value = "";
  load();
}

async function run(item, kind) {
  const action = ACTIONS[kind];
  if (!action || isBusy(item)) {
    return;
  }

  busyIds.value.add(item.folderId);
  error.value = "";
  notice.value = "";

  try {
    await action.run(item.folderId);
    notice.value = t("sync.taskNotice", {
      name: item.name || item.folderId,
      message: t(action.messageKey),
    });
    await load(true);
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busyIds.value.delete(item.folderId);
  }
}

onMounted(() => {
  load();
  timer = setInterval(() => load(true), POLL_INTERVAL);
});

onUnmounted(() => {
  if (timer) {
    clearInterval(timer);
    timer = null;
  }
});
</script>

<template>
  <PageShell :title="$t('menu.sync')" :description="$t('sync.tasks.description')">
    <template #actions>
      <button type="button" class="btn" :disabled="loading" @click="refresh">
        {{ $t("common.refresh") }}
      </button>
    </template>

    <div class="toolbar">
      <span class="toolbar-text">{{ $t("sync.tasks.summary", { count: items.length }) }}</span>
    </div>

    <div v-if="error" class="notice">{{ error }}</div>
    <div v-if="notice" class="notice success">{{ notice }}</div>

    <div class="table-wrap">
      <table class="data-table">
        <thead>
          <tr>
            <th>{{ $t("common.name") }}</th>
            <th>{{ $t("sync.folders.localDir") }}</th>
            <th class="col-type">{{ $t("sync.col.direction") }}</th>
            <th class="col-type">{{ $t("common.status") }}</th>
            <th class="col-count">{{ $t("sync.tasks.pendingUpload") }}</th>
            <th class="col-count">{{ $t("sync.tasks.pendingDownload") }}</th>
            <th class="col-time">{{ $t("sync.tasks.lastSync") }}</th>
            <th>{{ $t("sync.tasks.error") }}</th>
            <th class="col-actions">{{ $t("common.actions") }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-if="loading">
            <td colspan="9" class="empty-row">{{ $t("common.loading") }}</td>
          </tr>
          <tr v-else-if="items.length === 0">
            <td colspan="9" class="empty-row">
              {{ $t("sync.tasks.empty") }}
            </td>
          </tr>
          <template v-else>
            <tr v-for="item in items" :key="item.folderId">
              <td class="cell-name">{{ item.name || "-" }}</td>
              <td class="cell-path" :title="item.localPath">{{ item.localPath || "-" }}</td>
              <td class="col-type">{{ syncLabel(item.sync) }}</td>
              <td class="col-type">
                <span class="state" :class="{ on: item.running }">{{ statusText(item) }}</span>
              </td>
              <td class="col-count">{{ item.pendingUpload ?? 0 }}</td>
              <td class="col-count">{{ item.pendingDownload ?? 0 }}</td>
              <td class="col-time">{{ formatTime(item.lastTime) }}</td>
              <td class="cell-error" :title="item.error">
                {{ item.error || "-" }}
              </td>
              <td class="col-actions">
                <div class="row-actions">
                  <button
                    type="button"
                    class="btn"
                    :disabled="item.running || isBusy(item)"
                    @click="run(item, 'start')"
                  >
                    {{ $t("sync.tasks.start") }}
                  </button>
                  <button
                    type="button"
                    class="btn"
                    :disabled="!item.running || isBusy(item)"
                    @click="run(item, 'stop')"
                  >
                    {{ $t("sync.tasks.stop") }}
                  </button>
                  <button type="button" class="btn" :disabled="isBusy(item)" @click="run(item, 'scan')">
                    {{ $t("sync.tasks.scan") }}
                  </button>
                </div>
              </td>
            </tr>
          </template>
        </tbody>
      </table>
    </div>
  </PageShell>
</template>

<style scoped>
.notice.success {
  color: var(--success, #2e7d32);
}

.cell-path {
  max-width: 280px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.cell-error {
  max-width: 240px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--danger, #d64545);
}

.state.on {
  color: var(--success, #2e7d32);
}

.col-count {
  width: 90px;
}

.col-actions {
  width: 236px;
}

.row-actions {
  display: flex;
  gap: 6px;
  justify-content: flex-end;
}

.row-actions .btn {
  padding: 4px 8px;
  font-size: 12px;
}
</style>
