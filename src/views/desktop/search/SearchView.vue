<!--
 * 搜索（桌面端）：与移动端 SearchView 拆分，针对桌面操作优化。
 * 本地结果查询 nas_res_file，远端结果复用 docList(key)，关键字写入搜索历史。
 * 可预览格式（图片/音频/视频/文本）点击后在弹层中打开，与首页 / 公共空间一致；
 * 支持键盘 ↑/↓ 选择结果、Enter 打开、Esc 关闭弹层。
 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import { computed, onActivated, onBeforeUnmount, onMounted, ref, watch } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import ScPage from "@/components/ScPage.vue";
import ScCard from "@/components/ScCard.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import ScTabs from "@/components/ScTabs.vue";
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
// 本地 / 远端切换：ScTabs 只管显示与选中，重搜副作用留在页面
const tabs = [
  { key: "local", labelKey: "search.result.local" },
  { key: "remote", labelKey: "common.space.remote" },
];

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
  return key && key !== "NONE" ? t(`common.type.${key.toLowerCase()}`) : "";
});

usePageToast({ error });

// 目录映射只需加载一次；搜索请求到来时按该 promise 等待就绪，不阻塞页面激活。
let foldersPromise = null;
function ensureFolders() {
  if (!foldersPromise) {
    foldersPromise = loadFolderMap().then((list) => {
      folders.value = list;
      return list;
    });
  }
  return foldersPromise;
}

// 已处理的请求序号：watch 与 onActivated 都不会重复消费同一次请求；初值 0 保证
// 「请求先发出、搜索页随后挂载」时仍能补消费一次。
let handledRequestId = 0;

// 消费一次来自顶栏/首页/文档库的搜索请求：先重置上一次的结果，带关键词则立即执行搜索。
// docSearch.requestId 让「搜索页签已激活」时也能收到新请求（此时 onActivated 不触发）。
function applySearchRequest() {
  if (docSearch.requestId === handledRequestId) {
    return false;
  }
  handledRequestId = docSearch.requestId;
  const seed = String(docSearch.keyword ?? "").trim();
  docSearch.keyword = "";
  keyword.value = "";
  submitted.value = "";
  searched.value = false;
  results.value = [];
  activeIndex.value = -1;
  error.value = "";
  if (seed) {
    performSearch(seed);
    return true;
  }
  return false;
}

watch(() => docSearch.requestId, applySearchRequest);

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

// 每次搜索递增序号，过期响应直接丢弃，避免连续搜索时旧结果覆盖新结果。
let searchSeq = 0;

