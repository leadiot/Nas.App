<!--
 * 文档库共享列表：对齐 Nas.Android DocXxxActivity 的全屏 RecyclerView。
 * 原生页内无搜索框，搜索走顶栏菜单跳独立页；副标题显示创建时间，图标按六类细分。
 * 列表项左滑露出「详情」，点击弹出只读文件详情对话框。
 * 六个分类页面传入 kind、查看器类型、顶栏标题（简短 doc.*）与返回配置，布局与交互在此统一维护。
-->
<script setup>
import { computed, onActivated, onDeactivated, onMounted, ref } from "vue";
import ScBreadcrumb from "@/components/ScBreadcrumb.vue";
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import ScLoadMore from "@/components/ScLoadMore.vue";
import ScPage from "@/components/ScPage.vue";
import ScPanel from "@/components/ScPanel.vue";
import ScSwipeRow from "@/components/ScSwipeRow.vue";
import { closeOpenSwipe } from "@/composables/useSwipe";
import { FILE_TYPE } from "@/enums";
import { t } from "@/i18n";
import { formatShortTime, formatSize, formatTime } from "@/utils/format";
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
  jumpTo,
  open,
} = useDocLibrary({ kind: props.kind, viewer: props.viewer });

const active = ref(false);
const root = ref(null);

// 完整层级映射为路径导航项；首层统一显示「根目录」，中间折叠由 ScBreadcrumb 负责
const crumbItems = computed(() => crumbs.value.length > 1 ? crumbs.value.map((node) => ({
  label: node.index === 0 ? t("common.space.root") : node.name,
  index: node.index,
  current: node.current,
})) : []);

// 图标映射统一收敛到 @/utils/fileIcon 的 KIND_ICON
const rowIcon = computed(() => (row) =>
  row.type === FILE_TYPE.DIR ? "folder" : KIND_ICON[Number(row.kind)] || "draft",
);

// 左滑只提供「详情」，与远端空间一致采用中性色，避免误判为破坏性操作
const SWIPE_ACTIONS = computed(() => [
  { key: "detail", label: t("common.action.details"), variant: "muted" },
]);
const detailRow = ref(null);

function scrollToTop() {
  // 根元素由 ScPage 承载，组件 ref 取 $el 得到真实 section 节点
  root.value?.$el?.scrollIntoView({ block: "start" });
}

function onCrumb(index) {
  closeOpenSwipe();
  jumpTo(index);
  scrollToTop();
}

function openSearch() {
  closeOpenSwipe();
  openDocSearch(props.kind);
  goTo(PAGE_KEYS.search);
}

async function onRowClick(row) {
  await open(row);
  scrollToTop();
}

function onSwipeAction(row, key) {
  if (key === "detail") {
    closeOpenSwipe();
    detailRow.value = row;
  }
}

function detailTime(row) {
  return row.modifyTimes || formatTime(row.modifyTime || row.updateTime);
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
  closeOpenSwipe();
});
</script>

<template>
  <ScPage ref="root" :title="title" :back="back" layout="flush" fill>
    <template #actions>
      <ScButton variant="on-primary" icon :aria-label="$t('common.action.search')" @click="openSearch">
        <ScIcon name="search" />
      </ScButton>
      <ScButton variant="on-primary" icon :aria-label="$t('common.action.refresh')" @click="load">
        <ScIcon name="refresh" />
      </ScButton>
    </template>

    <ScPanel surface>
      <template #header>
        <ScBreadcrumb class="dl-crumbs" :items="crumbItems" :aria-label="$t('common.field.path')" @select="onCrumb" />
      </template>

      <ScList
        :loading="loading && items.length === 0"
        :empty="!loading && items.length === 0"
        :divided="false"
      >
        <template #empty>
          <p>{{ $t("common.state.noMore") }}</p>
        </template>
        <ScSwipeRow v-for="row in items" :key="row.id" :actions="SWIPE_ACTIONS"
          @action="onSwipeAction(row, $event)" @click="onRowClick(row)">
          <ScListItem class="dl-row" :arrow="false"
            :icon-tone="row.type === FILE_TYPE.DIR ? 'folder' : 'default'">
            <template #icon><ScIcon :name="rowIcon(row)" /></template>
            <span class="dl-name" :title="row.label || row.name">{{ row.label || row.name }}</span>
            <span class="dl-desc">{{ formatShortTime(row.createTime || row.updateTime) }}</span>
          </ScListItem>
        </ScSwipeRow>
      </ScList>

      <ScLoadMore :loading="loading" :has-more="canLoadMore" :count="items.length" @load="loadMore" />
    </ScPanel>

    <!-- 左滑「详情」：只读展示远端文档属性 -->
    <ScDialog :open="!!detailRow" :title="$t('common.action.details')" @close="detailRow = null">
      <dl class="dl-info">
        <dt>{{ $t("common.field.name") }}</dt>
        <dd>{{ detailRow?.label || detailRow?.name || "—" }}</dd>
        <dt>{{ $t("common.field.type") }}</dt>
        <dd>{{ detailRow?.type === FILE_TYPE.DIR ? $t("common.resource.folder") : $t("common.resource.file") }}</dd>
        <dt>{{ $t("common.field.size") }}</dt>
        <dd>{{ detailRow?.type === FILE_TYPE.DIR ? "—" : formatSize(detailRow?.size) }}</dd>
        <dt>{{ $t("common.field.created") }}</dt>
        <dd>{{ formatTime(detailRow?.createTime) }}</dd>
        <dt>{{ $t("common.field.modified") }}</dt>
        <dd>{{ detailRow ? detailTime(detailRow) : "—" }}</dd>
        <dt>{{ $t("common.field.path") }}</dt>
        <dd>{{ detailRow?.path || "—" }}</dd>
      </dl>
      <template #actions>
        <ScButton @click="detailRow = null">{{ $t("common.action.close") }}</ScButton>
      </template>
    </ScDialog>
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

/* 详情弹窗：两列键值排版，与本地同步 / 远端空间一致 */
.dl-info {
  display: grid;
  grid-template-columns: 72px minmax(0, 1fr);
  gap: 8px 12px;
  margin: 0;
  font-size: 13px;
}

.dl-info dt {
  color: var(--sc-on-surface-hint);
}

.dl-info dd {
  margin: 0;
  color: var(--sc-on-surface);
  word-break: break-all;
}
</style>
