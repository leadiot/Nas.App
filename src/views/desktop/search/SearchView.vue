<!--
 * 搜索（桌面端）：与移动端 SearchView 拆分，针对桌面操作优化。
 * 本地结果查询 nas_res_file，远端结果复用 docList(key)，关键字写入搜索历史。
 * 可预览格式（图片/音频/视频/文本）点击后在弹层中打开，与首页 / 公共空间一致；
 * 支持键盘 ↑/↓ 选择结果、Enter 打开、Esc 关闭弹层。
 -->
<script setup>
import { computed, onActivated, onBeforeUnmount, onMounted, ref, watch } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import PageShell from "@/components/PageShell.vue";
import {
  docList,
  localSearch,
  searchHistoryAdd,
  searchHistoryClear,
  searchHistoryList,
} from "@/api";
import { usePageToast } from "@/composables/useToast";
import { FILE_KIND } from "@/enums";
import { t } from "@/i18n";
import { errorText, formatShortTime } from "@/utils/format";
import { fileIconName } from "@/utils/fileIcon";
import { docSearch } from "@/views/common/docSearch";
import { loadFolderMap, normalizeKind, openHomeFile, recordAccess, resolveLocalPath } from "@/views/common/openFile";
import FilePreviewOverlay from "@/components/FilePreviewOverlay.vue";
import { useFilePreview } from "@/composables/useFilePreview";

const keyword = ref("");
const submitted = ref("");
const tab = ref("local");
const history = ref([]);
const results = ref([]);
const folders = ref([]);
const loading = ref(false);
const error = ref("");
const searched = ref(false);
// 键盘 / 鼠标当前选中的结果索引（↑↓ 移动、Enter 打开）
const activeIndex = ref(-1);

// 文件预览弹层：复用公共 composable；兄弟列表取当前搜索结果中的同类项，打开后写入访问历史
const {
  viewer,
  viewerImages,
  viewerAudios,
  viewerSrc,
  textContent,
  textName,
  textLoading,
  openMedia,
  closeViewer,
} = useFilePreview({
  getSiblings: (row, kind) => results.value.filter((item) => normalizeKind(item.kind, item.name) === kind),
  onOpened: async (row) => {
    await recordAccess(row);
  },
  onError: (message) => {
    error.value = message;
  },
});

// 从文档分类页进入时按该分类过滤（原生 SearchActivity 接收 kind 参数）
const kind = computed(() => docSearch.kind);
const kindTitle = computed(() => {
  const key = Object.entries(FILE_KIND).find(([, value]) => value === kind.value)?.[0];
  return key && key !== "NONE" ? t(`doc.${key.toLowerCase()}`) : "";
});

usePageToast({ error });

// KeepAlive 缓存下切换入口分类时，清空上一次的结果，避免展示其它分类的搜索内容
watch(kind, () => {
  keyword.value = "";
  submitted.value = "";
  searched.value = false;
  results.value = [];
  activeIndex.value = -1;
});

async function loadHistory() {
  try {
    history.value = (await searchHistoryList(20)) ?? [];
  } catch {
    history.value = [];
  }
}

async function clearHistory() {
  try {
    await searchHistoryClear();
    history.value = [];
  } catch (e) {
    error.value = errorText(e);
  }
}

async function performSearch(value = keyword.value) {
  const text = String(value ?? "").trim();
  keyword.value = text;
  if (!text) {
    searched.value = false;
    results.value = [];
    activeIndex.value = -1;
    return;
  }

  submitted.value = text;
  searched.value = true;
  loading.value = true;
  results.value = [];
  activeIndex.value = -1;
  try {
    await searchHistoryAdd(text);
    history.value = (await searchHistoryList(20)) ?? [];

    if (tab.value === "local") {
      const rows = (await localSearch(text, 50, kind.value)) ?? [];
      results.value = rows.map((row) => ({
        key: `local-${row.id}`,
        resType: 0,
        resId: "",
        type: row.fileType,
        kind: row.kind,
        name: row.name,
        path: row.path,
        realPath: resolveLocalPath(row.path, row.folderId, folders.value),
        time: row.modifyTime,
        meta: row.path,
      }));
    } else {
      const page = await docList(kind.value, "0", 1, 50, text);
      results.value = (page?.items ?? []).map((row) => ({
        key: `remote-${row.id}`,
        resType: 1,
        resId: row.id,
        type: row.type,
        kind: Number(row.kind ?? 0),
        name: row.name,
        path: row.path,
        realPath: "",
        time: row.updateTime || row.modifyTime,
        meta: row.path,
      }));
    }
    // 搜索完成后默认选中第一条，方便直接 Enter 打开
    activeIndex.value = results.value.length ? 0 : -1;
  } catch (e) {
    error.value = errorText(e);
    results.value = [];
  } finally {
    loading.value = false;
  }
}