async function performSearch(value = keyword.value) {
  const text = String(value ?? "").trim();
  keyword.value = text;
  const seq = ++searchSeq;
  if (!text) {
    searched.value = false;
    results.value = [];
    activeIndex.value = -1;
    loading.value = false;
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

    let rows = [];
    if (tab.value === "local") {
      // 目录映射就绪后再解析本地路径，不阻塞页面激活。
      const map = await ensureFolders();
      rows = ((await localSearch(text, 50, kind.value)) ?? []).map((row) => ({
        key: `local-${row.id}`,
        resType: 0,
        resId: "",
        type: row.fileType,
        kind: row.kind,
        name: row.name,
        path: row.path,
        realPath: resolveLocalPath(row.path, row.folderId, map),
        time: row.modifyTime,
        meta: row.path,
      }));
    } else {
      const page = await docList(kind.value, "0", 1, 50, text);
      rows = (page?.items ?? []).map((row) => ({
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
    // 已有更新的搜索请求，丢弃本次过期响应
    if (seq !== searchSeq) {
      return;
    }
    results.value = rows;
    // 搜索完成后默认选中第一条，方便直接 Enter 打开
    activeIndex.value = results.value.length ? 0 : -1;
  } catch (e) {
    if (seq !== searchSeq) {
      return;
    }
    error.value = errorText(e);
    results.value = [];
  } finally {
    if (seq === searchSeq) {
      loading.value = false;
    }
  }
}

// ScTabs 的 @change 只在实际变化时触发；此时 v-model 已更新 tab
function onTabChange() {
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

onMounted(() => {
  document.addEventListener("keydown", onKeydown);
  ensureFolders();
  if (!applySearchRequest() && !searched.value) {
    loadHistory();
  }
});

onBeforeUnmount(() => {
  document.removeEventListener("keydown", onKeydown);
});

onActivated(() => {
  // 目录映射后台补齐，不阻塞顶栏带来的搜索请求。
  ensureFolders();
  if (applySearchRequest()) {
    return;
  }
  if (!searched.value) {
    loadHistory();
  }
});
</script>

<template>
  <ScPage :title="$t('common.action.search')">
    <div class="search-page">
      <form class="search-form" @submit.prevent="performSearch()">
        <ScIcon name="search" :size="18" color="var(--muted)" />
        <input
          v-model="keyword"
          type="text"
          class="search-input"
          :placeholder="$t('home.search.hint')"
          :aria-label="$t('home.search.hint')"
        />
        <button
          v-if="keyword"
          type="button"
          class="clear-button"
          :aria-label="$t('common.action.clear')"
          @click="keyword = ''; searched = false; results = []; activeIndex = -1"
        >
          <ScIcon name="close" />
        </button>
        <ScButton type="primary" native-type="submit" class="search-button">{{ $t("common.action.search") }}</ScButton>
      </form>

      <p v-if="kindTitle" class="kind-hint">{{ $t("search.result.inCategory", { name: kindTitle }) }}</p>

      <template v-if="!searched">
        <ScCard v-if="history.length" flush class="history">
          <div class="panel-head">
            <span>{{ $t("search.base.history") }}</span>
            <button type="button" class="text-button" @click="clearHistory">
              {{ $t("common.action.clear") }}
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
        </ScCard>
        <p class="search-tip">{{ $t("search.base.tip") }}</p>
      </template>

      <template v-else>
        <ScTabs v-model="tab" :items="tabs" :aria-label="$t('common.action.search')" @change="onTabChange" />

        <p v-if="loading" class="search-tip">{{ $t("common.state.loading") }}</p>
        <p v-else-if="!results.length" class="search-tip">{{ $t("search.result.empty") }}</p>
        <ScCard v-else flush class="result-list">
          <ScList :divided="false">
            <ScListItem
              v-for="(row, index) in results"
              :key="row.key"
              :active="index === activeIndex"
              @click="openResult(row)"
              @mouseenter="activeIndex = index"
            >
              <template #icon><ScIcon :name="fileIconName(row)" /></template>
              <span class="result-name">{{ row.name }}</span>
              <span class="result-meta">
                {{ row.meta || $t("common.resource.file") }} · {{ formatShortTime(row.time) }}
              </span>
            </ScListItem>
          </ScList>
        </ScCard>
      </template>
    </div>

    <FilePreviewOverlay :viewer="viewer" :viewer-images="viewerImages" :viewer-audios="viewerAudios" :viewer-src="viewerSrc"
      :text-content="textContent" :text-name="textName" :text-loading="textLoading" @close="closeViewer"
      @delete="performSearch()" />
  </ScPage>
</template>

<style scoped>
.search-page {
  max-width: 860px;
}

.kind-hint {
  margin: 10px 0 0;
  color: var(--sc-primary);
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
  margin-bottom: 12px;
}

.search-form:focus-within {
  border-color: var(--sc-primary);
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
  color: var(--sc-primary);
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
  border-color: var(--sc-primary);
  color: var(--sc-primary);
}

.search-tip {
  padding: 48px 8px;
  color: var(--muted);
  font-size: 13px;
  text-align: center;
}

/* 搜索结果：行骨架由 ScList + ScListItem 承担；这里只保留透传默认槽的两行文案样式 */
.result-name {
  display: block;
  overflow: hidden;
  color: var(--sc-on-surface);
  font-size: var(--sc-font-md);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.result-meta {
  display: block;
  overflow: hidden;
  color: var(--sc-on-surface-variant);
  font-size: var(--sc-font-xs);
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* activeIndex 键盘高亮：ScListItem 的激活态需穿透到自定义标题 */
:deep(.sc-list-item--active) .result-name {
  color: var(--sc-primary);
}

</style>
