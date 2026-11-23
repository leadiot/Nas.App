/**
 * 公共空间视图
 */
<script setup>
import { computed, onBeforeUnmount, onMounted, reactive, ref } from "vue";
import ColumnSettings from "@/components/ColumnSettings.vue";
import DataTable from "@/components/DataTable.vue";
import PageShell from "@/components/PageShell.vue";
import AudioPlayerView from "@/views/viewer/AudioPlayerView.vue";
import ImagePlayerView from "@/views/viewer/ImagePlayerView.vue";
import VideoPlayerView from "@/views/viewer/VideoPlayerView.vue";
import TextViewerView from "@/views/viewer/TextViewerView.vue";
import { remoteMediaUrl, remoteOpen, remoteText } from "@/api";
import { useRemoteExplorer } from "@/composables/useRemoteExplorer";
import { t } from "@/i18n";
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
  formatSize,
  formatTime,
} = useRemoteExplorer({ space: "public" });

const columnPanelOpen = ref(false);

const IMAGE_EXT = ["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "avif"];
const AUDIO_EXT = ["mp3", "wav", "flac", "aac", "ogg", "m4a", "wma"];
const VIDEO_EXT = ["mp4", "mkv", "webm", "mov", "avi", "flv", "wmv", "m4v"];
const TEXT_EXT = [
  "txt", "md", "markdown", "json", "js", "mjs", "cjs", "ts", "tsx", "jsx",
  "css", "scss", "less", "html", "htm", "xml", "yml", "yaml", "ini", "conf",
  "log", "csv", "tsv", "py", "rs", "go", "java", "kt", "c", "h", "cpp", "hpp",
  "cs", "sh", "bash", "ps1", "bat", "sql", "toml", "env", "properties", "vue",
];

// 预览地址由服务端流式返回，无需下载到本地
const mediaUrls = reactive(new Map());
const viewer = ref(null);
const opening = ref(false);

// 文本预览内容
const textContent = ref("");
const textName = ref("");
const textLoading = ref(false);

// 未知类型文件：提示改用系统应用打开
const unknown = ref(null);
const unknownBusy = ref(false);

function mediaKind(name) {
  const ext = String(name ?? "").split(".").pop()?.toLowerCase() ?? "";
  if (IMAGE_EXT.includes(ext)) {
    return "image";
  }
  if (AUDIO_EXT.includes(ext)) {
    return "audio";
  }
  if (VIDEO_EXT.includes(ext)) {
    return "video";
  }
  if (TEXT_EXT.includes(ext)) {
    return "text";
  }
  return "";
}

function errorText(e) {
  return e instanceof Error ? e.message : String(e);
}

async function ensureUrl(row) {
  if (mediaUrls.has(row.id)) {
    return mediaUrls.get(row.id);
  }

  const url = await remoteMediaUrl(row.id);
  mediaUrls.set(row.id, url);
  return url;
}

const viewerImages = computed(() => {
  if (viewer.value?.kind !== "image") {
    return [];
  }

  return viewer.value.rows.map((row) => ({
    name: row.name,
    url: mediaUrls.get(row.id) || "",
  }));
});

const viewerSrc = computed(() => {
  const row = viewer.value?.rows[viewer.value?.index];
  return row ? mediaUrls.get(row.id) || "" : "";
});

async function openMedia(row) {
  const kind = mediaKind(row.name);
  if (!kind) {
    error.value = t("files.remote.unsupported");
    return;
  }
  if (opening.value) {
    return;
  }

  opening.value = true;
  error.value = "";

  try {
    if (kind === "text") {
      // 文本不走媒体地址，直接取回内容交给文本查看器
      textLoading.value = true;
      textContent.value = "";
      textName.value = row.name;
      viewer.value = { kind, rows: [row], index: 0 };
      textContent.value = await remoteText(row.id);
      return;
    }

    const rows = items.value.filter(
      (item) => item.type !== FILE_TYPE.DIR && mediaKind(item.name) === kind,
    );
    const siblings = rows.length ? rows : [row];
    await Promise.all(siblings.map(ensureUrl));
    const index = Math.max(0, siblings.findIndex((item) => item.id === row.id));
    viewer.value = { kind, rows: siblings, index };
  } catch (e) {
    error.value = errorText(e);
    viewer.value = null;
  } finally {
    textLoading.value = false;
    opening.value = false;
  }
}

async function onRowDblclick(row) {
  if (row.type === FILE_TYPE.DIR) {
    enter(row);
    return;
  }

  if (!mediaKind(row.name)) {
    unknown.value = { row };
    return;
  }

  await openMedia(row);
}

function closeUnknown() {
  if (unknownBusy.value) {
    return;
  }
  unknown.value = null;
}

async function openWithSystem() {
  if (!unknown.value || unknownBusy.value) {
    return;
  }

  unknownBusy.value = true;
  error.value = "";

  try {
    await remoteOpen(unknown.value.row.id, unknown.value.row.name);
    unknown.value = null;
  } catch (e) {
    error.value = errorText(e);
    unknown.value = null;
  } finally {
    unknownBusy.value = false;
  }
}

function closeViewer() {
  viewer.value = null;
  textContent.value = "";
  textName.value = "";
}

function onKeydown(event) {
  if (event.key === "Escape") {
    closeViewer();
  }
}

function rowClass(row) {
  return row.type === FILE_TYPE.DIR ? "clickable" : "";
}

onMounted(async () => {
  document.addEventListener("keydown", onKeydown);
  await loadColumns();
  await load();
});

onBeforeUnmount(() => {
  document.removeEventListener("keydown", onKeydown);
});
</script>

<template>
  <PageShell fill :title="$t('files.remote.public')" :description="$t('files.remote.description')">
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
      @row-click="toggle" @row-dblclick="onRowDblclick">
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

    <div v-if="unknown" class="dialog-mask" @click.self="closeUnknown">
      <div class="dialog">
        <h3 class="dialog-title">{{ $t("files.remote.unknownTitle") }}</h3>
        <p class="dialog-text">{{ $t("files.remote.unknownMessage", { name: unknown.row.name }) }}</p>
        <div class="dialog-actions">
          <button type="button" class="btn" :disabled="unknownBusy" @click="closeUnknown">
            {{ $t("common.cancel") }}
          </button>
          <button type="button" class="btn primary" :disabled="unknownBusy" @click="openWithSystem">
            {{ unknownBusy ? $t("files.remote.opening") : $t("files.remote.openWithSystem") }}
          </button>
        </div>
      </div>
    </div>

    <div v-if="viewer" class="viewer-mask" @click.self="closeViewer">
      <div class="viewer-box">
        <div class="viewer-head">
          <!-- 图片查看器与文本查看器已内置文件名与工具栏，这里不再重复展示 -->
          <span v-if="viewer.kind !== 'image' && viewer.kind !== 'text'" class="viewer-title"
            :title="viewer.rows[viewer.index]?.name">
            {{ viewer.rows[viewer.index]?.name }}
          </span>
          <span v-else class="viewer-title"></span>
          <button type="button" class="btn" @click="closeViewer">
            {{ $t("common.close") }}
          </button>
        </div>

        <ImagePlayerView v-if="viewer.kind === 'image'" class="viewer-player" :images="viewerImages"
          :default-index="viewer.index" />
        <div v-else-if="viewer.kind === 'text'" class="viewer-player text-stage">
          <p v-if="textLoading" class="viewer-loading">{{ $t("common.loading") }}</p>
          <TextViewerView v-else :text="textContent" :name="textName" />
        </div>
        <AudioPlayerView v-else-if="viewer.kind === 'audio'" class="viewer-player" :src="viewerSrc"
          :name="viewer.rows[viewer.index]?.name" />
        <VideoPlayerView v-else class="viewer-player" :src="viewerSrc" :name="viewer.rows[viewer.index]?.name" />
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

.viewer-mask {
  position: fixed;
  inset: 0;
  z-index: 55;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 24px;
  background: rgba(0, 0, 0, 0.55);
}

.viewer-box {
  display: flex;
  flex-direction: column;
  gap: 8px;
  width: min(1100px, 94vw);
  height: min(820px, 88vh);
}

.viewer-head {
  display: flex;
  align-items: center;
  gap: 12px;
}

.viewer-title {
  flex: 1;
  overflow: hidden;
  color: #fff;
  font-size: 13px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.viewer-player {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
}

.text-stage {
  background: var(--panel);
  border-radius: 8px;
}

.viewer-loading {
  display: flex;
  flex: 1;
  align-items: center;
  justify-content: center;
  color: var(--muted);
  font-size: 13px;
}
</style>
