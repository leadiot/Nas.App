<!--
 * 文档库共享列表：对齐 Nas.Android DocXxxActivity 的全屏 RecyclerView。
 * 原生页内无搜索框，搜索走顶栏菜单跳独立页；副标题显示创建时间，图标按六类细分。
 * 六个分类页面传入 kind、查看器类型、顶栏标题（简短 doc.*）与返回配置，布局与交互在此统一维护。
-->
<script setup>
import { computed, onActivated, onDeactivated, onMounted, ref } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import ScLoadMore from "@/components/ScLoadMore.vue";
import ScPage from "@/components/ScPage.vue";
import ScPanel from "@/components/ScPanel.vue";
import { FILE_TYPE } from "@/enums";
import { formatShortTime } from "@/utils/format";
import { KIND_ICON } from "@/utils/fileIcon";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { openDocSearch } from "@/views/common/docSearch";
import { useDocLibrary } from "./useDocLibrary";

const props = defineProps({
  kind: { type: Number, required: true },
  viewer: { type: String, required: true },
  /** 顶栏标题：六个分类页显式传入简短 doc.*（方案 A）；留空时由 ScPage 回退导航标题。 */
  title: { type: String, default: "" },
  /** 返回按钮：透传给 ScPage；六类均为首页分区二级页，由分类页显式传 true。 */
  back: { type: [Boolean, Function], default: undefined },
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

// 图标映射统一收敛到 @/utils/fileIcon 的 KIND_ICON
const rowIcon = computed(() => (row) =>
  row.type === FILE_TYPE.DIR ? "folder" : KIND_ICON[Number(row.kind)] || "file",
);

function scrollToTop() {
  // 根元素由 ScPage 承载，组件 ref 取 $el 得到真实 section 节点
  root.value?.$el?.scrollIntoView({ block: "start" });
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
  <ScPage ref="root" :title="title" :back="back" layout="flush" fill>
    <template #actions>
      <button type="button" class="appbar-btn" :aria-label="$t('common.search')" @click="openSearch">
        <ScIcon name="search" />
      </button>
      <button type="button" class="appbar-btn" :aria-label="$t('common.refresh')" @click="load">
        <ScIcon name="refresh" />
      </button>
    </template>

    <ScPanel surface>
      <template #header>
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
      </template>

      <ScList
        :loading="loading && items.length === 0"
        :empty="!loading && items.length === 0"
        :divided="false"
      >
        <template #empty>
          <p>{{ $t("common.noMore") }}</p>
        </template>
        <ScListItem v-for="row in items" :key="row.id"
          class="dl-row" :icon-tone="row.type === FILE_TYPE.DIR ? 'folder' : 'default'"
          @click="onRowClick(row)">
          <template #icon><ScIcon :name="rowIcon(row)" /></template>
          <span class="dl-name" :title="row.name">{{ row.name }}</span>
          <span class="dl-desc">{{ formatShortTime(row.createTime || row.updateTime) }}</span>
        </ScListItem>
      </ScList>

      <ScLoadMore :loading="loading" :has-more="canLoadMore" :count="items.length" @load="loadMore" />
    </ScPanel>
  </ScPage>
</template>

<style scoped>
.dl-crumbs {
  display: flex;
  flex: none;
  align-items: center;
  gap: 4px;
  padding: 10px 14px;
  overflow-x: auto;
  white-space: nowrap;
  border-bottom: 1px solid var(--sc-outline);
}

.dl-sep {
  color: var(--sc-on-surface-hint);
  font-size: 13px;
}

.dl-crumb {
  padding: 2px 0;
  border: 0;
  background: transparent;
  color: var(--sc-primary);
  font-size: 13px;
}

.dl-crumb.current {
  color: var(--sc-on-surface);
  font-weight: 600;
}

/* 列表行对齐原生：40px 圆形图标 + 加粗文件名 + 单行创建时间 */
:deep(.dl-row.sc-list-item) {
  padding: 10px 14px;
}

:deep(.dl-row .sc-list-item__icon) {
  width: 40px;
  height: 40px;
  border-radius: 50%;
}

:deep(.dl-row .sc-list-item__icon svg) {
  width: 22px;
  height: 22px;
}

.dl-name {
  overflow: hidden;
  color: var(--sc-on-surface);
  font-size: var(--sc-font-lg);
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.dl-desc {
  overflow: hidden;
  color: var(--sc-on-surface-variant);
  font-size: var(--sc-font-xs);
  font-variant-numeric: tabular-nums;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
