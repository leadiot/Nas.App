<!-- 桌面端文档库（通用）：按 kind 平铺浏览远端同类型文档，双击文件用桌面端查看器打开。 -->
<!-- viewer 取值：text | image | audio | video | unsupported（与移动端 DocLibraryView 约定一致）。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
import { computed, onMounted, reactive, ref, watch } from "vue";
import { t } from "@/i18n";
import ScPage from "@/components/ScPage.vue";
import ScTable from "@/components/ScTable.vue";
import ScIcon from "@/components/ScIcon.vue";
import ImageViewerView from "@/views/desktop/viewer/ImageViewerView.vue";
import TextViewerView from "@/views/desktop/viewer/TextViewerView.vue";
import VideoPlayerView from "@/views/desktop/viewer/VideoPlayerView.vue";
import { useAudioPlayer } from "@/composables/useAudioPlayer";
import { remoteMediaUrl, remoteText } from "@/api";
import { FILE_KIND, FILE_TYPE } from "@/enums";
import { useDocExplorer } from "@/composables/useDocExplorer";
import { fileIconName } from "@/utils/fileIcon";

const props = defineProps({
  kind: { type: Number, required: true },
  viewer: { type: String, required: true },
});

// 六类文档页共用本视图，页头标题用 doc.*Title（传达"同一类型文档集合"概念），
// 与 desktopNav.js 的 titleKey 保持一致；移动端顶栏由 mobileNav 覆盖为简短 doc.*。
const TITLE_KEYS = {
  [FILE_KIND.TEXT]: "doc.text.title",
  [FILE_KIND.IMAGE]: "doc.image.title",
  [FILE_KIND.AUDIO]: "doc.audio.title",
  [FILE_KIND.VIDEO]: "doc.video.title",
  [FILE_KIND.OFFICE]: "doc.office.title",
  [FILE_KIND.ARCHIVE]: "doc.archive.title",
};
const titleKey = computed(() => TITLE_KEYS[props.kind] ?? "doc.text.title");
const title = computed(() => t(titleKey.value));
const description = computed(() => t(titleKey.value.replace("Title", "Description")));

const explorer = useDocExplorer({ kind: props.kind });
const {
  columns,
  items,
  total,
  totalPages,
  page,
  canPrev,
  canNext,
  loading,
  error,
  keyword,
  key,
  load,
  changePage,
  applySearch,
  clearSearch,
  formatSize,
  formatTime,
} = explorer;

const notice = ref("");
const audio = useAudioPlayer();
let audioQueueId = "";

// 桌面端查看器弹层（与远端文件页一致）。
const mediaUrls = reactive(new Map());
const viewerState = ref(null);
const opening = ref(false);
const textContent = ref("");
const textName = ref("");
const textLoading = ref(false);

// 文档库已按 kind 过滤，同层非目录条目即为可播放兄弟项。
const siblingRows = computed(() => items.value.filter((row) => row.type !== FILE_TYPE.DIR));

function ensureUrl(row) {
  if (mediaUrls.has(row.id)) return Promise.resolve(mediaUrls.get(row.id));
  return remoteMediaUrl(row.id).then((url) => {
    mediaUrls.set(row.id, url);
    return url;
  });
}

const viewerImages = computed(() => {
  if (viewerState.value?.kind !== "image") return [];
  return viewerState.value.rows.map((row) => {
    const url = mediaUrls.get(row.id) || "";
    // 透传原始行字段（size / path 等），path 给播放器显示原图，photoPath 保留服务器虚拟路径。
    return {
      ...row,
      name: row.name,
      url,
      path: url,
      photoPath: row.path,
      id: String(row.id ?? ""),
      resId: String(row.id ?? ""),
    };
  });
});

function viewerAudiosFromRows(rows) {
  return rows.map((row) => ({
    name: row.name,
    path: mediaUrls.get(row.id) || "",
    resId: String(row.id ?? ""),
    local: false,
  }));
}

const viewerSrc = computed(() => {
  const row = viewerState.value?.rows[viewerState.value?.index];
  return row ? mediaUrls.get(row.id) || "" : "";
});

function showNotice(message) {
  notice.value = message;
}

async function openText(row) {
  if (opening.value) return;
  opening.value = true;
  textLoading.value = true;
  textContent.value = "";
  textName.value = row.name;
  try {
    // 先置位查看器再取内容，加载中由外层占位提示（与远端文件页一致）
    viewerState.value = { kind: "text", rows: [row], index: 0 };
    textContent.value = await remoteText(row.id);
  } catch (err) {
    viewerState.value = null;
    showNotice(err?.message || t("files.remote.unsupported"));
  } finally {
    textLoading.value = false;
    opening.value = false;
  }
}

async function openMedia(row, kind) {
  if (opening.value) return;
  opening.value = true;
  notice.value = "";
  try {
    const rows = siblingRows.value;
    const siblings = rows.length ? rows : [row];
    // 预加载同层所有可播放项的预览地址，保证翻页流畅（与远端文件页一致）
    await Promise.all(siblings.map(ensureUrl));
    const index = Math.max(0, siblings.findIndex((item) => item.id === row.id));
    if (kind === "audio") {
      audio.loadQueue(viewerAudiosFromRows(siblings), index);
      audioQueueId = audio.state.queueId;
      audio.openOverlay();
      return;
    }
    viewerState.value = { kind, rows: siblings, index };
  } catch (err) {
    viewerState.value = null;
    showNotice(err?.message || t("files.remote.unsupported"));
  } finally {
    opening.value = false;
  }
}

