<!-- 桌面版同步文件：接收目录管理传入的目录，以表格浏览本地文件并打开桌面查看器。 -->
<script setup>
import { computed, onActivated, onMounted, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import DataTable from "@/components/DataTable.vue";
import PageShell from "@/components/PageShell.vue";
import { useLocalBrowser } from "@/composables/useLocalBrowser";
import { showToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { formatSize, formatTime } from "@/utils/format";
import { fileIconName } from "@/utils/fileIcon";
import { mediaKind } from "@/utils/media";
import { activeFolder } from "@/views/common/folderFiles";
import { openFilePreview, VIEWER_PAGE_KEYS } from "@/views/common/filePreview";
import { recordAccess } from "@/views/common/openFile";

const stack = ref([]);
const detail = ref(null);
const {
  path: browserPath,
  entries,
  loading,
  error,
  open: openDir,
  reset: resetBrowser,
} = useLocalBrowser();

const folderName = computed(() => activeFolder.name || t("menu.syncFiles"));
const currentPath = computed(() => browserPath.value || stack.value.at(-1)?.path || "");
const columns = [
  { key: "name", label: "common.name", width: 0 },
  { key: "type", label: "common.type", width: 100, class: "col-type" },
  { key: "size", label: "common.size", width: 110, class: "col-size" },
  { key: "modified", label: "common.modified", width: 170, class: "col-time" },
  { key: "actions", label: "common.actions", width: 150, class: "col-actions" },
];

function enter(entry) {
  stack.value = [...stack.value, { path: entry.path, name: entry.name }];
  openDir(entry.path);
}

function goToCrumb(index) {
  if (index >= stack.value.length - 1) return;
  stack.value = stack.value.slice(0, index + 1);
  const target = stack.value.at(-1);
  if (target) openDir(target.path);
}

function goUp() {
  if (stack.value.length > 1) {
    goToCrumb(stack.value.length - 2);
  } else {
    goTo(PAGE_KEYS.folders);
  }
}

function refresh() {
  const path = stack.value.at(-1)?.path;
  if (path) openDir(path);
}

function openPreview(entry) {
  const kind = mediaKind(entry.name);
  if (!kind) {
    showToast(t("files.remote.unsupported"), "error");
    return;
  }
  const siblings = ["image", "audio"].includes(kind)
    ? entries.value.filter((item) => !item.isDir && mediaKind(item.name) === kind)
        .map((item) => ({ path: item.path, name: item.name }))
    : [];
  recordAccess({
    resType: 0,
    resId: "",
    kind: 0,
    name: entry.name,
    path: entry.path,
    realPath: entry.path,
  });
  openFilePreview({ kind, path: entry.path, name: entry.name, local: true }, siblings);
  goTo(VIEWER_PAGE_KEYS[kind]);
}

function openEntry(entry) {
  if (entry.isDir) enter(entry);
  else openPreview(entry);
}

let appliedToken = -1;
let skipFirstActivate = true;

function applyFolder() {
  if (activeFolder.token === appliedToken) {
    refresh();
    return;
  }
  appliedToken = activeFolder.token;
  detail.value = null;
  const path = activeFolder.localPath;
  if (String(path ?? "").trim().startsWith("media://")) {
    stack.value = [];
    resetBrowser();
    return;
  }
  stack.value = path ? [{ path, name: activeFolder.name || folderName.value }] : [];
  resetBrowser();
  if (path) openDir(path);
}

onMounted(applyFolder);
onActivated(() => {
  if (skipFirstActivate) {
    skipFirstActivate = false;
    return;
  }
  applyFolder();
});
</script>

<template>
  <PageShell fill :title="folderName" :description="$t('sync.files.description')">
    <div class="toolbar">
      <div class="toolbar-group">
        <button type="button" class="btn" @click="goUp">{{ $t("files.remote.goUp") }}</button>
        <button type="button" class="btn" :disabled="loading || !currentPath" @click="refresh">{{ $t("common.refresh") }}</button>
      </div>
    </div>

    <div class="browser-location">
      <div class="crumbs">
        <template v-for="(crumb, index) in stack" :key="crumb.path">
          <button v-if="index < stack.length - 1" type="button" class="crumb" @click="goToCrumb(index)">{{ crumb.name }}</button>
          <span v-else class="crumb current">{{ crumb.name }}</span>
          <span v-if="index < stack.length - 1" class="separator">/</span>
        </template>
      </div>
      <span class="current-path" :title="currentPath">{{ currentPath || "—" }}</span>
    </div>

    <div v-if="error" class="notice">{{ error }}</div>

    <DataTable
      class="table-body"
      row-key="path"
      :columns="columns"
      :rows="entries"
      :selectable="false"
      :loading="loading"
      :clickable="true"
      :empty-text="$t('files.currentEmpty')"
      @row-dblclick="openEntry"
    >
      <template #cell-name="{ row }">
        <span class="file-mark" :class="row.isDir ? 'dir' : 'doc'"><AppIcon :name="fileIconName(row)" /></span>
        <span class="file-name" :title="row.name">{{ row.name }}</span>
      </template>
      <template #cell-type="{ row }">{{ row.isDir ? $t("files.folder") : $t("files.file") }}</template>
      <template #cell-size="{ row }">{{ row.isDir ? "—" : formatSize(row.size) }}</template>
      <template #cell-modified="{ row }">{{ formatTime(row.modified) }}</template>
      <template #cell-actions="{ row }">
        <div class="row-actions">
          <button type="button" class="btn" @click.stop="openEntry(row)">{{ $t("common.open") }}</button>
          <button v-if="!row.isDir" type="button" class="btn" @click.stop="detail = row">{{ $t("files.remote.detail") }}</button>
        </div>
      </template>
    </DataTable>

    <div class="toolbar table-footer">
      <div class="toolbar-group">
        <span class="toolbar-text">{{ $t("files.itemCount", { count: entries.length }) }}</span>
      </div>
    </div>

    <div v-if="detail" class="dialog-mask" @click.self="detail = null">
      <div class="dialog dialog-wide">
        <h3 class="dialog-title">{{ $t("files.remote.detail") }}</h3>
        <dl class="detail-list">
          <dt>{{ $t("common.name") }}</dt><dd>{{ detail.name }}</dd>
          <dt>{{ $t("common.type") }}</dt><dd>{{ detail.isDir ? $t("files.folder") : $t("files.file") }}</dd>
          <dt>{{ $t("common.path") }}</dt><dd>{{ detail.path }}</dd>
          <dt>{{ $t("common.size") }}</dt><dd>{{ detail.isDir ? "—" : formatSize(detail.size, "0 B") }}</dd>
          <dt>{{ $t("common.modified") }}</dt><dd>{{ formatTime(detail.modified) }}</dd>
        </dl>
        <div class="dialog-actions">
          <button type="button" class="btn" @click="detail = null">{{ $t("common.close") }}</button>
        </div>
      </div>
    </div>
  </PageShell>
</template>

<style scoped>
.browser-location {
  display: flex;
  align-items: center;
  gap: 16px;
  min-width: 0;
  padding: 10px 12px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--panel);
}
.crumbs { display: flex; flex: none; align-items: center; white-space: nowrap; }
.crumb { padding: 0; border: 0; background: transparent; color: var(--brand); }
.crumb.current { color: var(--text); font-weight: 600; }
.separator { padding: 0 7px; color: var(--muted); }
.current-path { min-width: 0; overflow: hidden; color: var(--muted); font-size: 12px; text-overflow: ellipsis; white-space: nowrap; }
.file-name { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.table-body :deep(.col-actions) { white-space: nowrap; }
.dialog-wide { width: 540px; }
.detail-list { display: grid; grid-template-columns: 90px minmax(0, 1fr); gap: 10px 14px; margin: 0; font-size: 13px; }
.detail-list dt { color: var(--muted); }
.detail-list dd { margin: 0; word-break: break-all; }
@media (max-width: 760px) {
  .browser-location { align-items: flex-start; flex-direction: column; gap: 6px; }
  .current-path { max-width: 100%; }
}
</style>