function switchTab(next) {
  if (tab.value === next) {
    return;
  }
  tab.value = next;
  if (searched.value) {
    performSearch();
  }
}

function useHistory(item) {
  keyword.value = item.keyword;
  performSearch(item.keyword);
}

async function openResult(row) {
  // 可预览格式（图片/音频/视频/文本）走弹层；不支持的类型回落原跳转查看器
  const previewed = await openMedia(row);
  if (!previewed) {
    await openHomeFile(row, folders.value);
  }
}

// 桌面键盘交互：↑↓ 移动选中、Enter 打开（输入框聚焦时 Enter 仍触发搜索）；弹层的 Esc 关闭由预览 composable 处理
function onKeydown(event) {
  if (!searched.value || !results.value.length) {
    return;
  }
  if (event.key === "ArrowDown") {
    event.preventDefault();
    activeIndex.value = Math.min(activeIndex.value + 1, results.value.length - 1);
  } else if (event.key === "ArrowUp") {
    event.preventDefault();
    activeIndex.value = Math.max(activeIndex.value - 1, 0);
  } else if (event.key === "Enter") {
    const tag = document.activeElement?.tagName;
    if (tag === "INPUT" || tag === "TEXTAREA") {
      return;
    }
    const row = results.value[activeIndex.value];
    if (row) {
      event.preventDefault();
      openResult(row);
    }
  }
}

// 消费顶栏/首页搜索入口带来的初始关键词（只生效一次）。
function consumePendingKeyword() {
  const seed = String(docSearch.keyword ?? "").trim();
  if (!seed) {
    return false;
  }
  docSearch.keyword = "";
  performSearch(seed);
  return true;
}

onMounted(async () => {
  document.addEventListener("keydown", onKeydown);
  folders.value = await loadFolderMap();
  loadHistory();
});

onBeforeUnmount(() => {
  document.removeEventListener("keydown", onKeydown);
});

onActivated(async () => {
  // 本地结果需要同步目录映射，首次激活先补齐。
  if (!folders.value.length) {
    folders.value = await loadFolderMap();
  }
  if (consumePendingKeyword()) {
    return;
  }
  if (!searched.value) {
    loadHistory();
  }
});
</script>

<template>
  <PageShell :title="$t('search.title')">
    <div class="search-page">
      <form class="search-form" @submit.prevent="performSearch()">
        <AppIcon name="search" class="search-icon" />
        <input
          v-model="keyword"
          type="search"
          class="search-input"
          :placeholder="$t('home.searchHint')"
          :aria-label="$t('home.searchHint')"
        />
        <button
          v-if="keyword"
          type="button"
          class="clear-button"
          :aria-label="$t('common.clear')"
          @click="keyword = ''; searched = false; results = []; activeIndex = -1"
        >
          <AppIcon name="close" />
        </button>
        <button type="submit" class="btn btn-primary search-button">{{ $t("common.search") }}</button>
      </form>

      <p v-if="kindTitle" class="kind-hint">{{ $t("search.inCategory", { name: kindTitle }) }}</p>

      <template v-if="!searched">
        <section v-if="history.length" class="panel history">
          <div class="panel-head">
            <span>{{ $t("search.history") }}</span>
            <button type="button" class="text-button" @click="clearHistory">
              {{ $t("common.clear") }}
            </button>
          </div>
          <div class="history-chips">
            <button
              v-for="item in history"
              :key="item.id"
              type="button"
              class="history-chip"
              @click="useHistory(item)"
            >
              {{ item.keyword }}
            </button>
          </div>
        </section>
        <p class="search-tip">{{ $t("search.tip") }}</p>
      </template>

      <template v-else>
        <div class="tabs">
          <button
            type="button"
            class="tab"
            :class="{ active: tab === 'local' }"
            @click="switchTab('local')"
          >
            {{ $t("search.local") }}
          </button>
          <button
            type="button"
            class="tab"
            :class="{ active: tab === 'remote' }"
            @click="switchTab('remote')"
          >
            {{ $t("search.remote") }}
          </button>
        </div>

        <p v-if="loading" class="search-tip">{{ $t("common.loading") }}</p>
        <p v-else-if="!results.length" class="search-tip">{{ $t("search.empty") }}</p>
        <div v-else class="panel result-list">
          <button
            v-for="(row, index) in results"
            :key="row.key"
            type="button"
            class="result-row"
            :class="{ active: index === activeIndex }"
            @click="openResult(row)"
            @mouseenter="activeIndex = index"
          >
            <span class="result-icon"><AppIcon :name="fileIconName(row)" /></span>
            <span class="result-copy">
              <span class="result-name">{{ row.name }}</span>
              <span class="result-meta">
                {{ row.meta || $t("files.file") }} · {{ formatShortTime(row.time) }}
              </span>
            </span>
            <AppIcon name="chevron-right" class="result-arrow" />
          </button>
        </div>
      </template>
    </div>

    <FilePreviewOverlay :viewer="viewer" :viewer-images="viewerImages" :viewer-audios="viewerAudios" :viewer-src="viewerSrc"
      :text-content="textContent" :text-name="textName" :text-loading="textLoading" @close="closeViewer" />
  </PageShell>
