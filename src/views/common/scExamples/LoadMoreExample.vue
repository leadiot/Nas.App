<script setup>
import { onBeforeUnmount, ref } from "vue";
import ScButton from "@/components/ScButton.vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScLoadMore from "@/components/ScLoadMore.vue";

const PAGE_SIZE = 3;
const MAX = 9;

const rows = ref(Array.from({ length: 5 }, (_, i) => `第 ${i + 1} 条记录`));
const loading = ref(false);
const hasMore = ref(true);
let timer = null;

// 真实演示：哨兵进入 .sc-panel__body 滚动容器视口即 @load，这里模拟一次分页请求
function loadMore() {
  if (loading.value || !hasMore.value) return;
  loading.value = true;
  clearTimeout(timer);
  timer = setTimeout(() => {
    const next = Math.min(rows.value.length + PAGE_SIZE, MAX);
    rows.value = Array.from({ length: next }, (_, i) => `第 ${i + 1} 条记录`);
    hasMore.value = next < MAX;
    loading.value = false;
  }, 600);
}

function reset() {
  clearTimeout(timer);
  rows.value = Array.from({ length: 5 }, (_, i) => `第 ${i + 1} 条记录`);
  loading.value = false;
  hasMore.value = true;
}

onBeforeUnmount(() => clearTimeout(timer));

const code = `<script setup>
import ScLoadMore from "@/components/ScLoadMore.vue";

// items / loading / canLoadMore / loadMore 由 useTable 等 composable 提供
<\/script>

<template>
  <ScList :loading="!items.length && loading">
    <ScListItem v-for="row in items" :key="row.id" :title="row.name" />
  </ScList>
  <!-- 尾部哨兵与三态文案由组件自持；页面只需把分页请求放进 @load -->
  <ScLoadMore
    :loading="loading"
    :has-more="canLoadMore"
    :count="items.length"
    @load="loadMore"
  />
</template>`;

const propsInfo = [
  { name: "loading", type: "boolean", default: "false", desc: "是否正在请求下一页（同时用于抑制重复触发）" },
  { name: "hasMore", type: "boolean", default: "false", desc: "是否还有下一页；false 且 count>0 时显示「没有更多数据了」" },
  { name: "count", type: "number", default: "0", desc: "已加载条数；为 0 时只保留哨兵、不渲染文案（首次加载 / 空列表）" },
  { name: "default", type: "slot", default: "—", desc: "「可加载但未触发」时的自定义尾部内容，缺省为空白占位" },
  { name: "@load", type: "event", default: "—", desc: "哨兵进入视口且 hasMore && !loading 时触发，由页面发请求" },
];
</script>

<template>
  <ScExampleBlock
    title="ScLoadMore"
    description="移动端上滑加载更多（平台专属）。内部自持哨兵并调用 composables/useLoadMore，以最近的 .sc-panel__body / .sc-page__body（再退回宿主 .host-body）滚动容器为 root、提前 240px 触发 @load；加载中 / 没有更多数据了两态文案走 i18n。ScList 保持不变，页面只需把业务请求放进 @load。"
    :code="code"
    :props-info="propsInfo"
  >
    <div class="load-demo">
      <!-- .sc-panel__body 是 useLoadMore 查找滚动根容器的锚点，示例内自带可滚动区域 -->
      <div class="sc-panel__body load-demo__view">
        <div v-for="row in rows" :key="row" class="load-demo__row">{{ row }}</div>
        <ScLoadMore :loading="loading" :has-more="hasMore" :count="rows.length" @load="loadMore" />
      </div>
      <p class="load-demo__hint">向下滚动到底部触发加载；共 9 条，加载完显示「没有更多数据了」。已加载 {{ rows.length }} 条。</p>
      <ScButton size="small" @click="reset">重置演示</ScButton>
    </div>
  </ScExampleBlock>
</template>

<style scoped>
.load-demo {
  width: 100%;
  max-width: 420px;
}
.load-demo__view {
  height: 200px;
  overflow-y: auto;
  padding: 0;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-md);
  background: var(--sc-surface);
}
.load-demo__row {
  padding: 10px 12px;
  border-bottom: 1px solid var(--sc-outline);
  color: var(--sc-on-surface);
  font-size: var(--sc-font-sm);
}
.load-demo__hint {
  margin: 8px 0;
  font-size: var(--sc-font-xs);
  color: var(--sc-on-surface-hint);
}
</style>
