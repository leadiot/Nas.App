<!--
 * 搜索（移动端）：对齐 Nas.Android SearchActivity。
 * 本地结果查询 nas_res_file，远端结果复用 docList(key)，关键字写入搜索历史。
 * 点击结果跳转对应查看器页面（与移动端公共空间一致）。
 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import { computed, onActivated, onMounted, ref, watch } from "vue";
import ScCard from "@/components/ScCard.vue";
import ScTabs from "@/components/ScTabs.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import ScPage from "@/components/ScPage.vue";
import {
  docList,
  localSearch,
  searchHistoryAdd,
  searchHistoryClear,
  searchHistoryList,
} from "@/api";
import { usePageToast } from "@/composables/useToast";
import { FILE_KIND, FILE_TYPE } from "@/enums";
import { t } from "@/i18n";
import { errorText, formatShortTime } from "@/utils/format";
import { fileIconName } from "@/utils/fileIcon";
import { docSearch } from "@/views/common/docSearch";
import { loadFolderMap, openHomeFile, resolveLocalPath } from "@/views/common/openFile";

const keyword = ref("");
const submitted = ref("");
const tab = ref("local");
const history = ref([]);
const results = ref([]);
const folders = ref([]);
const loading = ref(false);
const error = ref("");
const searched = ref(false);
// 本地 / 远端切换：ScTabs 只管显示与选中，重搜副作用留在页面
const tabs = [
  { key: "local", labelKey: "search.local" },
  { key: "remote", labelKey: "search.remote" },
];

// 从文档分类页进入时按该分类过滤（原生 SearchActivity 接收 kind 参数）
const kind = computed(() => docSearch.kind);
const kindTitle = computed(() => {
  const key = Object.entries(FILE_KIND).find(([, value]) => value === kind.value)?.[0];
  return key && key !== "NONE" ? t(`doc.${key.toLowerCase()}`) : "";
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
// docSearch.requestId 让「搜索页已激活」时也能收到新请求（此时 onActivated 不触发）。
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
    loading.value = false;
    return;
  }

  submitted.value = text;
  searched.value = true;
  loading.value = true;
  results.value = [];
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
  await openHomeFile(row, folders.value);
}

onMounted(() => {
  ensureFolders();
  if (!applySearchRequest() && !searched.value) {
    loadHistory();
  }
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
  <ScPage :title="$t('search.title')">
      <form class="search-form" @submit.prevent="performSearch()">
        <ScIcon name="search" class="search-icon" />
        <input v-model="keyword" type="text" class="search-input" :placeholder="$t('home.searchHint')"
          :aria-label="$t('home.searchHint')" />
        <button v-if="keyword" type="button" class="clear-button" :aria-label="$t('common.clear')"
          @click="keyword = ''; searched = false; results = []">
          <ScIcon name="close" />
        </button>
        <ScButton type="primary" native-type="submit" class="search-button">{{ $t("common.search") }}</ScButton>
      </form>

      <p v-if="kindTitle" class="kind-hint">{{ $t("search.inCategory", { name: kindTitle }) }}</p>

      <template v-if="!searched">
        <ScCard v-if="history.length" flush>
          <div class="panel-head">
            <span>{{ $t("search.history") }}</span>
            <button type="button" class="text-button" @click="clearHistory">
              {{ $t("common.clear") }}
            </button>
          </div>
          <div class="history-chips">
            <button v-for="item in history" :key="item.id" type="button" class="history-chip" @click="useHistory(item)">
              {{ item.keyword }}
            </button>
          </div>
        </ScCard>
        <p class="search-tip">{{ $t("search.tip") }}</p>
      </template>

      <template v-else>
        <ScTabs v-model="tab" :items="tabs" :aria-label="$t('search.title')" @change="onTabChange" />

        <p v-if="loading" class="search-tip">{{ $t("common.loading") }}</p>
        <p v-else-if="!results.length" class="search-tip">{{ $t("search.empty") }}</p>
        <ScCard v-else flush>
          <ScList>
            <ScListItem v-for="row in results" :key="row.key"
              :icon-tone="row.type === FILE_TYPE.DIR ? 'folder' : 'default'" @click="openResult(row)">
              <template #icon><ScIcon :name="fileIconName(row)" /></template>
              <span class="cell-title">{{ row.name }}</span>
              <span class="cell-sub">{{ row.meta || $t("files.file") }}</span>
              <span class="cell-meta">{{ formatShortTime(row.time) }}</span>
            </ScListItem>
          </ScList>
        </ScCard>
      </template>
  </ScPage>
</template>

<style scoped>
.kind-hint {
  margin: 10px 0 0;
  color: var(--accent);
  font-size: 12px;
}

.search-form {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 40px;
  padding: 0 4px 0 12px;
  border: 1px solid var(--border);
  border-radius: 20px;
  background: var(--panel);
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
  height: 32px;
  padding: 0 14px;
  border-radius: 16px;
  font-size: 13px;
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
  border: none;
  border-radius: 16px;
  background: var(--panel-alt);
  color: var(--text);
  font-size: 13px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.search-tip {
  padding: 32px 8px;
  color: var(--muted);
  font-size: 13px;
  text-align: center;
}
</style>
