<!--
 * 文档库共享列表：对齐 Nas.Android DocXxxActivity 的全屏 RecyclerView。
 * 原生页内无搜索框，搜索走顶栏菜单跳独立页；副标题显示创建时间，图标按六类细分。
 * 六个分类页面传入 kind、查看器类型、顶栏标题（简短 doc.*）与返回配置，布局与交互在此统一维护。
-->
<script setup>
import { computed, onActivated, onDeactivated, onMounted, ref } from "vue";
import ScBreadcrumb from "@/components/ScBreadcrumb.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import ScLoadMore from "@/components/ScLoadMore.vue";
import ScPage from "@/components/ScPage.vue";
import ScPanel from "@/components/ScPanel.vue";
import { FILE_TYPE } from "@/enums";
import { t } from "@/i18n";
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
  canGoUp,
  load,
  loadMore,
  goUp,
  jumpTo,
  open,
} = useDocLibrary({ kind: props.kind, viewer: props.viewer });

const active = ref(false);
const root = ref(null);

// 完整层级映射为路径导航项；首层统一显示「根目录」，中间折叠由 ScBreadcrumb 负责
const crumbItems = computed(() => crumbs.value.length > 1 ? crumbs.value.map((node) => ({
  label: node.index === 0 ? t("files.rootDir") : node.name,
  index: node.index,
  current: node.current,
})) : []);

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
        <ScBreadcrumb class="dl-crumbs" :items="crumbItems" :aria-label="$t('common.path')" @select="onCrumb">
          <template #leading>
            <button type="button" class="sc-breadcrumb__nav" :aria-label="$t('files.rootDir')"
              :disabled="!canGoUp" @click="onCrumb(0)">
              <ScIcon name="nav-home" :size="18" />
            </button>
            <button type="button" class="sc-breadcrumb__nav" :aria-label="$t('files.remote.goUp')"
              :disabled="!canGoUp" @click="onGoUp">
              <ScIcon name="go-up" :size="18" />
            </button>
          </template>
        </ScBreadcrumb>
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
/* 头部内边距与描边由外层提供；层级项的布局与配色归 ScBreadcrumb */
.dl-crumbs {
  padding: 10px 14px;
  border-bottom: 1px solid var(--sc-outline);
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
