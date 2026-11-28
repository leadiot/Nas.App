<!--
 * 文档库共享列表：对齐 Nas.Android DocXxxActivity 的全屏 RecyclerView。
 * 搜索 + 面包屑 + 目录/文件列表 + 触底加载，无左滑操作（原生 doc 页的详情/删除回调为空）。
 * 六个分类页面只传入 kind 与查看器类型，布局与交互在此统一维护。
-->
<script setup>
import { computed, onActivated, onDeactivated, onMounted, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import { useLoadMore } from "@/composables/useLoadMore";
import { FILE_TYPE } from "@/enums";
import { formatSize, formatShortTime } from "@/utils/format";
import { useDocLibrary } from "./useDocLibrary";

const props = defineProps({
  kind: { type: Number, required: true },
  viewer: { type: String, required: true },
});

const {
  keyword,
  key,
  crumbs,
  canGoUp,
  items,
  loading,
  canNext,
  load,
  loadMore,
  goUp,
  jumpTo,
  applySearch,
  clearSearch,
  open,
} = useDocLibrary({ kind: props.kind, viewer: props.viewer });

const active = ref(false);
const root = ref(null);
const sentinel = useLoadMore(loadMore, () => !loading.value && canNext.value);

function scrollToTop() {
  root.value?.scrollIntoView({ block: "start" });
}

function submitSearch() {
  applySearch();
  scrollToTop();
}

function resetSearch() {
  clearSearch();
  scrollToTop();
}

function onCrumb(index) {
  jumpTo(index);
  scrollToTop();
}

function onGoUp() {
  goUp();
  scrollToTop();
}

async function onRowClick(row) {
  await open(row);
  scrollToTop();
}

const rowIcon = computed(() => (row) =>
  row.type === FILE_TYPE.DIR ? "folder" : "file",
);

onMounted(() => {
  active.value = true;
  load();
});

onActivated(() => {
  if (active.value) {
    return;
  }
  active.value = true;
  // KeepAlive 返回时保留目录层级与搜索条件，不重复请求
});

onDeactivated(() => {
  active.value = false;
});
</script>

<template>
  <div ref="root" class="dl">
    <Teleport v-if="active" to="#mobile-appbar-actions">
      <button type="button" class="dl-action" :aria-label="$t('common.refresh')" @click="load">
        <AppIcon name="refresh" />
      </button>
    </Teleport>

    <div class="dl-search">
      <input
        v-model="keyword"
        class="dl-input"
        type="search"
        :placeholder="$t('files.table.searchPlaceholder')"
        @keyup.enter="submitSearch"
      />
      <button type="button" class="dl-search-btn" :disabled="loading" @click="submitSearch">
        {{ $t("common.search") }}
      </button>
      <button v-if="key" type="button" class="dl-clear" @click="resetSearch">
        {{ $t("common.clear") }}
      </button>
    </div>

    <nav v-if="crumbs.length > 1" class="dl-crumbs" :aria-label="$t('common.path')">
      <template v-for="(node, index) in crumbs" :key="node.gap ? 'gap' : node.id || 'root'">
        <span v-if="index > 0" class="dl-sep">/</span>
        <span v-if="node.gap" class="dl-sep">…</span>
        <button
          v-else
          type="button"
          class="dl-crumb"
          :class="{ current: node.current }"
          @click="onCrumb(node.index)"
        >
          {{ node.index === 0 ? $t("files.rootDir") : node.name }}
        </button>
      </template>
    </nav>

    <p v-if="loading && items.length === 0" class="dl-empty">{{ $t("common.loading") }}</p>
    <p v-else-if="items.length === 0" class="dl-empty">
      {{ key ? $t("files.table.emptyFiltered") : $t("files.currentEmpty") }}
    </p>
    <ul v-else class="dl-list">
      <li v-for="row in items" :key="row.id" class="dl-row">
        <button type="button" class="dl-item" @click="onRowClick(row)">
          <span class="dl-icon" :class="{ dir: row.type === FILE_TYPE.DIR }">
            <AppIcon :name="rowIcon(row)" />
          </span>
          <span class="dl-body">
            <span class="dl-name">{{ row.name }}</span>
            <span class="dl-desc">
              <template v-if="row.type === FILE_TYPE.DIR">{{ $t("common.folder") }}</template>
              <template v-else>
                {{ formatSize(row.size) }} · {{ formatShortTime(row.updateTime) }}
              </template>
            </span>
          </span>
          <AppIcon class="dl-arrow" name="chevron-right" />
        </button>
      </li>
    </ul>

    <div ref="sentinel" class="dl-more">
      <span v-if="loading && items.length > 0">{{ $t("common.loading") }}</span>
      <span v-else-if="!canNext && items.length > 0">{{ $t("common.noMore") }}</span>
    </div>
  </div>
</template>

<style scoped>
.dl {
  display: flex;
  flex-direction: column;
  min-height: 100%;
  background: var(--row-bg);
}

.dl-action {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: #ffffff;
}

.dl-action svg {
  width: 20px;
  height: 20px;
}

.dl-search {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  padding: 12px 14px;
}

.dl-input {
  flex: 1;
  min-width: 0;
  height: 36px;
  padding: 0 12px;
  border: 1px solid var(--border);
  border-radius: 18px;
  background: var(--panel);
  color: var(--text);
  font-size: 14px;
}

.dl-search-btn,
.dl-clear {
  flex: none;
  min-height: 32px;
  padding: 0 12px;
  border: 0;
  border-radius: 16px;
  background: var(--brand-soft);
  color: var(--brand);
  font-size: 13px;
}

.dl-crumbs {
  display: flex;
  flex: none;
  align-items: center;
  gap: 4px;
  padding: 0 14px 8px;
  overflow-x: auto;
  white-space: nowrap;
}

.dl-sep {
  color: var(--muted);
  font-size: 13px;
}

.dl-crumb {
  padding: 2px 0;
  border: 0;
  background: transparent;
  color: var(--brand);
  font-size: 13px;
}

.dl-crumb.current {
  color: var(--text);
  font-weight: 600;
}

.dl-empty {
  margin: 0;
  padding: 40px 16px;
  color: var(--muted);
  font-size: 14px;
  text-align: center;
}

.dl-list {
  margin: 0;
  padding: 0;
  list-style: none;
}

.dl-row {
  border-bottom: 1px solid var(--border);
}

.dl-item {
  display: flex;
  align-items: center;
  gap: 12px;
  width: 100%;
  min-height: 64px;
  padding: 10px 14px;
  border: 0;
  background: var(--row-bg);
  color: var(--text);
  text-align: left;
}

.dl-item:active {
  background: var(--brand-soft);
}

.dl-icon {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 38px;
  height: 38px;
  border-radius: 50%;
  background: var(--brand-soft);
  color: var(--brand);
}

.dl-icon.dir {
  background: var(--panel);
  color: var(--text-soft);
}

.dl-icon svg {
  width: 20px;
  height: 20px;
}

.dl-body {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-width: 0;
  gap: 4px;
}

.dl-name {
  overflow: hidden;
  font-size: 16px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.dl-desc {
  color: var(--muted);
  font-size: 12px;
}

.dl-arrow {
  flex: none;
  color: var(--muted);
}

.dl-more {
  display: flex;
  flex: none;
  justify-content: center;
  min-height: 44px;
  padding: 12px;
  color: var(--muted);
  font-size: 12px;
}
</style>