</template>

<style scoped>
.search-page {
  max-width: 860px;
}

.kind-hint {
  margin: 10px 0 0;
  color: var(--accent);
  font-size: 12px;
}

.search-form {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 44px;
  padding: 0 6px 0 14px;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--panel);
}

.search-form:focus-within {
  border-color: var(--accent);
}

.search-icon {
  width: 18px;
  height: 18px;
  color: var(--muted);
}

.search-input {
  flex: 1;
  min-width: 0;
  border: none;
  outline: none;
  background: transparent;
  color: var(--text);
  font-size: 14px;
}

.search-button {
  flex: none;
}

.clear-button {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  border: none;
  border-radius: 50%;
  background: transparent;
  color: var(--muted);
  cursor: pointer;
}

.clear-button:hover {
  background: var(--panel-alt);
}

.panel {
  margin-top: 12px;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--panel);
}

.panel-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 12px 14px 6px;
  color: var(--muted);
  font-size: 13px;
}

.text-button {
  border: none;
  background: transparent;
  color: var(--accent);
  font-size: 13px;
  cursor: pointer;
}

.history-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  padding: 6px 14px 14px;
}

.history-chip {
  max-width: 100%;
  padding: 6px 12px;
  overflow: hidden;
  border: 1px solid var(--border);
  border-radius: 16px;
  background: var(--panel-alt);
  color: var(--text);
  font-size: 13px;
  text-overflow: ellipsis;
  white-space: nowrap;
  cursor: pointer;
}

.history-chip:hover {
  border-color: var(--accent);
  color: var(--accent);
}

.search-tip {
  padding: 48px 8px;
  color: var(--muted);
  font-size: 13px;
  text-align: center;
}

.tabs {
  display: flex;
  gap: 20px;
  margin-top: 16px;
  padding: 0 4px 8px;
  border-bottom: 1px solid var(--border);
}

.tab {
  padding: 0 0 8px;
  border: none;
  border-bottom: 2px solid transparent;
  background: transparent;
  color: var(--muted);
  font-size: 14px;
  cursor: pointer;
}

.tab.active {
  border-bottom-color: var(--accent);
  color: var(--accent);
  font-weight: 600;
}

.result-list {
  overflow: hidden;
}

.result-row {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  padding: 10px 14px;
  border: none;
  background: transparent;
  text-align: left;
  cursor: pointer;
}

.result-row:hover,
.result-row.active {
  background: var(--panel-alt);
}

.result-row.active .result-name {
  color: var(--accent);
}

.result-icon {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 36px;
  height: 36px;
  border-radius: 8px;
  background: var(--panel-alt);
  color: var(--accent);
}

.result-icon svg {
  width: 20px;
  height: 20px;
}

.result-copy {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  gap: 3px;
}

.result-name {
  overflow: hidden;
  color: var(--text);
  font-size: 14px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.result-meta {
  overflow: hidden;
  color: var(--muted);
  font-size: 11px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.result-arrow {
  width: 16px;
  height: 16px;
  color: var(--muted);
}

</style>
