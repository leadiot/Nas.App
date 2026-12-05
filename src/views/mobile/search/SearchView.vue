<!--
 * 搜索（移动端）：对齐 Nas.Android SearchActivity。
 * 本地结果查询 nas_res_file，远端结果复用 docList(key)，关键字写入搜索历史。
 * 点击结果跳转对应查看器页面（与移动端公共空间一致）。
 -->
<script setup>
import { computed, onActivated, onMounted, ref, watch } from "vue";
import AppIcon from "@/components/AppIcon.vue";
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
    return;
  }

  submitted.value = text;
  searched.value = true;
  loading.value = true;
  results.value = [];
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
  await openHomeFile(row, folders.value);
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
  folders.value = await loadFolderMap();
  loadHistory();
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
        @click="keyword = ''; searched = false; results = []"
      >
        <AppIcon name="close" />
      </button>
      <button type="submit" class="search-button">{{ $t("common.search") }}</button>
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
          v-for="row in results"
          :key="row.key"
          type="button"
          class="result-row"
          @click="openResult(row)"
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
</template>

<style scoped>
.search-page {
  min-height: 100%;
  padding: 12px 14px 20px;
  background: var(--bg);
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
  border: none;
  border-radius: 16px;
  background: var(--accent);
  color: var(--accent-contrast);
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

.panel {
  margin-top: 12px;
  border-radius: 12px;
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

.tabs {
  display: flex;
  gap: 20px;
  margin-top: 12px;
  padding: 0 4px 8px;
  border-bottom: 1px solid var(--border);
}

.tab {
  padding: 0 0 8px;
  border: none;
  background: transparent;
  color: var(--muted);
  font-size: 14px;
}

.tab.active {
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
}

.result-row:active {
  background: var(--panel-alt);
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
