<!--
 * 搜索（移动端）：对齐 Nas.Android SearchActivity。
 * 本地结果查询 nas_res_file，远端结果复用 docList(key)，关键字写入搜索历史。
 * 点击结果跳转对应查看器页面（与移动端公共空间一致）。
 -->
<script setup>
import { computed, onActivated, onMounted, ref, watch } from "vue";
import ScPage from "@/components/ScPage.vue";
import ScButton from "@/components/ScButton.vue";
import ScCard from "@/components/ScCard.vue";
import ScTabs from "@/components/ScTabs.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScInput from "@/components/ScInput.vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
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
  { key: "local", labelKey: "search.result.local" },
  { key: "remote", labelKey: "common.space.remote" },
];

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

// ScInput 的 clearable 只清 v-model；这里同步把结果态退回初始，等价于原手写清除按钮。
function onClear() {
  searched.value = false;
  results.value = [];
  error.value = "";
}

// 每次搜索递增序号，过期响应直接丢弃，避免连续搜索时旧结果覆盖新结果。
let searchSeq = 0;

function onSubmitSearch(event) {
  // 提交时收起软键盘，便于立即查看结果
  event?.currentTarget?.querySelector?.("input")?.blur?.();
  document.activeElement?.blur?.();
  performSearch();
}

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
  <ScPage :title="$t('common.action.search')">
    <form class="sv-search-form" @submit.prevent="onSubmitSearch">
      <ScInputGroup class="sv-search-group">
        <ScInput v-model="keyword" clearable size="large" type="search"
          :placeholder="$t('home.search.hint')" :aria-label="$t('home.search.hint')" @clear="onClear">
          <template #prefix><ScIcon name="search" /></template>
        </ScInput>
        <ScButton type="primary" size="large" native-type="submit">{{ $t("common.action.search") }}</ScButton>
      </ScInputGroup>
    </form>

    <p v-if="kindTitle" class="sv-kind-hint">{{ $t("search.result.inCategory", { name: kindTitle }) }}</p>

    <template v-if="!searched">
      <ScCard v-if="history.length" flush>
        <div class="sv-panel-head">
          <span>{{ $t("search.base.history") }}</span>
          <ScButton variant="text" size="small" @click="clearHistory">{{ $t("common.action.clear") }}</ScButton>
        </div>
        <div class="sv-history-chips">
          <ScButton v-for="item in history" :key="item.id" variant="plain" round class="sv-history-chip"
            @click="useHistory(item)">
            {{ item.keyword }}
          </ScButton>
        </div>
      </ScCard>
      <p class="sv-tip">{{ $t("search.base.tip") }}</p>
    </template>

    <template v-else>
      <ScTabs v-model="tab" :items="tabs" :aria-label="$t('common.action.search')" @change="onTabChange" />

      <ScCard flush>
        <ScList :loading="loading" :empty="!loading && !results.length" empty-icon="search">
          <template #empty><p>{{ $t("search.result.empty") }}</p></template>
          <ScListItem v-for="row in results" :key="row.key"
            :icon-tone="row.type === FILE_TYPE.DIR ? 'folder' : 'default'" @click="openResult(row)">
            <template #icon><ScIcon :name="fileIconName(row)" /></template>
            <span class="cell-title">{{ row.name }}</span>
            <span class="cell-sub">{{ row.meta || $t("common.resource.file") }}</span>
            <span class="cell-meta">{{ formatShortTime(row.time) }}</span>
          </ScListItem>
        </ScList>
      </ScCard>
    </template>
  </ScPage>
</template>

<style scoped>
/* 搜索组撑满：ScInputGroup 默认 inline-flex，这里占满整行并让输入框吃掉剩余宽度。
   拼合外观（无缝、接缝无圆角、聚焦抬层级）由 ScInputGroup 内聚。 */
.sv-search-group {
  display: flex;
  width: 100%;
}

.sv-search-group :deep(.sc-input) {
  flex: 1;
}

.sv-kind-hint {
  margin: 0;
  color: var(--sc-primary);
  font-size: var(--sc-font-sm);
}

.sv-panel-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: var(--sc-space-3) var(--sc-space-4) var(--sc-space-1);
  color: var(--sc-on-surface-variant);
  font-size: var(--sc-font-sm);
}

.sv-history-chips {
  display: flex;
  flex-wrap: wrap;
  gap: var(--sc-space-2);
  padding: var(--sc-space-1) var(--sc-space-4) var(--sc-space-4);
}

.sv-history-chip {
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.sv-tip {
  margin: 0;
  padding: var(--sc-space-6) var(--sc-space-2);
  color: var(--sc-on-surface-variant);
  font-size: var(--sc-font-sm);
  text-align: center;
}
</style>