// 桌面端文档库没有目录概念，列表项均为同类型文档，双击即用对应查看器打开。
function onRowDblClick(row) {
  notice.value = "";
  if (props.viewer === "text") {
    openText(row);
  } else if (props.viewer === "unsupported") {
    showNotice(t("doc.base.unsupported"));
  } else if (props.viewer === "image" || props.viewer === "audio" || props.viewer === "video") {
    openMedia(row, props.viewer);
  }
}

function onPlayerClose() {
  viewerState.value = null;
}

onMounted(load);

// 搜索关键词变化后清空提示。
watch(key, () => {
  notice.value = "";
});

// 浮层删除源文件后刷新文档列表；只认本页载入的队列，避免其它页删歌误刷新。
watch(
  () => audio.state.deleteSeq,
  () => {
    if (audioQueueId && audio.state.queueId === audioQueueId) load();
  },
);
</script>

<template>
  <ScPage fill :title="title" :description="description">
    <template #actions>
      <ScInputGroup>
        <input
          v-model="keyword"
          class="input"
          type="search"
          :placeholder="t('files.table.searchPlaceholder')"
          @keyup.enter="applySearch"
          @keyup.esc="clearSearch"
        />
        <ScButton @click="applySearch">
          {{ t("common.action.search") }}
        </ScButton>
      </ScInputGroup>
      <ScButton icon :title="t('common.action.refresh')" :aria-label="t('common.action.refresh')" :disabled="loading" @click="load">
        <ScIcon name="refresh" />
      </ScButton>
    </template>

    <div v-if="error" class="notice">{{ error }}</div>
    <div v-else-if="notice" class="notice">{{ notice }}</div>

    <ScTable
      class="table-body"
      :columns="columns"
      :rows="items"
      :selectable="false"
      :loading="loading"
      :clickable="true"
      :empty-text="key ? t('files.table.emptyFiltered') : t('files.list.empty')"
      @row-dblclick="onRowDblClick"
    >
      <template #cell-name="{ row }">
        <span class="file-mark" :class="row.type === FILE_TYPE.DIR ? 'dir' : 'doc'">
          <ScIcon :name="fileIconName(row)" />
        </span>
        <span class="file-name">{{ row.label || row.name }}</span>
      </template>
      <template #cell-type="{ row }">
        {{ row.type === FILE_TYPE.DIR ? t("common.resource.folder") : t("common.resource.file") }}
      </template>
      <template #cell-size="{ row }">
        {{ row.type === FILE_TYPE.DIR ? "—" : formatSize(row.size) }}
      </template>
      <template #cell-modified="{ row }">{{ formatTime(row) }}</template>
    </ScTable>

    <div class="toolbar table-footer">
      <div class="toolbar-group">
        <span class="toolbar-text">{{ t("files.table.summary", { total, selected: 0 }) }}</span>
        <div class="pager">
          <ScButton :disabled="!canPrev || loading" @click="changePage(-1)">
            {{ t("files.list.prevPage") }}
          </ScButton>
          <span class="pager-text">{{ t("files.table.pageInfo", { page, pages: totalPages || 1 }) }}</span>
          <ScButton :disabled="!canNext || loading" @click="changePage(1)">
            {{ t("files.list.nextPage") }}
          </ScButton>
        </div>
      </div>
    </div>

    <div v-if="viewerState" class="viewer-mask" @click.self="onPlayerClose">
      <div class="viewer-box">
        <ImageViewerView
          v-if="viewerState.kind === 'image'"
          class="viewer-player-image"
          :images="viewerImages"
          :default-index="viewerState.index"
          @close="onPlayerClose"
          @delete="load"
        />
        <div v-else-if="viewerState.kind === 'text'" class="viewer-player text-stage">
          <p v-if="textLoading" class="viewer-loading">{{ t("common.state.loading") }}</p>
          <TextViewerView v-else :text="textContent" :name="textName" @close="onPlayerClose" />
        </div>
        <VideoPlayerView
          v-else-if="viewerState.kind === 'video'"
          class="viewer-player"
          :src="viewerSrc"
          :name="viewerState.rows[viewerState.index]?.name || ''"
          @close="onPlayerClose"
        />
      </div>
    </div>
  </ScPage>
</template>

<style scoped>
/* 仅搜索框，右对齐；不重复全局 .toolbar 的其他规则 */
.doc-toolbar {
  justify-content: flex-end;
}

.viewer-mask {
  position: fixed;
  inset: 0;
  z-index: 1000;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 24px;
  background: var(--sc-overlay-strong);
}
.viewer-box {
  display: flex;
  flex-direction: column;
  gap: 8px;
  width: min(1100px, 94vw);
  height: min(820px, 88vh);
}
.viewer-player {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
}
/* 图片播放器自带 row 布局（图片区 + 右侧信息栏），不套 column。 */
.viewer-player-image {
  display: flex;
  flex: 1;
  min-width: 0;
  min-height: 0;
}
.text-stage {
  background: var(--sc-surface);
  border-radius: var(--sc-radius-md);
}
.viewer-loading {
  display: flex;
  flex: 1;
  align-items: center;
  justify-content: center;
  color: var(--sc-on-surface-hint);
  font-size: 13px;
}
</style>
