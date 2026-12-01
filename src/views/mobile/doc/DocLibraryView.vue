<!--
 * 文档库共享列表：对齐 Nas.Android DocXxxActivity 的全屏 RecyclerView。
 * 原生页内无搜索框，搜索走顶栏菜单跳独立页；副标题显示创建时间，图标按六类细分。
 * 六个分类页面只传入 kind 与查看器类型，布局与交互在此统一维护。
-->
<script setup>
import { computed, onActivated, onDeactivated, onMounted, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import { useLoadMore } from "@/composables/useLoadMore";
import { FILE_TYPE } from "@/enums";
import { formatShortTime } from "@/utils/format";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { openDocSearch } from "@/views/common/docSearch";
import { useDocLibrary } from "./useDocLibrary";

const props = defineProps({
  kind: { type: Number, required: true },
  viewer: { type: String, required: true },
});

const {
  crumbs,
  items,
  loading,
  canLoadMore,
  load,
  loadMore,
  goUp,
  jumpTo,
  open,
} = useDocLibrary({ kind: props.kind, viewer: props.viewer });

const active = ref(false);
const root = ref(null);
const sentinel = useLoadMore(loadMore, () => !loading.value && canLoadMore.value);

// 原生按 kind 细分图标：目录 folder，其余对应四类文档与办公/归档
const KIND_ICON = {
  30: "doc-text",
  31: "doc-text",
  32: "doc-text",
  41: "doc-image",
  42: "doc-audio",
  43: "doc-video",
  50: "doc-office",
  60: "doc-archive",
};
const rowIcon = computed(() => (row) =>
  row.type === FILE_TYPE.DIR ? "folder" : KIND_ICON[Number(row.kind)] || "file",
);

function scrollToTop() {
  root.value?.scrollIntoView({ block: "start" });
}

function onCrumb(index) {
  jumpTo(index);
  scrollToTop();
}

function onGoUp() {
  goUp();
  scrollToTop();
}

function openSearch() {
  openDocSearch(props.kind);
  goTo(PAGE_KEYS.search);
}

async function onRowClick(row) {
  await open(row);
  scrollToTop();
}

onMounted(() => {
  active.value = true;
  load();
});

onActivated(() => {
  if (active.value) {
    return;
  }
  active.value = true;
  // KeepAlive 返回时保留目录层级，不重复请求
});

onDeactivated(() => {
  active.value = false;
});
</script>

<template>
  <div ref="root" class="dl">
    <Teleport v-if="active" to="#mobile-appbar-actions">
      <button type="button" class="dl-action" :aria-label="$t('common.search')" @click="openSearch">
        <AppIcon name="search" />
      </button>
      <button type="button" class="dl-action" :aria-label="$t('common.refresh')" @click="load">
        <AppIcon name="refresh" />
      </button>
    </Teleport>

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
    <p v-else-if="items.length === 0" class="dl-empty">{{ $t("common.noMore") }}</p>
    <ul v-else class="dl-list">
      <li v-for="row in items" :key="row.id" class="dl-row">
        <button type="button" class="dl-item" @click="onRowClick(row)">
          <span class="dl-icon" :class="{ dir: row.type === FILE_TYPE.DIR }">
            <AppIcon :name="rowIcon(row)" />
          </span>
          <span class="dl-body">
            <span class="dl-name">{{ row.name }}</span>
            <span class="dl-desc">{{ formatShortTime(row.createTime || row.updateTime) }}</span>
          </span>
          <AppIcon class="dl-arrow" name="chevron-right" />
        </button>
      </li>
    </ul>

    <div ref="sentinel" class="dl-more">
      <span v-if="loading && items.length > 0">{{ $t("common.loading") }}</span>
      <span v-else-if="!canLoadMore && items.length > 0">{{ $t("common.noMore") }}</span>
    </div>
  </div>
</template>

<style scoped>
.dl {
  display: flex;
  flex-direction: column;
  min-height: 100%;
  background: var(--bg);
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

.dl-crumbs {
  display: flex;
  flex: none;
  align-items: center;
  gap: 4px;
  padding: 10px 14px;
  overflow-x: auto;
  white-space: nowrap;
  border-bottom: 1px solid var(--border);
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
  overflow: hidden;
  list-style: none;
  border-bottom: 1px solid var(--border);
  background: var(--row-bg);
}

.dl-row {
  border-bottom: 1px solid var(--border);
}

.dl-row:last-child {
  border-bottom: 0;
}

.dl-item {
  display: flex;
  align-items: center;
  gap: 12px;
  width: 100%;
  min-height: 65px;
  padding: 12px;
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
  width: 40px;
  height: 40px;
  padding: 6px;
  border-radius: 50%;
  background: var(--brand-soft);
  color: var(--brand);
}

.dl-icon.dir {
  background: var(--panel-alt);
  color: var(--text-soft);
}

.dl-icon svg {
  width: 100%;
  height: 100%;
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
  color: var(--text);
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
  width: 18px;
  height: 18px;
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
